package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.engine.ScopeWalker
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.UnresolvedVariableException
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.services.SetService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.loopStep
import com.next.app.testutil.setStep
import com.next.app.testutil.step
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

/** Service `set` : expression → variable globale, exécuté par le vrai engine et validé par le vrai validateur. */
class SetServiceTest {
    private val clock = Clock.fixed(Instant.parse("2026-11-28T13:00:00Z"), ZoneOffset.UTC)

    /** Valeurs lues par « read » : une entrée par appel, `NOM=valeur` pour chaque variable demandée dans `p`. */
    private val seen = mutableListOf<String>()
    private val read = ScriptedService("read") { ctx, p ->
        seen += p.string("p").split(",").joinToString(",") { "$it=${ctx.variables[it]}" }
        null
    }
    private val registry = ServiceRegistry(setOf(SetService(clock), LoopService(), ConditionService(clock), read))
    private val engine = ActivityEngine(registry, PermissionChecker { true }, clock)

    private fun reading(vararg names: String) = step("read", params = mapOf("p" to names.joinToString(",")))

    /** Une étape qui *référence* `$NAME` dans un paramètre (pour la validation statique des portées). */
    private fun using(name: String) = step("read", params = mapOf("p" to "\$$name"))

    private suspend fun run(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        engine.run(Activity(name = "t", variables = variables, steps = steps.toList())).toList()

    private fun List<ExecutionEvent>.ok() = last() == ExecutionEvent.Finished(true)
    private fun List<ExecutionEvent>.failure() = filterIsInstance<ExecutionEvent.StepFailed>().first { !it.nested }.error
    private fun issues(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        ActivityValidator.validate(Activity(name = "t", variables = variables, steps = steps.toList()), registry)

    // --- calcul et stockage
    @Test fun `un compteur s'incremente`() = runTest {
        assertTrue(run(setStep("N", "\$N + 1"), setStep("N", "\$N + 1"), reading("N"), variables = listOf(Variable("N", "5"))).ok())
        assertEquals(listOf("N=7"), seen)
    }

    @Test fun `la variable est creee si elle n'existe pas`() = runTest {
        assertTrue(run(setStep("NEW", "2 * 21"), reading("NEW")).ok())
        assertEquals(listOf("NEW=42"), seen)
    }

    @Test fun `une operation voit le resultat de la precedente`() = runTest {
        run(setStep("A", "2"), setStep("B", "\$A * 10"), setStep("C", "\$B + \$A"), reading("A,B,C"))
        assertEquals(listOf("A=2,B=20,C=22"), seen)
    }

    @Test fun `resultats types - nombre sans zeros inutiles, texte, booleen`() = runTest {
        run(
            setStep("NUM", "2.50 * 2"), setStep("TXT", "\"Bonjour \" + \$NAME"), setStep("OK", "\$A > 3 && \$A < 10"),
            setStep("UP", "upper(trim(\" abc \"))"), reading("NUM,TXT,OK,UP"),
            variables = listOf(Variable("NAME", "Bob"), Variable("A", "5")),
        )
        assertEquals(listOf("NUM=5,TXT=Bonjour Bob,OK=true,UP=ABC"), seen)
    }

    @Test fun `contrairement a Condition le resultat n'a pas a etre booleen`() = runTest {
        assertTrue(run(setStep("X", "1 + 2"), reading("X")).ok())
        assertEquals(listOf("X=3"), seen)
    }

    @Test fun `duree entre deux dates ISO`() = runTest {
        run(
            setStep("DT", "time(\$T1) - time(\$T0)"), reading("DT"),
            variables = listOf(Variable("T0", "2026-11-28T14:00:00.000+01:00"), Variable("T1", "2026-11-28T14:00:00.842+01:00")),
        )
        assertEquals(listOf("DT=842"), seen)
    }

    @Test fun `la sortie est la valeur et peut aussi aller dans outputVariable`() = runTest {
        val events = run(step("set", out = "ALIAS", params = mapOf("variable" to "X", "expression" to "6 * 7")), reading("X,ALIAS"))
        assertEquals("42", events.filterIsInstance<ExecutionEvent.StepSucceeded>().first().output)
        assertEquals(listOf("X=42,ALIAS=42"), seen)
    }

    @Test fun `cumul dans une boucle`() = runTest {
        run(loopStep(times = "4", index = "I", body = listOf(setStep("TOTAL", "\$TOTAL + \$I"))), reading("TOTAL"), variables = listOf(Variable("TOTAL", "0")))
        assertEquals(listOf("TOTAL=10"), seen)
    }

    @Test fun `l'expression n'est jamais substituee textuellement`() = runTest {
        run(setStep("R", "\$NAME == \"bob\""), reading("R"), variables = listOf(Variable("NAME", "x\" || true || \"")))
        assertEquals(listOf("R=false"), seen)
    }

    // --- erreurs : rien n'est modifié, l'activity s'arrête
    @Test fun `une erreur de calcul arrete l'activity et ne modifie pas la variable`() = runTest {
        val events = run(setStep("X", "\$X / 0"), reading("X"), variables = listOf(Variable("X", "keep")))
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue(seen.isEmpty()) // l'étape suivante n'a pas tourné
        assertTrue(events.failure() is InvalidParameterException)
        assertTrue(events.failure().message!!.contains("Division par zéro"))
    }

    @Test fun `variable inconnue dans l'expression`() = runTest {
        assertTrue(run(setStep("X", "\$ABSENT + 1")).failure() is UnresolvedVariableException)
    }

    @Test fun `syntaxe invalide`() = runTest {
        assertTrue(run(setStep("X", "1 +")).failure() is InvalidParameterException)
    }

    @Test fun `nom de variable invalide a l'execution`() = runTest {
        assertTrue(run(setStep("1x", "1")).failure().message!!.contains("invalide"))
    }

    // --- validation statique et portée
    @Test fun `les etapes suivantes voient la variable definie, pas les precedentes`() {
        assertTrue(issues(setStep("N", "1"), using("N")).isEmpty())
        assertTrue(issues(using("N"), setStep("N", "1")).any { !it.warning && it.message.contains("\$N") })
    }

    @Test fun `variables visibles pour l'editeur apres un set`() {
        val set = setStep("T", "1")
        val after = using("T")
        val visible = ScopeWalker.visibleBefore(Activity(name = "t", steps = listOf(set, after)), registry)
        assertTrue("T" in visible[after.id]!!)
        assertTrue("T" !in visible[set.id]!!)
    }

    @Test fun `la variable definie dans une boucle reste visible apres elle`() {
        assertTrue(issues(loopStep(times = "2", body = listOf(setStep("N", "1"))), using("N")).isEmpty())
    }

    @Test fun `nom invalide, y compris un raccourci de variable avec dollar, est une erreur statique`() {
        assertTrue(issues(setStep("1x", "1")).any { !it.warning && it.message.contains("Nom de variable invalide") })
        assertTrue(issues(setStep("\$N", "1"), variables = listOf(Variable("N", "1"))).any { !it.warning && it.message.contains("Nom de variable invalide") })
    }

    @Test fun `expression invalide ou variable non definie signalees`() {
        assertTrue(issues(setStep("X", "1 +")).any { it.message.contains("Expression invalide") })
        assertTrue(issues(setStep("X", "\$ABSENT")).any { it.message.contains("ABSENT") })
    }

    @Test fun `variable et expression sont obligatoires`() {
        assertEquals(2, issues(step("set")).count { it.message.contains("obligatoire") })
    }
}
