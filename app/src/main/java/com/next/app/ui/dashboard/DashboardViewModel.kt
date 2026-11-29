package com.next.app.ui.dashboard

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.bi.DashboardEvaluator
import com.next.app.core.bi.DashboardResult
import com.next.app.storage.DashboardRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

data class DashboardUiState(
    val loading: Boolean = true,
    val dashboardId: String = "",
    val title: String = "",
    val result: DashboardResult? = null,
    val error: String? = null,
)

/** Charge un dashboard puis demande son évaluation à la BI : le ViewModel ne calcule rien. */
@HiltViewModel
class DashboardViewModel @Inject constructor(
    savedStateHandle: SavedStateHandle,
    private val dashboards: DashboardRepository,
    private val evaluator: DashboardEvaluator,
) : ViewModel() {

    private val dashboardId: String = checkNotNull(savedStateHandle.get<String>("id"))
    private val _state = MutableStateFlow(DashboardUiState(dashboardId = dashboardId))
    val state: StateFlow<DashboardUiState> = _state.asStateFlow()

    /** (Ré)évalue le dashboard : appelé à chaque retour sur l'écran (après une édition ou un nouveau run). */
    fun refresh() {
        viewModelScope.launch {
            _state.update { it.copy(loading = true, error = null) }
            try {
                val dashboard = dashboards.get(dashboardId)
                if (dashboard == null) {
                    _state.update { it.copy(loading = false, error = "DashBoard introuvable.") }
                } else {
                    val result = evaluator.evaluate(dashboard)
                    _state.update { it.copy(loading = false, title = dashboard.name, result = result) }
                }
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                _state.update { it.copy(loading = false, error = "Impossible de calculer les statistiques : ${e.message}") }
            }
        }
    }
}
