package com.next.app.ui.dashboard

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.model.Dashboard
import com.next.app.storage.ActivityRepository
import com.next.app.storage.DashboardRepository
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch
import javax.inject.Inject

/** Un dashboard + le nom de l'activity qu'il cible (`null` si cette activity a été supprimée). */
data class DashboardItem(val dashboard: Dashboard, val activityName: String?)

@HiltViewModel
class DashboardListViewModel @Inject constructor(
    private val dashboards: DashboardRepository,
    activities: ActivityRepository,
) : ViewModel() {

    /** `null` tant que les fichiers JSON ne sont pas chargés. */
    val items: StateFlow<List<DashboardItem>?> =
        combine(dashboards.dashboards, activities.activities) { list, acts ->
            val names = acts.associate { it.id to it.name }
            list.map { DashboardItem(it, names[it.activityId]) }
        }.stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    fun delete(id: String) {
        viewModelScope.launch { dashboards.delete(id) }
    }
}
