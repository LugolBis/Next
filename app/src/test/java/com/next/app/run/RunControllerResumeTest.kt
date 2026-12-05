package com.next.app.run

import android.content.ContextWrapper
import com.next.app.core.engine.ActivityEngine
import com.next.app.core.model.Activity
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.services.LoopService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/**
 * Reprise après erreur côté contrôleur : l'étape en échec propose « Reprendre ici » (état observé par l'écran et la
 * notification), « Reprendre » relance l'activity là où elle s'est arrêtée, « Arrêter » renonce comme avant.
 *
 * Le contrôleur vit sur `Dispatchers.Main.immediate` : on le remplace par `Unconfined` et on attend les états voulus
 * (les `delay` des boucles reprennent sur un autre thread).
 */
class RunControllerResumeTest {

    private var probeCalls = 0
    private var flakyCalls = 0
    private var failOn: Set<Int> = emptySet()

    private val probe = ScriptedService("probe") { _, _ -> probeCalls++; "ok" }
    private val flaky = ScriptedService("flaky") { _, _ ->
        flakyCalls++
        if (flakyCalls in failOn) throw ServiceUnavailableException("micro occupé")
        "done"
    }

    private lateinit var controller: RunController

    @Before fun setUp() {
        Dispatchers.setMain(Dispatchers.Unconfined)
        val registry = ServiceRegistry(setOf(LoopService(), probe, flaky))
        controller = RunController(ContextWrapper(null), ActivityEngine(registry, PermissionChecker { true }), registry)
    }

    @After fun tearDown() {
        controller.stop()
        Dispatchers.resetMain()
    }

    private fun awaitState(timeoutMs: Long = 5_000, condition: (RunState) -> Boolean): RunState {
        val deadline = System.nanoTime() + timeoutMs * 1_000_000
        while (System.nanoTime() < deadline) {
            controller.state.value.let { if (condition(it)) return it }
            Thread.sleep(5)
        }
        throw AssertionError("État attendu non atteint : ${controller.state.value}")
    }

    private fun RunState.row(id: String) = steps.first { it.id == id }

    @Test fun `une etape en echec propose la reprise puis l'activity se termine apres Reprendre`() {
        failOn = setOf(2) // 2ᵉ itération
        val failing = step("flaky")
        val loop = loopStep(times = "3", index = "I", body = listOf(step("probe"), failing))
        val activity = Activity(id = "a1", name = "t", steps = listOf(loop))

        assertTrue(controller.start(activity))
        val paused = awaitState { it.awaitingResume }

        assertTrue("l'exécution reste en cours pendant la pause", paused.running)
        assertEquals("une seule étape propose la reprise : celle qui a échoué", listOf(failing.id), paused.steps.filter { it.resumable }.map { it.id })
        assertEquals(StepStatus.FAILED, paused.row(failing.id).status)
        assertEquals("micro occupé", paused.row(failing.id).detail)
        assertEquals("le bloc parent n'échoue pas : il attend", StepStatus.RUNNING, paused.row(loop.id).status)
        assertTrue(paused.progressText().startsWith("En pause"))
        assertFalse("une autre activity ne peut pas démarrer pendant la pause", controller.start(Activity(id = "a2", name = "autre", steps = listOf(step("probe")))))

        assertTrue(controller.resume())
        assertFalse("un second clic ne fait rien", controller.resume())

        val done = awaitState { !it.running }
        assertEquals("Activity terminée.", done.message)
        assertTrue(done.steps.none { it.resumable })
        assertEquals(StepStatus.DONE, done.row(failing.id).status)
        assertEquals(StepStatus.DONE, done.row(loop.id).status)
        assertEquals("l'itération 2 n'est pas rejouée : 3 passages", 3, probeCalls)
        assertEquals("3 itérations + 1 reprise", 4, flakyCalls)
    }

    @Test fun `arreter pendant la pause deroule l'echec comme avant`() {
        failOn = setOf(1)
        val failing = step("flaky")
        val loop = loopStep(times = "2", index = "I", body = listOf(failing))
        assertTrue(controller.start(Activity(id = "a1", name = "t", steps = listOf(loop))))
        awaitState { it.awaitingResume }

        controller.stop()

        val stopped = awaitState { !it.running }
        assertEquals("Activity arrêtée sur une erreur.", stopped.message)
        assertEquals(StepStatus.FAILED, stopped.row(failing.id).status)
        assertEquals(StepStatus.FAILED, stopped.row(loop.id).status)
        assertEquals("↳ une étape imbriquée a échoué", stopped.row(loop.id).detail)
        assertTrue("plus de bouton après l'arrêt", stopped.steps.none { it.resumable })
        assertFalse(controller.resume())
    }

    @Test fun `fermer l'ecran pendant la pause annule l'execution`() {
        failOn = setOf(1)
        val activity = Activity(id = "a1", name = "t", steps = listOf(step("flaky"), step("probe")))
        assertTrue(controller.start(activity))
        awaitState { it.awaitingResume }

        controller.stopIfScreenBound("a1")

        val state = controller.state.value
        assertFalse(state.running)
        assertEquals("Exécution interrompue.", state.message)
        assertTrue(state.steps.none { it.resumable })
        assertFalse("rien à reprendre une fois annulée", controller.resume())
        assertEquals("l'étape suivante n'a jamais tourné", 0, probeCalls)
    }

    @Test fun `une nouvelle activity peut demarrer apres une reprise terminee`() {
        failOn = setOf(1)
        assertTrue(controller.start(Activity(id = "a1", name = "t", steps = listOf(step("flaky")))))
        awaitState { it.awaitingResume }
        controller.resume()
        awaitState { !it.running }

        assertTrue(controller.start(Activity(id = "a2", name = "suite", steps = listOf(step("probe")))))
        assertEquals("Activity terminée.", awaitState { !it.running && it.activityId == "a2" }.message)
    }

    @Test fun `sans pause, reprendre ne fait rien`() {
        assertFalse(controller.resume())
        assertNull(controller.state.value.message)
        controller.stop() // inactif : sans effet, sans erreur
        assertFalse(controller.state.value.running)
    }
}
