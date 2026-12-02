package com.next.app.core

import com.next.app.core.expr.Expr
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.expr.Value
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.math.BigDecimal

/** Liste d'expressions séparées par des virgules (opérandes d'un `case`). */
class ExpressionListTest {
    @Test fun `une seule expression donne une liste d'un element`() =
        assertEquals(listOf<Expr>(Expr.Lit(Value.Num(BigDecimal("5")))), ExpressionParser.parseList("5"))

    @Test fun `plusieurs expressions separees par des virgules`() {
        val list = ExpressionParser.parseList("1, \$X + 2, \"a\"")
        assertEquals(3, list.size)
        assertEquals(setOf("X"), list.flatMap { ExpressionParser.variables(it) }.toSet())
    }

    @Test fun `les virgules des appels et des textes ne separent rien`() {
        assertEquals(2, ExpressionParser.parseList("max(1, 2), 3").size)
        assertEquals(listOf<Expr>(Expr.Lit(Value.Text("a,b")), Expr.Lit(Value.Text("c"))), ExpressionParser.parseList("\"a,b\", \"c\""))
    }

    @Test fun `virgule finale, liste vide et element manquant sont refuses`() {
        assertThrows(ExpressionSyntaxException::class.java) { ExpressionParser.parseList("1, ") }
        assertThrows(ExpressionSyntaxException::class.java) { ExpressionParser.parseList("1,, 2") }
        assertThrows(ExpressionSyntaxException::class.java) { ExpressionParser.parseList("   ") }
        assertThrows(ExpressionSyntaxException::class.java) { ExpressionParser.parseList("1 2") }
    }

    @Test fun `parse reste strict - une virgule seule n'est pas une expression`() {
        assertThrows(ExpressionSyntaxException::class.java) { ExpressionParser.parse("1, 2") }
    }

    @Test fun `checkList renvoie un message ou null`() {
        assertNull(ExpressionParser.checkList("1, 2"))
        assertNotNull(ExpressionParser.checkList("1, "))
        assertTrue(ExpressionParser.checkList("1, @")!!.contains("position"))
    }
}
