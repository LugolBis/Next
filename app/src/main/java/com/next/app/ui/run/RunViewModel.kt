package com.next.app.ui.run

import android.Manifest
import android.os.Build
import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.engine.ActivityEngine
import com.next.app.core.model.Activity
import com.next.app.core.permission.PermissionChecker
import com.next.app.run.RunController
import com.next.app.run.StepState
import com.next.app.storage.ActivityRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

data class RunUiState(
    val loading: Boolean = true,
    val title: String = "",
    val steps: List<StepState> = emptyList(),
    val running: Boolean = false,
    /** Une AUTRE activity tourne déjà (une seule exécution à la fois). */
    val busyElsewhere: Boolean = false,
    /** L'exécution en cours est sous Foreground Service (continue écran éteint). */
    val inBackground: Boolean = false,
    /** L'exécution est en pause sur une erreur : l'étape en échec propose « Reprendre ici » (voir [StepState.resumable]). */
    val awaitingResume: Boolean = false,
    /** L'activity contient un service qui exige l'arrière-plan (affiche les conseils notification/batterie). */
    val usesForeground: Boolean = false,
    val message: String? = null,
    /** Permissions bloquantes manquantes (ex. micro). */
    val missingPermissions: List<String> = emptyList(),
    /** Permissions à demander au prochain clic : bloquantes + notification (une seule fois). */
    val permissionsToRequest: List<String> = emptyList(),
    val permissionDenied: Boolean = false,
)

/**
 * Couche mince entre l'écran et [RunController] : l'exécution elle-même ne vit PAS dans le ViewModel
 * (sinon elle s'arrêterait avec l'écran).
 */
@HiltViewModel
class RunViewModel @Inject constructor(
    savedStateHandle: SavedStateHandle,
    private val repository: ActivityRepository,
    private val engine: ActivityEngine,
    private val controller: RunController,
    private val permissions: PermissionChecker,
) : ViewModel() {

    private data class Local(
        val loading: Boolean = true,
        val title: String = "",
        val template: List<StepState> = emptyList(),
        val usesForeground: Boolean = false,
        val message: String? = null,
        val missing: List<String> = emptyList(),
        val notificationMissing: Boolean = false,
        val notificationAsked: Boolean = false,
        val denied: Boolean = false,
    )

    private val activityId: String = checkNotNull(savedStateHandle.get<String>("id"))
    private var activity: Activity? = null
    private val local = MutableStateFlow(Local())

    val state: StateFlow<RunUiState> = combine(local, controller.state) { l, run ->
        val mine = run.activityId == activityId
        RunUiState(
            loading = l.loading,
            title = l.title,
            steps = if (mine) run.steps else l.template,
            running = mine && run.running,
            busyElsewhere = !mine && run.running,
            inBackground = mine && run.running && run.inBackground,
            awaitingResume = mine && run.awaitingResume,
            usesForeground = l.usesForeground,
            message = l.message ?: if (mine) run.message else null,
            missingPermissions = l.missing,
            permissionsToRequest = l.missing + if (l.notificationMissing && !l.notificationAsked) listOf(Manifest.permission.POST_NOTIFICATIONS) else emptyList(),
            permissionDenied = l.denied,
        )
    }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), RunUiState())

    init {
        viewModelScope.launch {
            val loaded = repository.get(activityId)
            if (loaded == null) {
                local.update { it.copy(loading = false, message = "Activity introuvable.") }
                return@launch
            }
            activity = loaded
            local.update {
                it.copy(
                    loading = false,
                    title = loaded.name,
                    template = controller.stepsOf(loaded),
                    usesForeground = controller.needsForeground(loaded),
                )
            }
            refreshPermissions()
        }
    }

    /** Recalcule les permissions manquantes (à appeler au retour de la boîte de dialogue système). */
    fun refreshPermissions() {
        val a = activity ?: return
        local.update {
            it.copy(
                missing = engine.missingPermissions(a),
                // POST_NOTIFICATIONS n'existe qu'à partir d'Android 13.
                notificationMissing = it.usesForeground && Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
                    !permissions.isGranted(Manifest.permission.POST_NOTIFICATIONS),
            )
        }
    }

    /** Résultat de la demande de permissions : démarre si les permissions *bloquantes* sont accordées. */
    fun onPermissionsResult() {
        local.update { it.copy(notificationAsked = true) }
        refreshPermissions()
        if (local.value.missing.isEmpty()) start()
        else local.update { it.copy(denied = true, message = "Permission du micro refusée : l'activity ne peut pas démarrer.") }
    }

    fun start() {
        val a = activity ?: return
        local.update { it.copy(message = null, denied = false) }
        if (!controller.start(a)) {
            local.update { it.copy(message = "Une autre activity est déjà en cours : arrêtez-la d'abord.") }
        }
    }

    fun stop() = controller.stop()

    /** Relance l'étape en échec puis poursuit l'activity (bouton « Reprendre ici »). */
    fun resume() {
        controller.resume()
    }

    override fun onCleared() {
        // Exécution liée à l'écran : on l'arrête en quittant. Exécution sous Foreground Service : elle continue.
        controller.stopIfScreenBound(activityId)
    }
}
