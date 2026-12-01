package com.next.app.core.expr

import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.UnresolvedVariableException
import com.next.app.core.time.Timestamps
import java.math.BigDecimal
import java.math.MathContext
import java.math.RoundingMode
import java.time.Clock
import java.time.Instant
import java.time.temporal.ChronoUnit

/**
 * Évalue une expression contre les variables d'une exécution.
 *
 * **Typage.** Une variable est stockée en texte ; à la lecture elle est typée automatiquement
 * (`"5"` → nombre, `"true"` → booléen, le reste → texte : voir [Value.fromVariable]). Les littéraux sont typés par leur
 * syntaxe. Les **casts explicites** `number() int() text() bool() time()` convertissent dans tous les sens.
 *
 * **Conversions implicites** (seulement quand l'autre opérande l'impose) : texte numérique → nombre en arithmétique et
 * comparaison, `"true"/"false"` → booléen en logique, nombre ou texte → date/heure face à une date.
 *
 * **Opérateurs par type**
 * - nombre : `+ - * / %` et comparaisons ; division par zéro = erreur ;
 * - texte : `+` concatène ; comparaisons (ordre alphabétique, sensible à la casse) ;
 * - booléen : `&& || !`, `==`, `!=` ;
 * - date/heure : `date - date` = durée en ms ; `date ± nombre` = date décalée de N ms ; comparaisons.
 */
class ExpressionEvaluator(private val clock: Clock = Clock.systemUTC()) {

    /** @throws ExpressionSyntaxException syntaxe invalide. */
    fun evaluate(text: String, variables: Map<String, String>): Value =
        evaluate(ExpressionParser.parse(text), variables)

    /**
     * @throws UnresolvedVariableException variable inconnue.
     * @throws InvalidParameterException erreur de type, fonction inconnue, division par zéro…
     */
    fun evaluate(expr: Expr, variables: Map<String, String>): Value = eval(expr, variables)

    // ------------------------------------------------------------------------------------------------
    private fun eval(e: Expr, vars: Map<String, String>): Value = when (e) {
        is Expr.Lit -> e.value
        is Expr.Var -> Value.fromVariable(vars[e.name] ?: throw UnresolvedVariableException(e.name))
        is Expr.Unary -> when (e.op) {
            "!" -> Value.Bool(!implicitBool(eval(e.operand, vars), "!"))
            else -> Value.Num(implicitNum(eval(e.operand, vars), "-").negate())
        }
        is Expr.Binary -> binary(e, vars)
        is Expr.Call -> call(e, vars)
    }

    private fun binary(e: Expr.Binary, vars: Map<String, String>): Value {
        // Court-circuit : le membre de droite n'est évalué que si nécessaire (donc ses erreurs aussi).
        if (e.op == "&&") return Value.Bool(implicitBool(eval(e.left, vars), "&&") && implicitBool(eval(e.right, vars), "&&"))
        if (e.op == "||") return Value.Bool(implicitBool(eval(e.left, vars), "||") || implicitBool(eval(e.right, vars), "||"))

        val l = eval(e.left, vars)
        val r = eval(e.right, vars)
        return when (e.op) {
            "+" -> add(l, r)
            "-" -> subtract(l, r)
            "*" -> Value.Num(implicitNum(l, "*").multiply(implicitNum(r, "*")))
            "/" -> {
                val d = implicitNum(r, "/")
                if (d.signum() == 0) fail("Division par zéro")
                Value.Num(implicitNum(l, "/").divide(d, MathContext.DECIMAL64))
            }
            "%" -> {
                val d = implicitNum(r, "%")
                if (d.signum() == 0) fail("Modulo par zéro")
                Value.Num(implicitNum(l, "%").remainder(d))
            }
            "==" -> Value.Bool(equal(l, r))
            "!=" -> Value.Bool(!equal(l, r))
            "<" -> Value.Bool(compare(l, r, "<") < 0)
            "<=" -> Value.Bool(compare(l, r, "<=") <= 0)
            ">" -> Value.Bool(compare(l, r, ">") > 0)
            ">=" -> Value.Bool(compare(l, r, ">=") >= 0)
            else -> fail("Opérateur inconnu « ${e.op} »")
        }
    }

    // ---------------------------------------------------------------------------------- opérateurs
    private fun add(l: Value, r: Value): Value = when {
        l is Value.Time && r is Value.Num -> Value.Time(l.value.plusMillis(r.value.toLong()))
        l is Value.Num && r is Value.Time -> Value.Time(r.value.plusMillis(l.value.toLong()))
        l is Value.Num && r is Value.Num -> Value.Num(l.value.add(r.value))
        l is Value.Text || r is Value.Text -> Value.Text(l.display() + r.display())
        else -> fail("« + » impossible entre ${l.typeName} et ${r.typeName}")
    }

    private fun subtract(l: Value, r: Value): Value = when {
        l is Value.Time && r is Value.Time -> Value.Num(BigDecimal(l.value.toEpochMilli() - r.value.toEpochMilli()))
        l is Value.Time && r is Value.Num -> Value.Time(l.value.minusMillis(r.value.toLong()))
        else -> Value.Num(implicitNum(l, "-").subtract(implicitNum(r, "-")))
    }

    /** Égalité tolérante : des types incompatibles sont simplement « différents » (jamais une erreur). */
    private fun equal(l: Value, r: Value): Boolean = when {
        l is Value.Time || r is Value.Time -> {
            val a = tryTime(l)
            val b = tryTime(r)
            a != null && b != null && a == b
        }
        l is Value.Num && r is Value.Num -> l.value.compareTo(r.value) == 0
        l is Value.Text && r is Value.Text -> l.value == r.value
        l is Value.Bool && r is Value.Bool -> l.value == r.value
        l is Value.Num && r is Value.Text -> r.value.trim().toBigDecimalOrNull()?.let { l.value.compareTo(it) == 0 } ?: false
        l is Value.Text && r is Value.Num -> equal(r, l)
        l is Value.Bool && r is Value.Text -> boolOrNull(r.value) == l.value
        l is Value.Text && r is Value.Bool -> equal(r, l)
        else -> false
    }

    private fun compare(l: Value, r: Value, op: String): Int = when {
        l is Value.Time || r is Value.Time -> toTime(l, op).compareTo(toTime(r, op))
        l is Value.Num && r is Value.Num -> l.value.compareTo(r.value)
        l is Value.Text && r is Value.Text -> l.value.compareTo(r.value)
        l is Value.Num || r is Value.Num -> implicitNum(l, op).compareTo(implicitNum(r, op))
        else -> fail("« $op » impossible entre ${l.typeName} et ${r.typeName}")
    }

    // --------------------------------------------------------------------------------- conversions
    private fun implicitNum(v: Value, op: String): BigDecimal = when (v) {
        is Value.Num -> v.value
        is Value.Text -> v.value.trim().toBigDecimalOrNull()
            ?: fail("« $op » attend un nombre, pas le texte « ${v.value} » (utilisez number(...) pour convertir)")
        else -> fail("« $op » attend un nombre, pas ${v.typeName} (utilisez number(...) pour convertir)")
    }

    private fun implicitBool(v: Value, op: String): Boolean = when (v) {
        is Value.Bool -> v.value
        is Value.Text -> boolOrNull(v.value)
            ?: fail("« $op » attend un booléen, pas le texte « ${v.value} » (utilisez bool(...) pour convertir)")
        else -> fail("« $op » attend un booléen, pas ${v.typeName} (utilisez bool(...) pour convertir)")
    }

    private fun boolOrNull(text: String): Boolean? = when (text.trim().lowercase()) {
        "true" -> true
        "false" -> false
        else -> null
    }

    private fun tryTime(v: Value): Instant? = when (v) {
        is Value.Time -> v.value
        is Value.Num -> Instant.ofEpochMilli(v.value.toLong())
        is Value.Text -> Timestamps.parse(v.value)
        is Value.Bool -> null
    }

    private fun toTime(v: Value, what: String): Instant =
        tryTime(v) ?: fail("« $what » : ${v.typeName} « ${v.display()} » n'est pas une date/heure (ISO-8601 ou epoch en ms)")

    // Casts explicites
    private fun castNum(v: Value): BigDecimal = when (v) {
        is Value.Num -> v.value
        is Value.Text -> v.value.trim().toBigDecimalOrNull() ?: fail("number() : « ${v.value} » n'est pas un nombre")
        is Value.Bool -> if (v.value) BigDecimal.ONE else BigDecimal.ZERO
        is Value.Time -> BigDecimal(v.value.toEpochMilli())
    }

    private fun castBool(v: Value): Boolean = when (v) {
        is Value.Bool -> v.value
        is Value.Num -> v.value.signum() != 0
        is Value.Text -> when (v.value.trim().lowercase()) {
            "true", "1", "yes", "oui", "on" -> true
            "false", "0", "no", "non", "off" -> false
            else -> fail("bool() : « ${v.value} » n'est pas un booléen (true/false, 1/0, yes/no)")
        }
        is Value.Time -> fail("bool() : une date/heure ne se convertit pas en booléen")
    }

    // ------------------------------------------------------------------------------------ fonctions
    private fun call(e: Expr.Call, vars: Map<String, String>): Value {
        val name = e.name.lowercase()
        val a = e.args.map { eval(it, vars) }
        fun arity(n: Int) { if (a.size != n) fail("$name() attend $n argument(s), reçu ${a.size}") }
        fun atLeast(n: Int) { if (a.size < n) fail("$name() attend au moins $n argument(s), reçu ${a.size}") }
        fun num(i: Int) = implicitNum(a[i], "$name()")
        fun str(i: Int) = a[i].display()

        return when (name) {
            // casts
            "number" -> { arity(1); Value.Num(castNum(a[0])) }
            "int" -> { arity(1); Value.Num(castNum(a[0]).setScale(0, RoundingMode.DOWN)) }
            "text", "string" -> { arity(1); Value.Text(a[0].display()) }
            "bool", "boolean" -> { arity(1); Value.Bool(castBool(a[0])) }
            "time", "date" -> { arity(1); Value.Time(toTime(a[0], "time()")) }
            // temps
            "now" -> { arity(0); Value.Time(clock.instant().truncatedTo(ChronoUnit.MILLIS)) }
            "seconds" -> { arity(1); Value.Num(num(0).multiply(BigDecimal(1_000))) }
            "minutes" -> { arity(1); Value.Num(num(0).multiply(BigDecimal(60_000))) }
            // texte
            "len", "length" -> { arity(1); Value.Num(BigDecimal(str(0).length)) }
            "lower" -> { arity(1); Value.Text(str(0).lowercase()) }
            "upper" -> { arity(1); Value.Text(str(0).uppercase()) }
            "trim" -> { arity(1); Value.Text(str(0).trim()) }
            "contains" -> { arity(2); Value.Bool(str(0).contains(str(1))) }
            "startswith" -> { arity(2); Value.Bool(str(0).startsWith(str(1))) }
            "endswith" -> { arity(2); Value.Bool(str(0).endsWith(str(1))) }
            "matches" -> {
                arity(2)
                val regex = try { Regex(str(1)) } catch (ex: IllegalArgumentException) { fail("matches() : expression régulière invalide « ${str(1)} »") }
                Value.Bool(regex.matches(str(0)))
            }
            // nombres
            "abs" -> { arity(1); Value.Num(num(0).abs()) }
            "floor" -> { arity(1); Value.Num(num(0).setScale(0, RoundingMode.FLOOR)) }
            "ceil" -> { arity(1); Value.Num(num(0).setScale(0, RoundingMode.CEILING)) }
            "round" -> {
                if (a.size !in 1..2) fail("round() attend 1 ou 2 arguments")
                Value.Num(num(0).setScale(if (a.size == 2) num(1).toInt() else 0, RoundingMode.HALF_UP))
            }
            "min" -> { atLeast(1); Value.Num(a.indices.map { num(it) }.min()) }
            "max" -> { atLeast(1); Value.Num(a.indices.map { num(it) }.max()) }
            else -> fail("Fonction inconnue : ${e.name}()")
        }
    }

    private fun fail(message: String): Nothing = throw InvalidParameterException("expression", message)
}