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
import com.next.app.core.service.DownloadCheck
import com.next.app.core.service.DownloadCheckError
import com.next.app.core.service.DownloadOutcome
import com.next.app.core.service.DownloadableResource
import com.next.app.core.service.NextService
import com.next.app.core.service.SlotSpec
import com.next.app.storage.ActivityRepository
import com.next.app.storage.NextJson
import com.next.app.ui.navigation.NEW_ACTIVITY_ID
import dagger.hilt.android.lifecycle.HiltViewModel
import kotlinx.coroutines.CancellationException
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
    /** Vrai pendant le contrôle des ressources manquantes qui suit un clic sur « Enregistrer » (évite le double clic). */
    val checkingDownloads: Boolean = false,
    /** Pop-up « ressources à télécharger » ; `null` = fermée. */
    val downloadPrompt: DownloadPrompt? = null,
)

/**
 * Contenu de la pop-up ouverte à l'enregistrement quand le contrôle des services trouve des ressources à télécharger
 * ([items]) et/ou des problèmes à signaler ([issues], affichés en rouge).
 *
 * @property running un téléchargement est en cours.
 * @property checking le contrôle est relancé (« Réessayer »).
 */
data class DownloadPrompt(
    val items: List<DownloadItem>,
    val issues: List<DownloadIssue> = emptyList(),
    val running: Boolean = false,
    val checking: Boolean = false,
)

/** Un problème remonté par le contrôle de [source] (nom du service) ; voir [DownloadCheckError]. */
data class DownloadIssue(val source: String, val error: DownloadCheckError)

/** Une ressource proposée (voir [DownloadableResource]) et l'avancement de son téléchargement. */
data class DownloadItem(
    val key: String,
    val title: String,
    val description: String,
    val status: DownloadStatus = DownloadStatus.Pending,
)

sealed interface DownloadStatus {
    /** Pas encore demandé. */
    data object Pending : DownloadStatus
    /** En cours ; [percent] est `null` tant que le système n'a rien annoncé (barre indéterminée). */
    data class Downloading(val percent: Int?) : DownloadStatus
    data object Done : DownloadStatus
    /** Planifié par le système (ex. attente du Wi-Fi) : se poursuit sans l'application. */
    data object Scheduled : DownloadStatus
    data class Failed(val message: String) : DownloadStatus
}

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
    private var pendingDraft: Activity? = null
    private var pendingResources: Map<String, DownloadableResource> = emptyMap()
    private var workJob: Job? = null // contrôle ou téléchargements en cours

    /**
     * Clic sur « Enregistrer ». Après validation, interroge chaque service ([NextService.optionalDownloads]) : s'il
     * revient des ressources à télécharger et/ou des erreurs, la pop-up [DownloadPrompt] s'ouvre et l'enregistrement
     * attend le choix de l'utilisateur ; sinon l'activity est enregistrée aussitôt.
     */
    fun save() {
        val current = _state.value
        if (current.checkingDownloads || current.downloadPrompt != null) return
        val draft = current.draft.let { it.copy(name = it.name.trim()) }
        val blocking = ActivityValidator.validate(draft, registry).filterNot { it.warning }
        if (blocking.isNotEmpty()) {
            _state.update { it.copy(showIssues = true) }
            return
        }
        _state.update { it.copy(checkingDownloads = true) }
        workJob = viewModelScope.launch { checkThenSaveOrPrompt(draft) }
    }

    /** « Télécharger » : télécharge, l'une après l'autre, les ressources pas encore installées. */
    fun startDownloads() {
        val prompt = _state.value.downloadPrompt ?: return
        if (prompt.running || prompt.checking) return
        workJob = viewModelScope.launch {
            updatePrompt { it.copy(running = true) }
            for (item in prompt.items) {
                if (item.status is DownloadStatus.Done || item.status is DownloadStatus.Scheduled) continue
                val resource = pendingResources[item.key] ?: continue
                setItemStatus(item.key, DownloadStatus.Downloading(percent = null))
                val status = try {
                    val outcome = resource.download { percent ->
                        setItemStatus(item.key, DownloadStatus.Downloading(percent.coerceIn(0, 100)))
                    }
                    when (outcome) {
                        DownloadOutcome.COMPLETED -> DownloadStatus.Done
                        DownloadOutcome.SCHEDULED -> DownloadStatus.Scheduled
                    }
                } catch (e: CancellationException) {
                    throw e // « Annuler » ou écran fermé : le téléchargement s'arrête, rien à afficher
                } catch (e: Exception) {
                    DownloadStatus.Failed(e.message ?: "Échec du téléchargement.")
                }
                setItemStatus(item.key, status)
            }
            updatePrompt { it.copy(running = false) }
            // Tout est installé et le contrôle n'a rien signalé : l'enregistrement demandé au départ va à son terme.
            // Sinon la pop-up reste ouverte (échec → « Réessayer », problème → « Corriger », planifié → « Enregistrer »).
            val finished = _state.value.downloadPrompt
            if (finished != null && finished.issues.isEmpty() && finished.items.all { it.status is DownloadStatus.Done }) {
                finishSave()
            }
        }
    }

    /**
     * « Réessayer » : relance les téléchargements en échec s'il y en a, sinon relance le **contrôle** (problème
     * transitoire, ex. service de reconnaissance qui n'a pas répondu). Si le nouveau contrôle ne trouve plus rien,
     * l'activity est enregistrée.
     */
    fun retry() {
        val prompt = _state.value.downloadPrompt ?: return
        if (prompt.running || prompt.checking) return
        if (prompt.items.any { it.status is DownloadStatus.Failed }) {
            startDownloads()
            return
        }
        val draft = pendingDraft ?: return
        updatePrompt { it.copy(checking = true) }
        workJob = viewModelScope.launch { checkThenSaveOrPrompt(draft) }
    }

    /** « Plus tard » / « Enregistrer quand même » / « Enregistrer » : enregistre sans (ou sans attendre de) télécharger. */
    fun saveAnyway() {
        workJob?.cancel()
        finishSave()
    }

    /** Fermeture de la pop-up (retour, clic à côté, « Annuler », « Corriger ») : interrompt tout, n'enregistre rien. */
    fun dismissDownloadPrompt() {
        workJob?.cancel()
        workJob = null
        pendingDraft = null
        pendingResources = emptyMap()
        _state.update { it.copy(downloadPrompt = null, checkingDownloads = false) }
    }

    /** Contrôle les ressources : tout va bien → enregistre ; sinon (ré)ouvre la pop-up avec le résultat. */
    private suspend fun checkThenSaveOrPrompt(draft: Activity) {
        val (resources, issues) = collectDownloadChecks(draft)
        if (resources.isEmpty() && issues.isEmpty()) {
            persist(draft)
            return
        }
        pendingDraft = draft
        pendingResources = resources.associateBy { it.key }
        val prompt = DownloadPrompt(
            items = resources.map { DownloadItem(it.key, it.title, it.description) },
            issues = issues,
        )
        _state.update { it.copy(checkingDownloads = false, downloadPrompt = prompt) }
    }

    /**
     * Résultat du contrôle de toutes les étapes (blocs imbriqués compris), sans doublon : mêmes ressources
     * ([DownloadableResource.key]) ou mêmes problèmes (même service, nature, code, paramètre et message) regroupés.
     * Une exception levée par un service devient une [DownloadCheckError] : elle n'est jamais avalée.
     */
    private suspend fun collectDownloadChecks(draft: Activity): Pair<List<DownloadableResource>, List<DownloadIssue>> {
        val globals = draft.variables.associate { it.name to it.value }
        val resources = LinkedHashMap<String, DownloadableResource>()
        val issues = LinkedHashMap<String, DownloadIssue>()
        for (step in StepTree.allSteps(draft.steps)) {
            val service = registry.find(step.serviceId) ?: continue
            val check = try {
                service.optionalDownloads(step, globals)
            } catch (e: CancellationException) {
                throw e
            } catch (e: Exception) {
                DownloadCheck.failed(DownloadCheckError.from(e))
            }
            check.resources.forEach { resources.putIfAbsent(it.key, it) }
            check.errors.forEach { error ->
                val key = listOf(service.id, error.kind, error.code, error.param, error.message).joinToString("|")
                issues.putIfAbsent(key, DownloadIssue(service.displayName, error))
            }
        }
        return resources.values.toList() to issues.values.toList()
    }

    private fun finishSave() {
        val draft = pendingDraft ?: return // déjà en cours : un second appel ne fait rien
        pendingDraft = null
        viewModelScope.launch { persist(draft) }
    }

    private suspend fun persist(draft: Activity) {
        repository.save(draft)
        pendingDraft = null
        pendingResources = emptyMap()
        _state.update { it.copy(saved = true, checkingDownloads = false, downloadPrompt = null) }
    }

    private fun updatePrompt(transform: (DownloadPrompt) -> DownloadPrompt) =
        _state.update { s -> s.copy(downloadPrompt = s.downloadPrompt?.let(transform)) }

    private fun setItemStatus(key: String, status: DownloadStatus) = updatePrompt { prompt ->
        prompt.copy(items = prompt.items.map { if (it.key == key) it.copy(status = status) else it })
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
