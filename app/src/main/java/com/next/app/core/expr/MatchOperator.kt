package com.next.app.core.expr

import java.math.BigDecimal

/**
 * Opérateurs de comparaison d'un `case` (service `match`).
 *
 * Chaque opérateur est **traduit en expression** ([predicate]) puis évalué par [ExpressionEvaluator] : un `case` suit donc
 * exactement les mêmes règles de typage, de conversion implicite (`"5"` == `5`) et de comparaison que le service
 * `condition`, et dispose des mêmes fonctions (`contains`, `matches`, `time`, …) dans ses opérandes. Rien n'est
 * réimplémenté ici.
 *
 * Les opérandes sont des **expressions** : un littéral (`5`, `"abc"`), une variable (`$LIMIT`) ou un calcul (`$LIMIT * 2`).
 *
 * @property id identifiant stocké dans le JSON (liste déroulante de l'éditeur) : ne jamais le renommer.
 * @property minOperands nombre minimal d'opérandes.
 * @property maxOperands nombre maximal d'opérandes.
 * @property usesSubject faux si le test ignore la valeur comparée du `match` (`expression` : test libre).
 */
enum class MatchOperator(
    val id: String,
    val minOperands: Int,
    val maxOperands: Int,
    val usesSubject: Boolean = true,
) {
    EQUALS("==", 1, 1),
    NOT_EQUALS("!=", 1, 1),
    LESS("<", 1, 1),
    LESS_OR_EQUAL("<=", 1, 1),
    GREATER(">", 1, 1),
    GREATER_OR_EQUAL(">=", 1, 1),

    /** `a, b` : `a <= valeur <= b` (bornes comprises) ; nombres, textes (ordre alphabétique) ou dates. */
    BETWEEN("between", 2, 2),

    /** `a, b, c…` : égale à l'une des valeurs (le « a|b|c) » de `case` en Bash). */
    IN("in", 1, Int.MAX_VALUE),

    CONTAINS("contains", 1, 1),
    STARTS_WITH("startsWith", 1, 1),
    ENDS_WITH("endsWith", 1, 1),

    /** Expression régulière sur **tout** le texte (comme la fonction `matches`). */
    MATCHES("matches", 1, 1),

    /** Vide ou uniquement des espaces. Sans opérande. */
    IS_EMPTY("isEmpty", 0, 0),

    /** Test libre : l'opérande est une expression booléenne complète (ex. `$A > 3 && $B < 2`). Ignore la valeur comparée. */
    EXPRESSION("expression", 1, 1, usesSubject = false);

    /**
     * Expression booléenne (vraie si le test réussit) comparant [subject] à [operands].
     * @param operands exactement entre [minOperands] et [maxOperands] expressions.
     */
    fun predicate(subject: Expr, operands: List<Expr>): Expr {
        require(operands.size in minOperands..maxOperands) { "$id : ${operands.size} opérande(s)" }
        fun compare(op: String, right: Expr) = Expr.Binary(op, subject, right)
        fun call(function: String) = Expr.Call(function, listOf(subject, operands[0]), 0)
        return when (this) {
            EQUALS, NOT_EQUALS, LESS, LESS_OR_EQUAL, GREATER, GREATER_OR_EQUAL -> compare(id, operands[0])
            BETWEEN -> Expr.Binary("&&", compare(">=", operands[0]), compare("<=", operands[1]))
            IN -> operands.map { compare("==", it) }.reduce { left, right -> Expr.Binary("||", left, right) }
            CONTAINS -> call("contains")
            STARTS_WITH -> call("startsWith")
            ENDS_WITH -> call("endsWith")
            MATCHES -> call("matches")
            IS_EMPTY -> Expr.Binary(
                "==",
                Expr.Call("len", listOf(Expr.Call("trim", listOf(subject), 0)), 0),
                Expr.Lit(Value.Num(BigDecimal.ZERO)),
            )
            EXPRESSION -> operands[0]
        }
    }

    /** Message d'erreur si [count] opérandes ne conviennent pas à cet opérateur, sinon `null`. */
    fun arityError(count: Int): String? = when {
        count in minOperands..maxOperands -> null
        maxOperands == 0 -> "« $id » n'attend aucune valeur (reçu : $count)"
        minOperands == maxOperands -> "« $id » attend $minOperands valeur(s) séparée(s) par des virgules (reçu : $count)"
        else -> "« $id » attend au moins $minOperands valeur(s) séparée(s) par des virgules (reçu : $count)"
    }

    companion object {
        /** Identifiants, dans l'ordre d'affichage de la liste déroulante. */
        val IDS: List<String> = entries.map { it.id }

        /** Retrouve un opérateur par son identifiant (espaces et casse ignorés), ou `null`. */
        fun fromId(id: String): MatchOperator? = entries.firstOrNull { it.id.equals(id.trim(), ignoreCase = true) }
    }
}
