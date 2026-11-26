package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.PermissionDeniedException
import com.next.app.core.service.ServiceFailureException
import com.next.app.core.service.ServiceNotFoundException
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.UnresolvedVariableException
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class ActivityEngineTest {

    private val spoken = mutableListOf<String>()
    private val speaker = FakeService("speaker", listOf(ParamSpec("text"))) { p ->
        spoken += p.string("text")
        ServiceResult.Success()
    }

    private fun engine(vararg services: NextService, granted: Set<String> = emptySet()) =
        ActivityEngine(ServiceRegistry(services.toSet()), PermissionChecker { it in granted })

    private fun speak(text: String) = ServiceCall(serviceId = "speaker", params = mapOf("text" to text))

    @Test fun `la meme variable est reutilisee par plusieurs appels`() = runTest {
        val activity = Activity(
            name = "t",
            variables = listOf(Variable("WORD", "hello")),
            steps = listOf(speak("\$WORD"), speak("say \${WORD}!")),
        )
        val events = engine(speaker).run(activity).toList()

        assertEquals(listOf("hello", "say hello!"), spoken)
        assertEquals(ExecutionEvent.Finished(success = true), events.last())
    }

    @Test fun `la sortie d'un service alimente une variable pour les etapes suivantes`() = runTest {
        val listener = FakeService("listener") { ServiceResult.Success(output = "next") }
        val activity = Activity(
            name = "t",
            steps = listOf(ServiceCall(serviceId = "listener", outputVariable = "HEARD"), speak("I heard \$HEARD")),
        )
        engine(listener, speaker).run(activity).toList()

        assertEquals(listOf("I heard next"), spoken)
    }

    @Test fun `service inconnu arrete la sequence`() = runTest {
        val activity = Activity(name = "t", steps = listOf(ServiceCall(serviceId = "ghost"), speak("never")))
        val events = engine(speaker).run(activity).toList()

        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().single().error is ServiceNotFoundException)
        assertEquals(ExecutionEvent.Finished(success = false), events.last())
        assertTrue(spoken.isEmpty())
    }

    @Test fun `variable non resolue echoue l'etape`() = runTest {
        val events = engine(speaker).run(Activity(name = "t", steps = listOf(speak("\$NOPE")))).toList()

        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().single().error is UnresolvedVariableException)
    }

    @Test fun `permission manquante echoue avant l'appel du service`() = runTest {
        val mic = FakeService("listener", requiredPermissions = listOf("RECORD_AUDIO")) { error("ne doit pas etre appele") }
        val activity = Activity(name = "t", steps = listOf(ServiceCall(serviceId = "listener")))

        val denied = engine(mic).run(activity).toList()
        assertTrue(denied.filterIsInstance<ExecutionEvent.StepFailed>().single().error is PermissionDeniedException)
        assertEquals(listOf("RECORD_AUDIO"), engine(mic).missingPermissions(activity))

        val granted = engine(mic, granted = setOf("RECORD_AUDIO"))
        assertTrue(granted.missingPermissions(activity).isEmpty())
    }

    @Test fun `les valeurs par defaut sont appliquees`() = runTest {
        var seen = -1
        val svc = FakeService("svc", listOf(ParamSpec("n", ParamType.INT, required = false, defaultValue = "3"))) { p ->
            seen = p.int("n")
            ServiceResult.Success()
        }
        engine(svc).run(Activity(name = "t", steps = listOf(ServiceCall(serviceId = "svc")))).toList()

        assertEquals(3, seen)
    }

    @Test fun `un parametre du mauvais type est refuse`() = runTest {
        val svc = FakeService("svc", listOf(ParamSpec("n", ParamType.INT)))
        val activity = Activity(name = "t", steps = listOf(ServiceCall(serviceId = "svc", params = mapOf("n" to "abc"))))
        val events = engine(svc).run(activity).toList()

        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().single().error is InvalidParameterException)
    }

    @Test fun `une exception inattendue est encapsulee`() = runTest {
        val boom = FakeService("boom") { throw IllegalStateException("oups") }
        val events = engine(boom).run(Activity(name = "t", steps = listOf(ServiceCall(serviceId = "boom")))).toList()

        assertTrue(events.filterIsInstance<ExecutionEvent.StepFailed>().single().error is ServiceFailureException)
    }

    private class FakeService(
        override val id: String,
        override val parameters: List<ParamSpec> = emptyList(),
        override val requiredPermissions: List<String> = emptyList(),
        private val onExecute: suspend (ServiceParams) -> ServiceResult = { ServiceResult.Success() },
    ) : NextService {
        override val displayName = id
        override val description = "faux service de test"
        override suspend fun execute(context: ExecutionContext, params: ServiceParams) = onExecute(params)
    }
}
