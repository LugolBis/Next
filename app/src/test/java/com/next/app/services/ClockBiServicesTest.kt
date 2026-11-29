package com.next.app.services

import com.next.app.core.bi.BiNames
import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.core.model.ServiceCall
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.UnresolvedVariableException
import com.next.app.core.bi.DashboardEvaluator
import com.next.app.testutil.InMemoryBiRepository
import com.next.app.testutil.InMemoryDashboardRepository
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

/** Scénario complet du cahier des charges : Clock → T0, Listener → T_DETECT, BI enregistre les deux. */
class ClockBiServicesTest {
    private val t = Instant.parse("2026-11-28T13:03:12.345Z")
    private val clock = Clock.fixed(t, ZoneOffset.UTC)
    private val bi = InMemoryBiRepository()
    private val clockService = ClockService(clock)
    private val biService = BiService(bi)

    /** Faux « listener » : renvoie un timestamp de détection 842 ms après T0 (sans micro). */
    private val fakeListener = object : NextService {
        override val id = "listener"
        override val displayName = "Listener"
        override val description = ""
        override val parameters: List<ParamSpec> = emptyList()
        override suspend fun execute(context: ExecutionContext, params: ServiceParams) =
            ServiceResult.Success("2026-11-28T14:03:13.187+01:00")
    }

    private fun engine(vararg services: NextService) =
        ActivityEngine(ServiceRegistry(services.toSet()), PermissionChecker { true }, clock)

    private fun call(service: String, output: String? = null, vararg params: Pair<String, String>) =
        ServiceCall(serviceId = service, params = params.toMap(), outputVariable = output)

    @Test fun `Clock renvoie l'heure Europe-Paris en ISO par defaut`() = runTest {
        val out = clockService.execute(
            ExecutionContext("a", "a", emptyMap(), 0),
            ServiceParams(mapOf("format" to "ISO", "zone" to "Europe/Paris")),
        ) as ServiceResult.Success
        assertEquals("2026-11-28T14:03:12.345+01:00", out.output)
    }

    @Test fun `Clock accepte EPOCH_MILLIS et UTC, refuse une zone inconnue`() = runTest {
        val ctx = ExecutionContext("a", "a", emptyMap(), 0)
        assertEquals("1795870992345", (clockService.execute(ctx, ServiceParams(mapOf("format" to "EPOCH_MILLIS", "zone" to "UTC"))) as ServiceResult.Success).output)
        assertThrows(InvalidParameterException::class.java) {
            kotlinx.coroutines.runBlocking { clockService.execute(ctx, ServiceParams(mapOf("format" to "ISO", "zone" to "Mars/Olympus"))) }
        }
    }

    @Test fun `la variable de sortie de Clock est reutilisable dans l'etape suivante`() = runTest {
        val spoken = mutableListOf<String>()
        val speaker = object : NextService {
            override val id = "speaker"; override val displayName = "S"; override val description = ""
            override val parameters = listOf(ParamSpec("text"))
            override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
                spoken += params.string("text"); return ServiceResult.Success()
            }
        }
        val activity = Activity(name = "t", steps = listOf(call("clock", "T0"), call("speaker", null, "text" to "start at \$T0")))
        engine(clockService, speaker).run(activity).toList()
        assertEquals(listOf("start at 2026-11-28T14:03:12.345+01:00"), spoken)
    }

    @Test fun `BI enregistre les variables nommees (avec ou sans dollar) pour le run`() = runTest {
        val activity = Activity(
            id = "act-1", name = "Réaction",
            steps = listOf(
                call("clock", "T0"),
                call("listener", "T_DETECT"),
                call("bi", null, BiNames.PARAM_VARIABLES to "[\"\$T0\", \"\$T_DETECT\"]"),
            ),
        )
        val events = engine(clockService, fakeListener, biService).run(activity).toList()

        assertEquals(ExecutionEvent.Finished(success = true), events.last())
        val run = bi.runs.single()
        assertEquals("act-1", run.activityId)
        assertEquals(t.toEpochMilli(), run.timestamp) // clé = instant de démarrage du run
        // Les VALEURS sont enregistrées : preuve que « $T0 » n'a pas été substitué avant d'arriver au service.
        assertEquals(mapOf("T0" to "2026-11-28T14:03:12.345+01:00", "T_DETECT" to "2026-11-28T14:03:13.187+01:00"), run.variables)
    }

    @Test fun `deux appels BI dans le meme run fusionnent dans la meme ligne`() = runTest {
        val activity = Activity(
            id = "act-2", name = "t",
            steps = listOf(
                call("clock", "T0"), call("bi", null, BiNames.PARAM_VARIABLES to "T0"),
                call("clock", "T1"), call("bi", null, BiNames.PARAM_VARIABLES to "T1"),
            ),
        )
        engine(clockService, biService).run(activity).toList()
        assertEquals(setOf("T0", "T1"), bi.runs.single().variables.keys)
    }

    @Test fun `BI echoue proprement si une variable demandee n'existe pas`() = runTest {
        val activity = Activity(name = "t", steps = listOf(call("bi", null, BiNames.PARAM_VARIABLES to "NOPE")))
        val failure = engine(biService).run(activity).toList().filterIsInstance<ExecutionEvent.StepFailed>().single()
        assertTrue(failure.error is UnresolvedVariableException)
        assertTrue(bi.runs.isEmpty())
    }

    @Test fun `DashBoard renvoie un resume texte et refuse un nom inconnu`() = runTest {
        bi.recordRun("act-1", t.toEpochMilli(), mapOf("T0" to "x"))
        val dashboards = InMemoryDashboardRepository(listOf(Dashboard(name = "Mon tableau", activityId = "act-1")))
        val service = DashBoardService(dashboards, DashboardEvaluator(bi, clock))
        val ctx = ExecutionContext("a", "a", emptyMap(), 0)

        val out = (service.execute(ctx, ServiceParams(mapOf("dashboard" to "mon TABLEAU"))) as ServiceResult.Success).output!!
        assertTrue(out, out.contains("Runs 1"))
        assertThrows(InvalidParameterException::class.java) {
            kotlinx.coroutines.runBlocking { service.execute(ctx, ServiceParams(mapOf("dashboard" to "inconnu"))) }
        }
    }
}
