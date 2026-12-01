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
import com.next.app.storage.NextJson
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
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
    /** Étape qui vient d'être déplacée (monter/descendre) : l'UI la met brièvement en évidence. */
    val movedStepId: String? = null,
    /** Message d'erreur lors de l'import d'un fichier JSON (affiché en snackbar). */
    val importError: String? = null,
    val collapsedStepIds: Set<String> = emptySet(),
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

    private var highlightJob: Job? = null

    /**
     * Déplace une étape de [delta] rang (−1 = monter, +1 = descendre). L'UI anime le changement de
     * position (`animateItem`) et surligne l'étape déplacée pendant [HIGHLIGHT_MS].
     */
    fun moveStep(index: Int, delta: Int) {
        val steps = _state.value.draft.steps
        val target = index + delta
        if (index !in steps.indices || target !in steps.indices) return
        val movedId = steps[index].id
        edit { activity -> activity.copy(steps = activity.steps.toMutableList().apply { add(target, removeAt(index)) }) }
        _state.update { it.copy(movedStepId = movedId) }
        highlightJob?.cancel()
        highlightJob = viewModelScope.launch {
            delay(HIGHLIGHT_MS)
            _state.update { it.copy(movedStepId = null) }
        }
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

    // Import an activity from a JSON file
    fun importActivity(text: String) {
        val imported = try {
            NextJson.decodeFromString(Activity.serializer(), text)
        } catch (e: Exception) {
            _state.update {
                it.copy(importError = "Fichier JSON invalide : ${e.message ?: "format inattendu"}")
            }
            return
        }
        _state.update { s ->
            s.copy(
                draft = imported.copy(id = s.draft.id),
                issues = emptyList(),
                showIssues = false,
                importError = null,
            )
        }
    }

    fun reportImportError(message: String) =
        _state.update { it.copy(importError = message) }

    fun clearImportError() =
        _state.update { it.copy(importError = null) }

    fun toggleStepCollapsed(stepId: String) = _state.update { s ->
        s.copy(
            collapsedStepIds = if (stepId in s.collapsedStepIds)
                s.collapsedStepIds - stepId
            else
                s.collapsedStepIds + stepId,
        )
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

    private companion object {
        const val HIGHLIGHT_MS = 900L
    }
}
