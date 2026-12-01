package com.next.app.core

import com.next.app.core.expr.ExpressionEvaluator
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.expr.Value
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.UnresolvedVariableException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

class ExpressionTest {
    private val now = Instant.parse("2026-11-28T13:00:00Z")
    private val evaluator = ExpressionEvaluator(Clock.fixed(now, ZoneOffset.UTC))

    private fun eval(text: String, vars: Map<String, String> = emptyMap()) = evaluator.evaluate(text, vars)
    private fun bool(text: String, vars: Map<String, String> = emptyMap()) = (eval(text, vars) as Value.Bool).value
    private fun num(text: String, vars: Map<String, String> = emptyMap()) =
        (eval(text, vars) as Value.Num).value.stripTrailingZeros().toPlainString()
    private fun str(text: String, vars: Map<String, String> = emptyMap()) = (eval(text, vars) as Value.Text).value

    @Test fun `priorite des operateurs et parentheses`() {
        assertEquals("7", num("1 + 2 * 3"))
        assertEquals("9", num("(1 + 2) * 3"))
        assertEquals("2", num("-3 + 5"))
    }

    @Test fun `les decimaux sont exacts`() {
        assertTrue(bool("0.1 + 0.2 == 0.3"))
        assertEquals("3.5", num("7 / 2"))
        assertEquals("1", num("10 % 3"))
    }

    @Test fun `comparaisons de nombres`() {
        assertTrue(bool("3 < 4") && bool("4 <= 4") && bool("5 > 4") && bool("5 >= 5") && bool("3 != 4") && bool("3 == 3.0"))
        assertTrue("= est un alias de ==", bool("2 = 2"))
    }

    @Test fun `une variable numerique est typee nombre`() {
        assertEquals("6", num("\$N + 1", mapOf("N" to "5")))
        assertEquals("7", num("\$A + \$B", mapOf("A" to "3", "B" to "4"))) // addition, pas concatenation
        assertTrue(bool("\$N > 3", mapOf("N" to "5")))
    }

    @Test fun `une variable booleenne est typee booleen`() {
        assertTrue(bool("\$F", mapOf("F" to "true")))
        assertTrue(bool("!\$F", mapOf("F" to "false")))
    }

    @Test fun `texte et concatenation`() {
        assertTrue(bool("\$S == \"abc\"", mapOf("S" to "abc")))
        assertFalse(bool("\$S == \"x\"", mapOf("S" to "abc")))
        assertEquals("ab", str("\"a\" + \"b\""))
        assertEquals("n=5", str("\"n=\" + 5"))
        assertEquals("51", str("\"5\" + 1")) // un litteral texte reste du texte
        assertTrue(bool("\"abc\" < \"abd\""))
    }

    @Test fun `casts explicites`() {
        assertEquals("6", num("number(\"5\") + 1"))
        assertEquals("5x", str("text(5) + \"x\""))
        assertEquals("3", num("int(3.9)"))
        assertEquals("-3", num("int(-3.9)"))
        assertTrue(bool("bool(\"yes\")") && bool("bool(1)") && !bool("bool(0)"))
    }

    @Test fun `operateurs logiques et priorites`() {
        assertTrue(bool("true && !false") && bool("false || true") && !bool("true && false"))
        assertTrue(bool("true and not false") && bool("false or true"))
        assertTrue("&& avant ||", bool("true || false && false"))
    }

    @Test fun `le membre de droite n'est pas evalue si inutile`() {
        assertFalse(bool("false && \$INCONNUE > 1"))
        assertTrue(bool("true || \$INCONNUE > 1"))
    }

    @Test fun `fonctions de texte`() {
        assertTrue(bool("contains(\"hello world\", \"lo w\")") && bool("startsWith(\"hello\", \"he\")") && bool("endsWith(\"hello\", \"llo\")"))
        assertEquals("4", num("len(\"abcd\")"))
        assertEquals("AB", str("upper(\"ab\")"))
        assertEquals("x", str("trim(\"  x \")"))
        assertTrue(bool("matches(\"abc123\", \"[a-z]+[0-9]+\")"))
        assertFalse(bool("matches(\"abc\", \"[0-9]+\")"))
    }

    @Test fun `fonctions numeriques`() {
        assertEquals("4", num("abs(-4)"))
        assertEquals("2.46", num("round(2.456, 2)"))
        assertEquals("2", num("floor(2.9)"))
        assertEquals("3", num("ceil(2.1)"))
        assertEquals("1", num("min(3, 1, 2)"))
        assertEquals("3", num("max(3, 1, 2)"))
    }

    private val t0 = "2026-11-28T13:00:00.000Z"
    private val t1 = "2026-11-28T14:00:03.500+01:00" // = 13:00:03.500Z

    @Test fun `difference de dates en millisecondes, formats ISO melanges`() {
        assertEquals("3500", num("time(\$B) - time(\$A)", mapOf("A" to t0, "B" to t1)))
        assertEquals("1000", num("time(\$B) - time(\$A)", mapOf("A" to t0, "B" to (now.toEpochMilli() + 1000).toString())))
    }

    @Test fun `entiers epoch en ms se soustraient directement`() =
        assertEquals("2500", num("\$B - \$A", mapOf("A" to "1795870992000", "B" to "1795870994500")))

    @Test fun `comparaison et decalage de dates`() {
        assertTrue(bool("time(\$B) > time(\$A)", mapOf("A" to t0, "B" to t1)))
        assertTrue("date contre texte ISO", bool("time(\$A) < \$B", mapOf("A" to t0, "B" to t1)))
        assertTrue(bool("time(\$A) + seconds(5) == time(\"2026-11-28T13:00:05Z\")", mapOf("A" to t0)))
        assertEquals("120000", num("minutes(2)"))
    }

    @Test fun `now() utilise l'horloge injectee`() {
        assertTrue(bool("now() == time(\"$t0\")"))
        assertTrue(bool("now() - time(\$T0) > seconds(10)", mapOf("T0" to "2026-11-28T12:59:40Z")))
        assertFalse(bool("now() - time(\$T0) > seconds(10)", mapOf("T0" to "2026-11-28T12:59:55Z")))
    }

    @Test fun `erreurs d'evaluation explicites`() {
        assertThrows(InvalidParameterException::class.java) { eval("1 / 0") }
        assertThrows(InvalidParameterException::class.java) { eval("1 % 0") }
        assertThrows(InvalidParameterException::class.java) { eval("true < false") }
        assertThrows(InvalidParameterException::class.java) { eval("foo(1)") }
        assertThrows(InvalidParameterException::class.java) { eval("len()") }
        assertThrows(InvalidParameterException::class.java) { eval("matches(\"a\", \"(\")") }
        val e = assertThrows(InvalidParameterException::class.java) { eval("\$S * 2", mapOf("S" to "abc")) }
        assertTrue("l'erreur suggere number()", e.detail.contains("number("))
    }

    @Test fun `variable inconnue`() {
        val e = assertThrows(UnresolvedVariableException::class.java) { eval("\$NOPE > 1") }
        assertEquals("NOPE", e.variable)
    }

    @Test fun `des types incompatibles sont simplement differents avec ==`() {
        assertFalse(bool("\$S == 5", mapOf("S" to "abc")))
        assertFalse(bool("true == 1"))
    }

    @Test fun `erreurs de syntaxe avec position`() {
        listOf("", "1 +", "(1 + 2", "\"abc", "1 # 2", "abc", "1 2", "\$", "\$ x").forEach {
            assertThrows("« $it » devrait être refusée", ExpressionSyntaxException::class.java) { ExpressionParser.parse(it) }
        }
        assertTrue(ExpressionParser.check("1 + ")!!.contains("position"))
        assertEquals(null, ExpressionParser.check("1 + 2"))
    }

    @Test fun `variables citees, hors litteraux texte`() {
        val expr = ExpressionParser.parse("\$A > 1 && contains(\"\$X\", \$B) && \${C} == 2")
        assertEquals(setOf("A", "B", "C"), ExpressionParser.variables(expr))
    }

    @Test fun `une valeur de variable n'est jamais interpretee comme du code`() {
        assertFalse(bool("\$NAME == \"bob\"", mapOf("NAME" to "x\" || true || \"")))
        assertFalse(bool("\$A == \"1\"", mapOf("A" to "1 || true")))
    }
}