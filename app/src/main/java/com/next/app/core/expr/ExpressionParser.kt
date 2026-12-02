package com.next.app.core.expr

import java.math.BigDecimal

/** Erreur de syntaxe, avec la position (0-based) dans l'expression. */
class ExpressionSyntaxException(message: String, val position: Int) : Exception("$message (position ${position + 1})")

/** Arbre syntaxique d'une expression. */
sealed interface Expr {
    data class Lit(val value: Value) : Expr
    data class Var(val name: String) : Expr
    data class Unary(val op: String, val operand: Expr) : Expr
    data class Binary(val op: String, val left: Expr, val right: Expr) : Expr
    data class Call(val name: String, val args: List<Expr>, val position: Int) : Expr
}

/**
 * Analyseur d'expressions (descente récursive). Grammaire, du moins au plus prioritaire :
 *
 * ```
 * ou        :  ||  or
 * et        :  &&  and
 * égalité   :  ==  =  !=
 * ordre     :  <  <=  >  >=
 * somme     :  +  -
 * produit   :  *  /  %
 * unaire    :  !  not  -
 * primaire  :  12  3.5  "texte"  'texte'  true  false  $VAR  ${VAR}  fonction(a, b)  ( ... )
 * ```
 */
object ExpressionParser {

    fun parse(text: String): Expr {
        if (text.isBlank()) throw ExpressionSyntaxException("Expression vide", 0)
        return Parser(tokenize(text)).parseAll()
    }

    /**
     * Liste d'**une ou plusieurs expressions séparées par des virgules** : `5` · `1, 10` · `"a", "b"` · `$X + 1, $Y`.
     * Les virgules à l'intérieur de parenthèses (`max(1, 2), 3`) ou de textes (`"a,b"`) ne séparent rien.
     */
    fun parseList(text: String): List<Expr> {
        if (text.isBlank()) throw ExpressionSyntaxException("Expression vide", 0)
        return Parser(tokenize(text)).parseAllList()
    }

    /** Message d'erreur de syntaxe, ou `null` si [text] est une expression valide. */
    fun check(text: String): String? = try {
        parse(text); null
    } catch (e: ExpressionSyntaxException) {
        e.message
    }

    /** Comme [check], pour une liste d'expressions séparées par des virgules ([parseList]). */
    fun checkList(text: String): String? = try {
        parseList(text); null
    } catch (e: ExpressionSyntaxException) {
        e.message
    }

    /** Noms des variables citées (hors littéraux texte : `"$X"` n'est pas une variable). */
    fun variables(expr: Expr): Set<String> = when (expr) {
        is Expr.Lit -> emptySet()
        is Expr.Var -> setOf(expr.name)
        is Expr.Unary -> variables(expr.operand)
        is Expr.Binary -> variables(expr.left) + variables(expr.right)
        is Expr.Call -> expr.args.flatMapTo(LinkedHashSet()) { variables(it) }
    }

    // ------------------------------------------------------------------------------------------ lexer
    private enum class T { NUM, STR, VAR, IDENT, OP, LPAREN, RPAREN, COMMA, EOF }
    private data class Token(val type: T, val text: String, val pos: Int)

    private fun tokenize(src: String): List<Token> {
        val out = mutableListOf<Token>()
        var i = 0
        fun isIdStart(c: Char) = c.isLetter() || c == '_'
        fun isIdPart(c: Char) = c.isLetterOrDigit() || c == '_'
        while (i < src.length) {
            val c = src[i]
            when {
                c.isWhitespace() -> i++
                c.isDigit() -> {
                    val start = i
                    while (i < src.length && src[i].isDigit()) i++
                    if (i + 1 < src.length && src[i] == '.' && src[i + 1].isDigit()) {
                        i++
                        while (i < src.length && src[i].isDigit()) i++
                    }
                    out += Token(T.NUM, src.substring(start, i), start)
                }
                c == '"' || c == '\'' -> {
                    val start = i
                    val sb = StringBuilder()
                    i++
                    var closed = false
                    while (i < src.length) {
                        val ch = src[i]
                        if (ch == '\\' && i + 1 < src.length) {
                            sb.append(
                                when (val e = src[i + 1]) {
                                    'n' -> '\n'
                                    't' -> '\t'
                                    else -> e // \" \' \\ et tout autre caractère échappé
                                },
                            )
                            i += 2
                        } else if (ch == c) {
                            i++
                            closed = true
                            break
                        } else {
                            sb.append(ch)
                            i++
                        }
                    }
                    if (!closed) throw ExpressionSyntaxException("Texte non terminé : guillemet fermant manquant", start)
                    out += Token(T.STR, sb.toString(), start)
                }
                c == '$' -> {
                    val start = i
                    i++
                    val braced = i < src.length && src[i] == '{'
                    if (braced) i++
                    val nameStart = i
                    if (i < src.length && isIdStart(src[i])) {
                        while (i < src.length && isIdPart(src[i])) i++
                    } else {
                        throw ExpressionSyntaxException("Nom de variable attendu après \$", start)
                    }
                    val name = src.substring(nameStart, i)
                    if (braced) {
                        if (i < src.length && src[i] == '}') i++ else throw ExpressionSyntaxException("« } » manquant après \${$name", start)
                    }
                    out += Token(T.VAR, name, start)
                }
                isIdStart(c) -> {
                    val start = i
                    while (i < src.length && isIdPart(src[i])) i++
                    out += Token(T.IDENT, src.substring(start, i), start)
                }
                c == '(' -> { out += Token(T.LPAREN, "(", i); i++ }
                c == ')' -> { out += Token(T.RPAREN, ")", i); i++ }
                c == ',' -> { out += Token(T.COMMA, ",", i); i++ }
                else -> {
                    val two = if (i + 1 < src.length) src.substring(i, i + 2) else ""
                    when {
                        two in setOf("&&", "||", "==", "!=", "<=", ">=") -> { out += Token(T.OP, two, i); i += 2 }
                        c in "<>+-*/%!=" -> { out += Token(T.OP, if (c == '=') "==" else c.toString(), i); i++ }
                        else -> throw ExpressionSyntaxException("Caractère inattendu « $c »", i)
                    }
                }
            }
        }
        out += Token(T.EOF, "", src.length)
        return out
    }

    // ----------------------------------------------------------------------------------------- parser
    private class Parser(private val tokens: List<Token>) {
        private var p = 0
        private val cur get() = tokens[p]

        fun parseAll(): Expr {
            val e = or()
            if (cur.type != T.EOF) throw ExpressionSyntaxException("Élément inattendu « ${cur.text} »", cur.pos)
            return e
        }

        fun parseAllList(): List<Expr> {
            val out = mutableListOf(or())
            while (cur.type == T.COMMA) { p++; out += or() }
            if (cur.type != T.EOF) throw ExpressionSyntaxException("Élément inattendu « ${cur.text} »", cur.pos)
            return out
        }

        private fun isOp(vararg ops: String) = cur.type == T.OP && cur.text in ops
        private fun isWord(vararg words: String) = cur.type == T.IDENT && words.any { cur.text.equals(it, ignoreCase = true) }

        private fun or(): Expr {
            var l = and()
            while (isOp("||") || isWord("or")) { p++; l = Expr.Binary("||", l, and()) }
            return l
        }

        private fun and(): Expr {
            var l = equality()
            while (isOp("&&") || isWord("and")) { p++; l = Expr.Binary("&&", l, equality()) }
            return l
        }

        private fun equality(): Expr {
            var l = relational()
            while (isOp("==", "!=")) { val op = cur.text; p++; l = Expr.Binary(op, l, relational()) }
            return l
        }

        private fun relational(): Expr {
            var l = additive()
            while (isOp("<", "<=", ">", ">=")) { val op = cur.text; p++; l = Expr.Binary(op, l, additive()) }
            return l
        }

        private fun additive(): Expr {
            var l = term()
            while (isOp("+", "-")) { val op = cur.text; p++; l = Expr.Binary(op, l, term()) }
            return l
        }

        private fun term(): Expr {
            var l = unary()
            while (isOp("*", "/", "%")) { val op = cur.text; p++; l = Expr.Binary(op, l, unary()) }
            return l
        }

        private fun unary(): Expr = when {
            isOp("!") || isWord("not") -> { p++; Expr.Unary("!", unary()) }
            isOp("-") -> { p++; Expr.Unary("-", unary()) }
            else -> primary()
        }

        private fun primary(): Expr {
            val t = cur
            return when (t.type) {
                T.NUM -> { p++; Expr.Lit(Value.Num(BigDecimal(t.text))) }
                T.STR -> { p++; Expr.Lit(Value.Text(t.text)) }
                T.VAR -> { p++; Expr.Var(t.text) }
                T.LPAREN -> {
                    p++
                    val e = or()
                    expect(T.RPAREN, "« ) » attendue")
                    e
                }
                T.IDENT -> {
                    p++
                    when {
                        t.text.equals("true", ignoreCase = true) -> Expr.Lit(Value.Bool(true))
                        t.text.equals("false", ignoreCase = true) -> Expr.Lit(Value.Bool(false))
                        cur.type == T.LPAREN -> {
                            p++
                            val args = mutableListOf<Expr>()
                            if (cur.type != T.RPAREN) {
                                args += or()
                                while (cur.type == T.COMMA) { p++; args += or() }
                            }
                            expect(T.RPAREN, "« ) » attendue après les arguments de ${t.text}")
                            Expr.Call(t.text, args, t.pos)
                        }
                        else -> throw ExpressionSyntaxException("« ${t.text} » : mot inconnu (texte entre guillemets, variable avec \$, ou fonction avec parenthèses)", t.pos)
                    }
                }
                T.EOF -> throw ExpressionSyntaxException("Expression incomplète : une valeur est attendue", t.pos)
                else -> throw ExpressionSyntaxException("Élément inattendu « ${t.text} »", t.pos)
            }
        }

        private fun expect(type: T, message: String) {
            if (cur.type != type) throw ExpressionSyntaxException(message, cur.pos)
            p++
        }
    }
}
