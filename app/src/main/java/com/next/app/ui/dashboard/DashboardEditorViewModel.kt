package com.next.app.ui.dashboard

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.bi.BiNames
import com.next.app.core.bi.DashboardValidator
import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.core.model.Widget
import com.next.app.core.model.WidgetType
import com.next.app.storage.ActivityRepository
import com.next.app.storage.DashboardRepository
import com.next.app.ui.navigation.NEW_ACTIVITY_ID
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

data class DashboardEditorState(
    val loading: Boolean = true,
    val isNew: Boolean = true,
    val draft: Dashboard = Dashboard(name = "", activityId = ""),
    val activities: List<Activity> = emptyList(),
    val issues: List<String> = emptyList(),
    val showIssues: Boolean = false,
    val saved: Boolean = false,
) {
    /** Variables proposées comme suggestions : celles que l'activity ciblée enregistre via BI. */
    val variableSuggestions: List<String>
        get() = activities.firstOrNull { it.id == draft.activityId }?.let(BiNames::recordedVariables).orEmpty()
}

@HiltViewModel
class DashboardEditorViewModel @Inject constructor(
    savedStateHandle: SavedStateHandle,
    private val dashboards: DashboardRepository,
    private val activitiesRepository: ActivityRepository,
) : ViewModel() {

    private val dashboardId: String = checkNotNull(savedStateHandle.get<String>("id"))
    private val _state = MutableStateFlow(DashboardEditorState())
    val state: StateFlow<DashboardEditorState> = _state.asStateFlow()

    init {
        viewModelScope.launch {
            val activities = activitiesRepository.activities.first()
            val existing = if (dashboardId == NEW_ACTIVITY_ID) null else dashboards.get(dashboardId)
            _state.update {
                it.copy(
                    loading = false,
                    isNew = existing == null,
                    activities = activities,
                    // Nouveau dashboard : on présélectionne la première activity pour gagner un clic.
                    draft = existing ?: it.draft.copy(activityId = activities.firstOrNull()?.id.orEmpty()),
                )
            }
        }
    }

    fun setName(value: String) = edit { it.copy(name = value) }
    fun setActivity(id: String) = edit { it.copy(activityId = id) }
    fun setLastRuns(text: String) = edit { it.copy(filters = it.filters.copy(lastRuns = text.toIntOrNull()?.takeIf { n -> n > 0 })) }
    fun setSinceDays(text: String) = edit { it.copy(filters = it.filters.copy(sinceDays = text.toIntOrNull()?.takeIf { n -> n > 0 })) }

    fun addWidget(type: WidgetType) = edit { it.copy(widgets = it.widgets + Widget(type = type)) }
    fun removeWidget(index: Int) = edit { it.copy(widgets = it.widgets.filterIndexed { i, _ -> i != index }) }
    fun updateWidget(index: Int, transform: (Widget) -> Widget) =
        edit { d -> d.copy(widgets = d.widgets.mapIndexed { i, w -> if (i == index) transform(w) else w }) }

    fun save() {
        val draft = _state.value.draft.let { it.copy(name = it.name.trim()) }
        val issues = DashboardValidator.validate(draft, _state.value.activities.map { it.id }.toSet())
        if (issues.isNotEmpty()) {
            _state.update { it.copy(issues = issues, showIssues = true) }
            return
        }
        viewModelScope.launch {
            dashboards.save(draft)
            _state.update { it.copy(saved = true) }
        }
    }

    private fun edit(transform: (Dashboard) -> Dashboard) = _state.update { s ->
        val draft = transform(s.draft)
        s.copy(
            draft = draft,
            issues = if (s.showIssues) DashboardValidator.validate(draft, s.activities.map { it.id }.toSet()) else s.issues,
        )
    }
}
