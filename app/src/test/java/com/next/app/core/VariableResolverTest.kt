package com.next.app.core

import com.next.app.core.engine.VariableResolver
import com.next.app.core.service.UnresolvedVariableException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

class VariableResolverTest {
    private val vars = mapOf("WORD" to "hello", "N" to "3")

    @Test fun `substitue la syntaxe simple`() =
        assertEquals("say hello", VariableResolver.resolve("say \$WORD", vars))

    @Test fun `substitue la syntaxe avec accolades collee a du texte`() =
        assertEquals("hellos", VariableResolver.resolve("\${WORD}s", vars))

    @Test fun `substitue plusieurs variables`() =
        assertEquals("hello x3", VariableResolver.resolve("\$WORD x\$N", vars))

    @Test fun `double dollar donne un dollar litteral`() =
        assertEquals("\$WORD", VariableResolver.resolve("\$\$WORD", vars))

    @Test fun `un dollar isole ou suivi d'un chiffre reste inchange`() =
        assertEquals("prix: \$5 et \$", VariableResolver.resolve("prix: \$5 et \$", vars))

    @Test fun `variable inconnue leve une exception explicite`() {
        val e = assertThrows(UnresolvedVariableException::class.java) {
            VariableResolver.resolve("\$MISSING", vars)
        }
        assertEquals("MISSING", e.variable)
    }

    @Test fun `la substitution n'est pas recursive`() =
        assertEquals("\$N", VariableResolver.resolve("\$A", mapOf("A" to "\$N", "N" to "3")))

    @Test fun `liste les variables referencees`() =
        assertEquals(setOf("WORD", "N"), VariableResolver.referencedVariables("\$WORD \${N} \$\$IGNORE \$5"))
}
