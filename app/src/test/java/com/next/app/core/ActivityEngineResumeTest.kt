package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.engine.FailureDecision
import com.next.app.core.engine.FailureHandler
import com.next.app.core.engine.StepFailure
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.ServiceTimeoutException
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.services.RetryService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneId
import java.time.ZoneOffset

/**
 * Reprise après erreur : le moteur attend la décision du [FailureHandler] au point exact de l'échec, puis relance le
 * service de l'étape — sans rien rejouer et sans perdre l'état des blocs (boucle, retry…) qui l'entourent.
 */
class ActivityEngineResumeTest {

    /** Décisions rendues dans l'ordre aux échecs successifs ; une fois épuisées : [FailureDecision.STOP]. */
    private val decisions = ArrayDeque<FailureDecision>()
    private val asked = mutableListOf<StepFailure>()
    private val handler = FailureHandler { failure ->
        asked += failure
        decisions.removeFirstOrNull() ?: FailureDecision.STOP
    }

    /** `probe` trace les variables de portée vues ; `flaky` échoue aux appels (n° à partir de 1) de [failOn]. */
    private val trace = mutableListOf<String>()
    private val flakySeen = mutableListOf<String>()
    private var flakyCalls = 0
    private var failOn: Set<Int> = emptySet()

    private val probe = ScriptedService("probe") { ctx, _ -> trace += ctx.scope(); "ok" }
    private val flaky = ScriptedService("flaky") { ctx, _ ->
        flakyCalls++
        flakySeen += ctx.scope()
        if (flakyCalls in failOn) throw ServiceUnavailableException("micro occupé (appel $flakyCalls)")
        "done"
    }

    private fun ExecutionContext.scope() =
        "I=${variables["I"]},J=${variables["J"]}"

    private val clock = Clock.fixed(Instant.parse("2026-12-05T10:00:00Z"), ZoneOffset.UTC)
    private val engine = ActivityEngine(
        ServiceRegistry(setOf(LoopService(), RetryService(), ConditionService(clock), probe, flaky)),
        PermissionChecker { true },
        clock,
    )

    private suspend fun run(vararg steps: ServiceCall, withHandler: Boolean = true) =
        engine.run(Activity(name = "t", steps = steps.toList()), if (withHandler) handler else null).toList()

    private fun retry(times: Int, vararg body: ServiceCall) =
        step("retry", params = mapOf("times" to times.toString()), slots = mapOf("body" to body.toList()))

    private fun List<ExecutionEvent>.failures() = filterIsInstance<ExecutionEvent.StepFailed>()
    private fun List<ExecutionEvent>.of(id: String) = filter {
        (it is ExecutionEvent.StepStarted && it.stepId == id) ||
            (it is ExecutionEvent.StepSucceeded && it.stepId == id) ||
            (it is ExecutionEvent.StepFailed && it.stepId == id)
    }

    // ── Sans gestionnaire : comportement inchangé ──────────────────────────────────────────────────────────────────
    @Test fun `sans gestionnaire l'echec n'est pas reprenable et arrete l'activity`() = runTest {
        failOn = setOf(1)
        val events = run(step("flaky"), step("probe"), withHandler = false)

        assertTrue(events.failures().single().resumable.not())
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue("l'étape suivante ne doit pas s'exécuter", trace.isEmpty())
    }

    // ── À la racine ────────────────────────────────────────────────────────────────────────────────────────────
    @Test fun `reprendre relance l'etape en echec sans rejouer les precedentes`() = runTest {
        failOn = setOf(1)
        decisions += FailureDecision.RESUME
        val before = step("probe", out = "A")
        val failing = step("flaky", out = "R")
        val after = step("probe")

        val events = run(before, failing, after)

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals("« avant » ne doit s'exécuter qu'une fois", 2, trace.size) // before + after
        assertEquals(2, flakyCalls)
        assertEquals(1, asked.size)
        assertEquals(failing.id, asked.single().step.id)
        // Cycle de l'étape : démarre, échoue (reprise proposée), redémarre, réussit.
        val cycle = events.of(failing.id)
        assertEquals(listOf("StepStarted", "StepFailed", "StepStarted", "StepSucceeded"), cycle.map { it::class.simpleName })
        assertTrue((cycle[1] as ExecutionEvent.StepFailed).resumable)
    }

    @Test fun `les variables des etapes precedentes et la sortie de l'etape reprise restent coherentes`() = runTest {
        failOn = setOf(1)
        decisions += FailureDecision.RESUME
        val seen = mutableListOf<String?>()
        val reader = ScriptedService("reader") { ctx, _ -> seen += ctx.variables["R"]; null }
        val e = ActivityEngine(ServiceRegistry(setOf(probe, flaky, reader)), PermissionChecker { true }, clock)

        val events = e.run(
            Activity(name = "t", steps = listOf(step("probe", out = "A"), step("flaky", out = "R"), step("reader"))),
            handler,
        ).toList()

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals(listOf<String?>("done"), seen) // la sortie de l'appel repris alimente bien $R
    }

    @Test fun `arreter apres l'echec le fait remonter comme avant`() = runTest {
        failOn = setOf(1)
        decisions += FailureDecision.STOP
        val events = run(step("flaky"), step("probe"))

        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue(events.failures().single().resumable) // la reprise a bien été proposée
        assertEquals(1, asked.size)
        assertTrue(trace.isEmpty())
    }

    @Test fun `une etape qui echoue encore est proposee a nouveau`() = runTest {
        failOn = setOf(1, 2)
        decisions += listOf(FailureDecision.RESUME, FailureDecision.RESUME)
        val events = run(step("flaky"), step("probe"))

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals(3, flakyCalls)
        assertEquals(2, asked.size)
        assertEquals(listOf(true, true), events.failures().map { it.resumable })
    }

    @Test fun `la reprise reste dans le meme run`() = runTest {
        // Horloge qui avance à chaque lecture : deux lectures de millis() donneraient deux valeurs différentes.
        var t = 1_000L
        val ticking = object : Clock() {
            override fun getZone() = ZoneOffset.UTC
            override fun withZone(zone: ZoneId?) = this
            override fun instant(): Instant = Instant.ofEpochMilli(t++)
        }
        val starts = mutableListOf<Long>()
        var calls = 0
        val recorder = ScriptedService("rec") { ctx, _ ->
            starts += ctx.runStartedAtMillis
            if (++calls == 1) throw ServiceUnavailableException("boum")
            null
        }
        decisions += FailureDecision.RESUME
        val e = ActivityEngine(ServiceRegistry(setOf(recorder)), PermissionChecker { true }, ticking)

        e.run(Activity(name = "t", steps = listOf(step("rec"))), handler).toList()

        assertEquals(2, starts.size)
        assertEquals("même clé de run (le service BI y rattache ses données)", starts[0], starts[1])
    }

    // ── Dans des blocs : l'état du bloc est conservé ───────────────────────────────────────────────────────────
    @Test fun `echec dans une boucle - l'iteration et l'index sont conserves`() = runTest {
        failOn = setOf(2) // 2ᵉ appel = 2ᵉ itération
        decisions += FailureDecision.RESUME
        val loop = loopStep(times = "3", index = "I", body = listOf(step("probe"), step("flaky")), out = "N")

        val events = run(loop)

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals(listOf("I=1,J=null", "I=2,J=null", "I=3,J=null"), trace) // probe jamais rejoué
        assertEquals(listOf("I=1,J=null", "I=2,J=null", "I=2,J=null", "I=3,J=null"), flakySeen)
        assertEquals("la boucle ne repart pas de zéro", listOf(1, 2, 3), events.filterIsInstance<ExecutionEvent.IterationStarted>().map { it.iteration })
        assertEquals("3", events.filterIsInstance<ExecutionEvent.StepSucceeded>().single { it.stepId == loop.id }.output)
    }

    @Test fun `echec dans des boucles imbriquees - les deux index sont conserves`() = runTest {
        failOn = setOf(3)
        decisions += FailureDecision.RESUME
        val inner = loopStep(times = "2", index = "J", body = listOf(step("flaky")))
        val outer = loopStep(times = "2", index = "I", body = listOf(inner))

        val events = run(outer)

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals(
            listOf("I=1,J=1", "I=1,J=2", "I=2,J=1", "I=2,J=1", "I=2,J=2"),
            flakySeen,
        )
    }

    @Test fun `un echec en cascade n'est propose qu'une fois, sur l'etape d'origine`() = runTest {
        failOn = setOf(1)
        decisions += FailureDecision.STOP
        val failing = step("flaky")
        val loop = loopStep(times = "2", index = "I", body = listOf(step("probe"), failing))

        val events = run(loop)

        assertEquals(1, asked.size)
        val f = events.failures()
        assertEquals(listOf(failing.id, loop.id), f.map { it.stepId })
        assertEquals(listOf(false, true), f.map { it.nested }) // origine : nested=false ; boucle : true
        assertEquals(listOf(true, false), f.map { it.resumable }) // seule l'origine est reprenable
        assertEquals(ExecutionEvent.Finished(false), events.last())
    }

    @Test fun `un bloc qui echoue lui-meme est relance en entier`() = runTest {
        // Sans « times » ni condition d'arrêt, la boucle échoue d'elle-même après maxIterations.
        decisions += listOf(FailureDecision.RESUME, FailureDecision.STOP)
        val loop = loopStep(max = "2", body = listOf(step("probe")))

        val events = run(loop)

        assertEquals(2, asked.size)
        assertTrue(asked.all { it.step.id == loop.id && it.error is ServiceTimeoutException })
        assertEquals("2 itérations avant chaque échec", 4, trace.size)
        assertEquals(ExecutionEvent.Finished(false), events.last())
    }

    // ── Retry : seul l'échec définitif est proposé ─────────────────────────────────────────────────────────────
    @Test fun `retry - les echecs qu'il absorbe ne sont pas proposes`() = runTest {
        failOn = setOf(1)
        val events = run(retry(3, step("flaky")))

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertTrue("aucune décision demandée", asked.isEmpty())
        assertEquals(listOf(false), events.failures().map { it.resumable })
    }

    @Test fun `retry - seule la derniere tentative est proposee puis la reprise termine le bloc`() = runTest {
        failOn = setOf(1, 2, 3)
        decisions += FailureDecision.RESUME
        val failing = step("flaky")
        val retry = retry(3, failing)

        val events = run(retry)

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertEquals("3 tentatives + 1 reprise", 4, flakyCalls)
        assertEquals(1, asked.size)
        assertEquals(listOf(false, false, true), events.failures().filter { it.stepId == failing.id }.map { it.resumable })
        assertEquals("3", events.filterIsInstance<ExecutionEvent.StepSucceeded>().single { it.stepId == retry.id }.output)
    }

    @Test fun `retry englobant - l'echec d'un bloc imbrique est absorbe, pas propose`() = runTest {
        failOn = setOf(1)
        val inner = loopStep(times = "1", body = listOf(step("flaky")))

        val events = run(retry(2, inner))

        assertEquals(ExecutionEvent.Finished(true), events.last())
        assertTrue(asked.isEmpty())
    }

    @Test fun `retry - arreter sur l'echec definitif fait echouer l'activity`() = runTest {
        failOn = setOf(1, 2)
        val events = run(retry(2, step("flaky")), step("probe"))

        assertEquals(1, asked.size) // décision par défaut : STOP
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue(trace.isEmpty())
    }

    // ── Annulation pendant la pause ────────────────────────────────────────────────────────────────────────────
    @Test fun `annuler pendant la pause interrompt proprement l'execution`() = runTest {
        failOn = setOf(1)
        val reached = CompletableDeferred<Unit>()
        val never = CompletableDeferred<FailureDecision>()
        val waiting = FailureHandler {
            reached.complete(Unit)
            never.await() // l'utilisateur n'a pas encore décidé
        }
        val events = mutableListOf<ExecutionEvent>()
        val job = launch {
            engine.run(Activity(name = "t", steps = listOf(step("flaky"), step("probe"))), waiting).collect { events += it }
        }

        reached.await()
        assertTrue("en pause : l'échec est signalé reprenable", events.failures().single().resumable)
        assertTrue("…et l'activity n'est pas terminée", events.none { it is ExecutionEvent.Finished })

        job.cancelAndJoin()
        assertTrue(job.isCancelled)
        assertTrue("l'étape suivante ne s'exécute jamais", trace.isEmpty())
    }
}
