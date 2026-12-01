package com.next.app.run

import android.content.Context
import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.model.SlotRow
import com.next.app.core.model.StepRow
import com.next.app.core.model.StepTree
import com.next.app.core.registry.ServiceRegistry
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancelAndJoin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Propriétaire **unique** de l'exécution d'une activity (une à la fois). Contrairement à un
 * ViewModel, il survit à l'écran : c'est ce qui permet de continuer écran éteint.
 *
 * Si l'activity contient un service `requiresForeground` (ex. `listener`), le contrôleur démarre
 * [RunForegroundService] (notification persistante, type `microphone`, wake lock) pendant l'exécution
 * et l'arrête à la fin. Sinon l'exécution reste liée à l'écran (voir `RunViewModel.onCleared`).
 */
@Singleton
class RunController @Inject constructor(
    @ApplicationContext private val context: Context,
    private val engine: ActivityEngine,
    private val registry: ServiceRegistry,
) {
    // Main.immediate : les services (SpeechRecognizer, TTS) sont conçus pour le thread principal.
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val _state = MutableStateFlow(RunState())
    val state: StateFlow<RunState> = _state.asStateFlow()

    private var job: Job? = null

    /** Numéro de l'exécution courante : empêche une exécution annulée de perturber la suivante. */
    @Volatile
    private var currentRun = 0

    /** Vrai si une étape quelconque — y compris imbriquée dans un bloc — exige l'arrière-plan. */
    fun needsForeground(activity: Activity): Boolean =
        StepTree.allSteps(activity.steps).any { registry.find(it.serviceId)?.requiresForeground == true }

    /**
     * Lignes « en attente » d'une activity (affichage avant/pendant l'exécution) : étapes **et** en-têtes d'emplacements,
     * aplatis avec leur profondeur.
     */
    fun stepsOf(activity: Activity): List<StepState> =
        StepTree.flatten(activity.steps, { id -> registry.find(id)?.slots.orEmpty() }).mapNotNull { row ->
            when (row) {
                is StepRow -> StepState(
                    id = row.step.id,
                    label = registry.find(row.step.serviceId)?.displayName ?: row.step.serviceId,
                    params = row.step.params.entries.joinToString { "${it.key}=${it.value}" },
                    depth = row.depth,
                    number = row.number,
                )
                is SlotRow -> StepState(id = row.key, label = row.spec.label, depth = row.depth, kind = RowKind.SLOT)
                else -> null
            }
        }

    /** Démarre [activity] ; renvoie faux si une exécution est déjà en cours. */
    @Synchronized
    fun start(activity: Activity): Boolean {
        if (_state.value.running) return false
        val background = needsForeground(activity)
        val myRun = ++currentRun
        _state.value = RunState(activity.id, activity.name, stepsOf(activity), running = true, inBackground = background)

        if (background) {
            try {
                RunForegroundService.start(context, activity.id, activity.name)
            } catch (e: Exception) { // SecurityException, ForegroundServiceStartNotAllowedException…
                _state.update { it.copy(running = false, message = "Impossible de démarrer le service d'arrière-plan : ${e.message}") }
                return true
            }
        }

        val previous = job
        job = scope.launch {
            previous?.cancelAndJoin() // l'ancienne exécution libère micro/voix avant que la nouvelle démarre
            try {
                engine.run(activity).collect { reduce(it) }
            } finally {
                registry.releaseAll()
                if (currentRun == myRun) {
                    _state.update { it.copy(running = false) }
                    if (background) RunForegroundService.stop(context)
                }
            }
        }
        return true
    }

    /** Interrompt l'exécution en cours (bouton « Arrêter », action de la notification). */
    fun stop(reason: String = "Exécution interrompue.") {
        job?.cancel()
        _state.update { s ->
            if (!s.running) s
            else s.copy(
                running = false,
                message = reason,
                steps = s.steps.map { if (it.status == StepStatus.RUNNING) it.copy(status = StepStatus.PENDING) else it },
            )
        }
    }

    /** Arrête l'exécution de [activityId] si elle est liée à l'écran (pas de Foreground Service). */
    fun stopIfScreenBound(activityId: String) {
        val s = _state.value
        if (s.running && s.activityId == activityId && !s.inBackground) stop()
    }

    /** Signale une erreur fatale venue du Foreground Service (démarrage refusé par Android). */
    fun fail(message: String) = stop(message)

    private fun reduce(event: ExecutionEvent) = _state.update { s ->
        when (event) {
            is ExecutionEvent.Started -> s
            is ExecutionEvent.StepStarted -> s.withStep(event.stepId) { it.copy(status = StepStatus.RUNNING, detail = null) }
            is ExecutionEvent.StepSucceeded -> s.withStep(event.stepId) {
                it.copy(status = StepStatus.DONE, detail = event.output?.let { out -> "Sortie : $out" })
            }
            is ExecutionEvent.StepFailed -> s.withStep(event.stepId) {
                it.copy(
                    status = StepStatus.FAILED,
                    detail = if (event.nested) "↳ une étape imbriquée a échoué" else event.error.message,
                )
            }
            is ExecutionEvent.IterationStarted -> s.startIteration(event.stepId, event.iteration)
            is ExecutionEvent.Finished -> s.copy(
                running = false,
                message = if (event.success) "Activity terminée." else "Activity arrêtée sur une erreur.",
            )
        }
    }

    private fun RunState.withStep(id: String, transform: (StepState) -> StepState) =
        copy(steps = steps.map { if (it.id == id) transform(it) else it })

    /**
     * Début de l'itération [iteration] d'un bloc : on mémorise le numéro et on remet « en attente » tout ce qui est
     * imbriqué dedans (lignes suivantes plus profondes), pour que chaque tour s'affiche proprement.
     */
    private fun RunState.startIteration(id: String, iteration: Int): RunState {
        val start = steps.indexOfFirst { it.id == id }
        if (start < 0) return this
        val depth = steps[start].depth
        var end = start + 1
        while (end < steps.size && steps[end].depth > depth) end++
        return copy(
            steps = steps.mapIndexed { i, row ->
                when {
                    i == start -> row.copy(iteration = iteration)
                    i in (start + 1) until end -> row.copy(status = StepStatus.PENDING, detail = null, iteration = null)
                    else -> row
                }
            },
        )
    }
}
