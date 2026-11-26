package com.next.app.ui.editor

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.engine.ValidationIssue
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.NextService
import com.next.app.storage.ActivityRepository
import com.next.app.ui.navigation.NEW_ACTIVITY_ID
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import javax.inject.Inject

data class EditorState(
    val loading: Boolean = true,
    val isNew: Boolean = true,
    val draft: Activity = Activity(name = ""),
    val issues: List<ValidationIssue> = emptyList(),
    /** Les erreurs ne s'affichent qu'après une première tentative d'enregistrement. */
    val showIssues: Boolean = false,
    val saved: Boolean = false,
)

@HiltViewModel
class ActivityEditorViewModel @Inject constructor(
    savedStateHandle: SavedStateHandle,
    private val repository: ActivityRepository,
    private val registry: ServiceRegistry,
) : ViewModel() {

    val services: List<NextService> = registry.all()

    private val activityId: String = checkNotNull(savedStateHandle.get<String>("id"))
    private val _state = MutableStateFlow(EditorState())
    val state: StateFlow<EditorState> = _state.asStateFlow()

    init {
        viewModelScope.launch {
            val existing = if (activityId == NEW_ACTIVITY_ID) null else repository.get(activityId)
            _state.update { it.copy(loading = false, isNew = existing == null, draft = existing ?: it.draft) }
        }
    }

    // --- Activity ---------------------------------------------------------------------------
    fun setName(value: String) = edit { it.copy(name = value) }
    fun setDescription(value: String) = edit { it.copy(description = value) }

    // --- Variables globales -----------------------------------------------------------------
    fun addVariable() = edit { it.copy(variables = it.variables + Variable(name = "VAR${it.variables.size + 1}")) }
    fun updateVariable(index: Int, name: String, value: String) =
        edit { it.copy(variables = it.variables.replaceAt(index) { Variable(name, value) }) }
    fun removeVariable(index: Int) =
        edit { it.copy(variables = it.variables.filterIndexed { i, _ -> i != index }) }

    // --- Étapes -----------------------------------------------------------------------------
    fun addStep() {
        val first = services.firstOrNull() ?: return
        edit { it.copy(steps = it.steps + ServiceCall(serviceId = first.id)) }
    }

    fun changeService(index: Int, serviceId: String) =
        updateStep(index) { it.copy(serviceId = serviceId, params = emptyMap()) }

    fun setParam(index: Int, name: String, value: String) =
        updateStep(index) { it.copy(params = it.params + (name to value)) }

    fun setOutputVariable(index: Int, value: String) =
        updateStep(index) { it.copy(outputVariable = value.ifBlank { null }) }

    fun moveStep(index: Int, delta: Int) = edit { activity ->
        val target = index + delta
        if (target !in activity.steps.indices) activity
        else activity.copy(steps = activity.steps.toMutableList().apply { add(target, removeAt(index)) })
    }

    fun removeStep(index: Int) = edit { it.copy(steps = it.steps.filterIndexed { i, _ -> i != index }) }

    // --- Sauvegarde -------------------------------------------------------------------------
    fun save() {
        val draft = _state.value.draft.let { it.copy(name = it.name.trim()) }
        val issues = ActivityValidator.validate(draft, registry)
        if (issues.isNotEmpty()) {
            _state.update { it.copy(issues = issues, showIssues = true) }
            return
        }
        viewModelScope.launch {
            repository.save(draft)
            _state.update { it.copy(saved = true) }
        }
    }

    // --- Utilitaires ------------------------------------------------------------------------
    private fun updateStep(index: Int, transform: (ServiceCall) -> ServiceCall) =
        edit { it.copy(steps = it.steps.replaceAt(index, transform)) }

    private fun edit(transform: (Activity) -> Activity) = _state.update { s ->
        val draft = transform(s.draft)
        s.copy(draft = draft, issues = if (s.showIssues) ActivityValidator.validate(draft, registry) else s.issues)
    }

    private fun <T> List<T>.replaceAt(index: Int, transform: (T) -> T): List<T> =
        mapIndexed { i, element -> if (i == index) transform(element) else element }
}
