package com.next.app.ui.editor

import androidx.lifecycle.SavedStateHandle
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.engine.ScopeWalker
import com.next.app.core.engine.ValidationIssue
import com.next.app.core.model.Activity
import com.next.app.core.model.MoveTarget
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.StepTree
import com.next.app.core.model.Variable
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.NextService
import com.next.app.core.service.SlotSpec
import com.next.app.storage.ActivityRepository
import com.next.app.storage.NextJson
import com.next.app.ui.navigation.NEW_ACTIVITY_ID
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
    /** Recalculés à chaque modification ; les erreurs ne s'affichent qu'après 1er save, les avertissements toujours. */
    val issues: List<ValidationIssue> = emptyList(),
    val showIssues: Boolean = false,
    val saved: Boolean = false,
    /** Étape qui vient d'être déplacée : l'UI la met brièvement en évidence. */
    val movedStepId: String? = null,
    /** Message d'erreur lors de l'import d'un fichier JSON (affiché en snackbar). */
    val importError: String? = null,
    /** Étapes repliées (par id) : persiste à travers les recompositions et déplacements. */
    val collapsedStepIds: Set<String> = emptySet(),
    /** Variables visibles juste avant chaque étape (par id), portée des blocs comprise. */
    val visibleVariables: Map<String, List<String>> = emptyMap(),
)

/**
 * Édition d'une activity sous forme d'**arbre d'étapes** (blocs imbriqués). Toutes les opérations visent une étape par
 * son `id` et délèguent à [StepTree] (fonctions pures, testées). Import JSON et repli d'étape sont gérés ici pour
 * survivre aux changements de configuration.
 */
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
            _state.update {
                val draft = existing ?: it.draft
                it.copy(loading = false, isNew = existing == null, draft = draft).analyzed(draft)
            }
        }
    }

    // --- Slots & cibles de déplacement (arbre) ---
    fun slotsOf(serviceId: String): List<SlotSpec> = registry.find(serviceId)?.slots.orEmpty()

    fun moveTargets(stepId: String): List<MoveTarget> = StepTree.moveTargets(
        _state.value.draft.steps, stepId, ::slotsOf,
        isStandalone = { id -> registry.find(id)?.standalone != false },
        nameOf = { id -> registry.find(id)?.displayName ?: id },
    )

    /**
     * Services proposables à la fin de l'emplacement [slot] du bloc [parentId] (`null` : la racine) : ceux que
     * l'emplacement admet explicitement (ex. « Cases » d'un `match` : `case` seulement), sinon les services autonomes.
     */
    fun servicesFor(parentId: String?, slot: String?): List<NextService> {
        val owner = parentId?.let { StepTree.find(_state.value.draft.steps, it) }
        val accepted = owner?.let { slotsOf(it.serviceId).firstOrNull { spec -> spec.name == slot }?.accepts }
        return if (accepted != null) services.filter { it.id in accepted } else services.filter { it.standalone }
    }

    // --- Activity ---
    fun setName(value: String) = edit { it.copy(name = value) }
    fun setDescription(value: String) = edit { it.copy(description = value) }

    // --- Variables globales ---
    fun addVariable() = edit { it.copy(variables = it.variables + Variable(name = "VAR${it.variables.size + 1}")) }
    fun updateVariable(index: Int, name: String, value: String) =
        edit { it.copy(variables = it.variables.mapIndexed { i, v -> if (i == index) Variable(name, value) else v }) }
    fun removeVariable(index: Int) =
        edit { it.copy(variables = it.variables.filterIndexed { i, _ -> i != index }) }

    // --- Étapes (arbre) ---
    /** Ajoute une étape à la fin de la racine (`parentId == null`) ou d'un emplacement de bloc. */
    fun addStep(parentId: String?, slot: String?, serviceId: String) =
        edit { it.copy(steps = StepTree.append(it.steps, parentId, slot, ServiceCall(serviceId = serviceId))) }

    fun changeService(stepId: String, serviceId: String) {
        val keptSlots = slotsOf(serviceId).map { it.name }.toSet()
        updateStep(stepId) {
            it.copy(
                serviceId = serviceId,
                params = emptyMap(),
                slots = it.slots.filterKeys { name -> name in keptSlots },
            )
        }
    }

    fun setParam(stepId: String, name: String, value: String) =
        updateStep(stepId) { it.copy(params = it.params + (name to value)) }

    fun setOutputVariable(stepId: String, value: String) =
        updateStep(stepId) { it.copy(outputVariable = value.ifBlank { null }) }

    fun removeStep(stepId: String) = edit { it.copy(steps = StepTree.remove(it.steps, stepId)) }

    private var highlightJob: Job? = null

    /**
     * Monte (−1) ou descend (+1) une étape parmi ses voisines. L'UI anime le changement de position (`animateItem`) et
     * surligne l'étape déplacée pendant [HIGHLIGHT_MS].
     */
    fun moveStep(stepId: String, delta: Int) {
        val before = _state.value.draft.steps
        val after = StepTree.moveWithin(before, stepId, delta)
        if (after == before) return
        edit { it.copy(steps = after) }
        highlight(stepId)
    }

    /** Déplace une étape (avec son contenu) à la fin d'un autre emplacement : « Déplacer vers… ». */
    fun moveStepTo(stepId: String, target: MoveTarget) {
        val before = _state.value.draft.steps
        val after = StepTree.moveTo(before, stepId, target.parentId, target.slot)
        if (after == before) return
        edit { it.copy(steps = after) }
        highlight(stepId)
    }

    // --- Repli/dépli d'une étape ---
    fun toggleStepCollapsed(stepId: String) = _state.update { s ->
        s.copy(
            collapsedStepIds = if (stepId in s.collapsedStepIds)
                s.collapsedStepIds - stepId
            else
                s.collapsedStepIds + stepId,
        )
    }

    // --- Import JSON ---
    fun importActivity(text: String) {
        val imported = try {
            NextJson.decodeFromString(Activity.serializer(), text)
        } catch (e: Exception) {
            _state.update {
                it.copy(importError = "Fichier JSON invalide : ${e.message ?: "format inattendu"}")
            }
            return
        }
        // On conserve l'id du brouillon courant pour ne pas casser la navigation.
        val draft = imported.copy(id = _state.value.draft.id)
        _state.update { s ->
            s.copy(draft = draft, showIssues = false, importError = null).analyzed(draft)
        }
    }

    fun reportImportError(message: String) =
        _state.update { it.copy(importError = message) }

    fun clearImportError() =
        _state.update { it.copy(importError = null) }

    // --- Sauvegarde ---
    fun save() {
        val draft = _state.value.draft.let { it.copy(name = it.name.trim()) }
        val blocking = ActivityValidator.validate(draft, registry).filterNot { it.warning }
        if (blocking.isNotEmpty()) {
            _state.update { it.copy(showIssues = true) }
            return
        }
        viewModelScope.launch {
            repository.save(draft)
            _state.update { it.copy(saved = true) }
        }
    }

    // --- Utilitaires ---
    private fun updateStep(stepId: String, transform: (ServiceCall) -> ServiceCall) =
        edit { it.copy(steps = StepTree.update(it.steps, stepId, transform)) }

    private fun edit(transform: (Activity) -> Activity) = _state.update { s ->
        val draft = transform(s.draft)
        s.copy(draft = draft).analyzed(draft)
    }

    private fun EditorState.analyzed(draft: Activity): EditorState = copy(
        issues = ActivityValidator.validate(draft, registry),
        visibleVariables = ScopeWalker.visibleBefore(draft, registry),
    )

    private fun highlight(stepId: String) {
        _state.update { it.copy(movedStepId = stepId) }
        highlightJob?.cancel()
        highlightJob = viewModelScope.launch {
            delay(HIGHLIGHT_MS)
            _state.update { it.copy(movedStepId = null) }
        }
    }

    private companion object {
        const val HIGHLIGHT_MS = 900L
    }
}
