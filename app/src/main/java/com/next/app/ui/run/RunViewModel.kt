package com.next.app.ui.run

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.registry.ServiceRegistry
import com.next.app.storage.ActivityRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

enum class StepStatus { PENDING, RUNNING, DONE, FAILED }

data class StepUi(
    val label: String,
    val params: String,
    val status: StepStatus = StepStatus.PENDING,
    val detail: String? = null,
)

data class RunUiState(
    val loading: Boolean = true,
    val title: String = "",
    val steps: List<StepUi> = emptyList(),
    val running: Boolean = false,
    val message: String? = null,
    val missingPermissions: List<String> = emptyList(),
    val permissionDenied: Boolean = false,
)

@HiltViewModel
class RunViewModel @Inject constructor(
    savedStateHandle: SavedStateHandle,
    private val repository: ActivityRepository,
    private val engine: ActivityEngine,
    private val registry: ServiceRegistry,
) : ViewModel() {

    private val activityId: String = checkNotNull(savedStateHandle.get<String>("id"))
    private var activity: Activity? = null
    private var job: Job? = null

    private val _state = MutableStateFlow(RunUiState())
    val state: StateFlow<RunUiState> = _state.asStateFlow()

    init {
        viewModelScope.launch {
            val loaded = repository.get(activityId)
            if (loaded == null) {
                _state.update { it.copy(loading = false, message = "Activity introuvable.") }
                return@launch
            }
            activity = loaded
            _state.value = RunUiState(
                loading = false,
                title = loaded.name,
                steps = loaded.steps.map { step ->
                    StepUi(
                        label = registry.find(step.serviceId)?.displayName ?: step.serviceId,
                        params = step.params.entries.joinToString { "${it.key}=${it.value}" },
                    )
                },
                missingPermissions = engine.missingPermissions(loaded),
            )
        }
    }

    /** À rappeler après le retour de la boîte de dialogue de permission. */
    fun refreshPermissions() {
        val a = activity ?: return
        _state.update { it.copy(missingPermissions = engine.missingPermissions(a)) }
    }

    fun onPermissionDenied() {
        _state.update { it.copy(permissionDenied = true, message = "Permission du micro refusée : l'activity ne peut pas démarrer.") }
    }

    fun start() {
        val a = activity ?: return
        job?.cancel()
        _state.update { s ->
            s.copy(
                running = true,
                message = null,
                permissionDenied = false,
                steps = s.steps.map { it.copy(status = StepStatus.PENDING, detail = null) },
            )
        }
        job = viewModelScope.launch { engine.run(a).collect { onEvent(it) } }
    }

    fun stop() {
        job?.cancel() // annule le service en cours (micro et voix libérés)
        _state.update { s ->
            s.copy(
                running = false,
                message = "Exécution interrompue.",
                steps = s.steps.map { if (it.status == StepStatus.RUNNING) it.copy(status = StepStatus.PENDING) else it },
            )
        }
    }

    private fun onEvent(event: ExecutionEvent) = _state.update { s ->
        when (event) {
            is ExecutionEvent.Started -> s
            is ExecutionEvent.StepStarted -> s.withStep(event.index) { it.copy(status = StepStatus.RUNNING) }
            is ExecutionEvent.StepSucceeded -> s.withStep(event.index) {
                it.copy(status = StepStatus.DONE, detail = event.output?.let { out -> "Sortie : $out" })
            }
            is ExecutionEvent.StepFailed -> s.withStep(event.index) {
                it.copy(status = StepStatus.FAILED, detail = event.error.message)
            }
            is ExecutionEvent.Finished -> s.copy(
                running = false,
                message = if (event.success) "Activity terminée." else "Activity arrêtée sur une erreur.",
            )
        }
    }

    private fun RunUiState.withStep(index: Int, transform: (StepUi) -> StepUi) =
        copy(steps = steps.mapIndexed { i, step -> if (i == index) transform(step) else step })

    override fun onCleared() {
        registry.releaseAll() // libère le moteur TTS, etc. quand l'écran est quitté
    }
}
