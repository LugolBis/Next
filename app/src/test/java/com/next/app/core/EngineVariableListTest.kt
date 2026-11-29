package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

class EngineVariableListTest {
    private val startedAt = Instant.parse("2026-11-28T13:00:00Z")

    private var received: String? = null
    private var ctx: ExecutionContext? = null
    private val probe = object : NextService {
        override val id = "probe"; override val displayName = "Probe"; override val description = ""
        override val parameters = listOf(ParamSpec("names", variableList = true))
        override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
            received = params.string("names"); ctx = context; return ServiceResult.Success()
        }
    }
    private val registry = ServiceRegistry(setOf(probe))
    private val activity = Activity(
        id = "act-9", name = "Nom",
        variables = listOf(Variable("T0", "valeur-de-T0")),
        steps = listOf(ServiceCall(serviceId = "probe", params = mapOf("names" to "[\"\$T0\"]"))),
    )

    @Test fun `un parametre variableList n'est PAS substitue`() = runTest {
        ActivityEngine(registry, PermissionChecker { true }, Clock.fixed(startedAt, ZoneOffset.UTC)).run(activity).toList()
        assertEquals("[\"\$T0\"]", received)
    }

    @Test fun `le contexte transmet l'id de l'activity, son nom et l'instant de demarrage du run`() = runTest {
        ActivityEngine(registry, PermissionChecker { true }, Clock.fixed(startedAt, ZoneOffset.UTC)).run(activity).toList()
        assertEquals("act-9", ctx!!.activityId)
        assertEquals("Nom", ctx!!.activityName)
        assertEquals(startedAt.toEpochMilli(), ctx!!.runStartedAtMillis)
        assertEquals("valeur-de-T0", ctx!!.variables["T0"])
    }

    @Test fun `le validateur verifie que les noms listes sont definis`() {
        assertTrue(ActivityValidator.validate(activity, registry).isEmpty())
        val bad = activity.copy(variables = emptyList())
        assertTrue(ActivityValidator.validate(bad, registry).any { it.message.contains("T0") })
    }
}
