package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ConditionNotMetException
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.ServiceTimeoutException
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.conditionStep
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

/** Boucles et conditions exécutées par le vrai engine (services simulés, aucune dépendance Android). */
class LoopConditionEngineTest {
    private val clock = Clock.fixed(Instant.parse("2026-11-28T13:00:00Z"), ZoneOffset.UTC)

    /** Trace des exécutions de « probe » : valeurs de I et J vues au moment de l'appel. */
    private val trace = mutableListOf<String>()
    private val probe = ScriptedService("probe") { ctx, _ -> trace += "I=${ctx.variables["I"]},J=${ctx.variables["J"]}"; "ok" }

    /** Incrémente N (relu dans les variables courantes à chaque appel) : un accumulateur sans service dédié. */
    private val counter = ScriptedService("counter") { ctx, _ -> ((ctx.variables["N"] ?: "0").toInt() + 1).toString() }
    private val boom = ScriptedService("boom") { _, _ -> throw InvalidParameterException("x", "kaboom") }
    private val globalReader = ScriptedService("reader") { ctx, _ -> trace += ctx.variables["G"].orEmpty(); null }

    private val engine = ActivityEngine(
        ServiceRegistry(setOf(LoopService(), ConditionService(clock), probe, counter, boom, globalReader)),
        PermissionChecker { true },
        clock,
    )

    private suspend fun run(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        engine.run(Activity(name = "t", variables = variables, steps = steps.toList())).toList()

    private fun List<ExecutionEvent>.succeeded() = this.last() == ExecutionEvent.Finished(true)

    //  nombre d'itérations
    @Test fun `times repete le nombre demande puis enchaine`() = runTest {
        val events = run(loopStep(times = "3", index = "I", body = listOf(step("probe")), out = "COUNT"), step("probe"))
        assertTrue(events.succeeded())
        assertEquals(listOf("I=1,J=null", "I=2,J=null", "I=3,J=null", "I=null,J=null"), trace)
        assertEquals(listOf(1, 2, 3), events.filterIsInstance<ExecutionEvent.IterationStarted>().map { it.iteration })
        assertTrue("sortie = nombre d'itérations", events.filterIsInstance<ExecutionEvent.StepSucceeded>().any { it.output == "3" })
    }

    @Test fun `times a zero n'execute rien`() = runTest {
        val events = run(loopStep(times = "0", body = listOf(step("probe"))))
        assertTrue(events.succeeded())
        assertTrue(trace.isEmpty())
    }

    @Test fun `times negatif est refuse`() = runTest {
        assertEquals(ExecutionEvent.Finished(false), run(loopStep(times = "-1", body = listOf(step("probe")))).last())
    }

    //  condition d'arret
    @Test fun `arret par Condition, l'accumulateur persiste d'une iteration a l'autre`() = runTest {
        val events = run(
            loopStep(
                index = "I",
                body = listOf(step("counter", out = "N"), step("probe")),
                stop = listOf(conditionStep("\$N >= \$LIMIT")),
            ),
            variables = listOf(Variable("LIMIT", "4")),
        )
        assertTrue(events.succeeded())
        assertEquals(4, events.filterIsInstance<ExecutionEvent.IterationStarted>().size)
        assertEquals(4, trace.size)
    }

    @Test fun `la condition d'arret voit l'index de boucle`() = runTest {
        val events = run(loopStep(index = "I", body = listOf(step("probe")), stop = listOf(conditionStep("\$I >= 3"))))
        assertTrue(events.succeeded())
        assertEquals(3, trace.size)
    }

    @Test fun `do-while par defaut - une iteration meme si la condition est deja vraie`() = runTest {
        run(loopStep(body = listOf(step("probe")), stop = listOf(conditionStep("\$N >= 5"))), variables = listOf(Variable("N", "10")))
        assertEquals(1, trace.size)
    }

    @Test fun `checkFirst - aucune iteration si la condition est deja vraie`() = runTest {
        val events = run(
            loopStep(checkFirst = true, body = listOf(step("probe")), stop = listOf(conditionStep("\$N >= 5"))),
            variables = listOf(Variable("N", "10")),
        )
        assertTrue(events.succeeded())
        assertTrue(trace.isEmpty())
    }

    @Test fun `times et condition - le premier qui arrive arrete la boucle`() = runTest {
        run(loopStep(times = "10", index = "I", body = listOf(step("probe")), stop = listOf(conditionStep("\$I == 2"))))
        assertEquals(2, trace.size)
    }

    //  imbrication et portée
    @Test fun `boucles imbriquees 3 x 2`() = runTest {
        val events = run(loopStep(times = "3", index = "I", body = listOf(loopStep(times = "2", index = "J", body = listOf(step("probe"))), step("probe"))))
        assertTrue(events.succeeded())
        assertEquals(9, trace.size) // 3 × (2 internes + 1)
        assertEquals(listOf("I=1,J=1", "I=1,J=2", "I=1,J=null"), trace.take(3)) // J est local à la boucle interne
    }

    @Test fun `un index homonyme dans une boucle imbriquee masque puis restaure celui de l'exterieur`() = runTest {
        run(loopStep(times = "2", index = "I", body = listOf(loopStep(times = "2", index = "I", body = listOf(step("probe"))), step("probe"))))
        assertEquals(
            listOf("I=1,J=null", "I=2,J=null", "I=1,J=null", "I=1,J=null", "I=2,J=null", "I=2,J=null"),
            trace,
        )
    }

    @Test fun `l'index masque une globale homonyme puis la restaure`() = runTest {
        run(loopStep(times = "1", index = "I", body = listOf(step("probe"))), step("probe"), variables = listOf(Variable("I", "avant")))
        assertEquals(listOf("I=1,J=null", "I=avant,J=null"), trace)
    }

    @Test fun `l'index n'existe plus apres la boucle`() = runTest {
        run(loopStep(times = "2", index = "I", body = listOf(step("probe"))), step("probe"))
        assertEquals("I=null,J=null", trace.last())
    }

    @Test fun `la sortie d'une etape definie dans une boucle reste visible apres elle`() = runTest {
        val events = run(loopStep(times = "2", body = listOf(step("counter", out = "N"))), conditionStep("\$N == 2", out = "OK"))
        assertTrue(events.succeeded())
        assertEquals("true", events.filterIsInstance<ExecutionEvent.StepSucceeded>().last().output)
    }

    @Test fun `les globales sont visibles a trois niveaux d'imbrication`() = runTest {
        val deep = loopStep(times = "1", body = listOf(loopStep(times = "1", body = listOf(loopStep(times = "1", body = listOf(step("reader")))))))
        run(deep, variables = listOf(Variable("G", "global")))
        assertEquals(listOf("global"), trace)
    }

    //  erreurs
    @Test fun `un echec imbrique arrete tout et remonte en cascade`() = runTest {
        val events = run(loopStep(times = "5", body = listOf(loopStep(times = "2", body = listOf(step("boom"))))), step("probe"))
        val failed = events.filterIsInstance<ExecutionEvent.StepFailed>()
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertEquals(listOf(false, true, true), failed.map { it.nested }) // feuille, puis ses 2 blocs parents
        assertEquals("une seule erreur, relayée", 1, failed.map { it.error }.distinct().size)
        assertTrue("l'étape suivante n'est pas exécutée", events.filterIsInstance<ExecutionEvent.StepStarted>().none { it.serviceId == "probe" })
    }

    @Test fun `maxIterations atteint sans times est une erreur explicite`() = runTest {
        val events = run(loopStep(max = "5", body = listOf(step("probe")), stop = listOf(conditionStep("false"))))
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().first().error is ServiceTimeoutException)
        assertEquals(5, trace.size)
    }

    @Test fun `times prime sur maxIterations`() = runTest {
        assertTrue(run(loopStep(times = "8", max = "5", body = listOf(step("probe")))).succeeded())
        assertEquals(8, trace.size)
    }

    @Test fun `la derniere etape de Arreter quand doit etre booleenne`() = runTest {
        val events = run(loopStep(body = listOf(step("probe")), stop = listOf(step("probe"))))
        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().first().error.message!!.contains("true ou false"))
    }

    //  Condition seule
    @Test fun `Condition renvoie true ou false`() = runTest {
        val events = run(conditionStep("\$A * 2 == 6"), conditionStep("\$A > 10"), variables = listOf(Variable("A", "3")))
        assertEquals(listOf("true", "false"), events.filterIsInstance<ExecutionEvent.StepSucceeded>().map { it.output })
    }

    @Test fun `Condition failIfFalse interrompt l'activity`() = runTest {
        val failure = run(conditionStep("1 > 2", failIfFalse = true)).filterIsInstance<ExecutionEvent.StepFailed>().single()
        assertTrue(failure.error is ConditionNotMetException)
    }

    @Test fun `Condition non booleenne ou syntaxe invalide`() = runTest {
        val notBool = run(conditionStep("1 + 2")).filterIsInstance<ExecutionEvent.StepFailed>().single()
        assertTrue(notBool.error.message!!.contains("vrai ou faux"))
        val syntax = run(conditionStep("1 +")).filterIsInstance<ExecutionEvent.StepFailed>().single()
        assertTrue(syntax.error is InvalidParameterException)
    }

    @Test fun `l'expression n'est jamais substituee textuellement`() = runTest {
        val events = run(conditionStep("\$NAME == \"bob\""), variables = listOf(Variable("NAME", "x\" || true || \"")))
        assertEquals("false", events.filterIsInstance<ExecutionEvent.StepSucceeded>().single().output)
    }

    @Test fun `Started compte les etapes imbriquees`() = runTest {
        val events = run(loopStep(times = "1", body = listOf(step("probe"), step("probe"))), step("probe"))
        assertEquals(ExecutionEvent.Started(4), events.first())
    }
}
