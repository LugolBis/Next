package com.next.app.ui.editor

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.FileOpen
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material.icons.filled.MoreVert
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.AssistChip
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.next.app.core.engine.ValidationIssue
import com.next.app.core.expr.ExpressionHelp
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.model.AddRow
import com.next.app.core.model.MoveTarget
import com.next.app.core.model.SlotRow
import com.next.app.core.model.StepRow
import com.next.app.core.model.StepTree
import com.next.app.core.model.Variable
import com.next.app.core.service.NextService
import com.next.app.core.service.SlotSpec
import com.next.app.ui.common.BlockListHorizontalPadding
import com.next.app.ui.common.BlockRails
import com.next.app.ui.common.DropdownField
import com.next.app.ui.common.HorizontalBlockScroll
import com.next.app.ui.common.HorizontallyPinned
import com.next.app.ui.common.pinnedItem

/**
 * Éditeur d'activity : infos, import JSON, variables globales, puis la séquence d'étapes présentée **en blocs**.
 * Un service « bloc » (ex. Loop) affiche ses emplacements (« Répéter », « Arrêter quand ») avec leurs propres étapes,
 * indentées et reliées par un rail vertical coloré ; chaque emplacement a son bouton « Ajouter une étape ».
 *
 * Chaque étape peut être repliée indépendamment (chevron), et un fichier JSON peut être importé depuis le stockage.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActivityEditorScreen(
    onClose: () -> Unit,
    viewModel: ActivityEditorViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.saved) { if (state.saved) onClose() }

    val context = LocalContext.current
    val snackbarHostState = remember { SnackbarHostState() }

    LaunchedEffect(state.importError) {
        state.importError?.let { message ->
            snackbarHostState.showSnackbar(message)
            viewModel.clearImportError()
        }
    }

    val importLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult
        val text = runCatching {
            context.contentResolver.openInputStream(uri)
                ?.bufferedReader(Charsets.UTF_8)
                ?.use { it.readText() }
        }.getOrNull()
        if (text == null) {
            viewModel.reportImportError("Impossible de lire le fichier sélectionné.")
        } else {
            viewModel.importActivity(text)
        }
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(if (state.isNew) "Nouvelle activity" else "Modifier l'activity") },
                navigationIcon = {
                    IconButton(onClick = onClose) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Retour") }
                },
                actions = {
                    TextButton(
                        onClick = viewModel::save,
                        enabled = !state.checkingDownloads && state.downloadPrompt == null,
                    ) { Text("Enregistrer") }
                },
            )
        },
        snackbarHost = { SnackbarHost(snackbarHostState) },
    ) { padding ->
        if (state.loading) {
            Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) { CircularProgressIndicator() }
        } else {
            val draft = state.draft
            // L'arbre d'étapes est aplati en lignes (étape / en-tête d'emplacement / bouton d'ajout) : une seule liste
            // paresseuse, des clés stables → `animateItem` anime les déplacements, y compris entre blocs.
            val rows = remember(draft.steps) { StepTree.flatten(draft.steps, viewModel::slotsOf, withAddRows = true) }
            val maxDepth = remember(rows) { rows.maxOfOrNull { it.depth } ?: 0 }
            val visibleIssues = state.issues.filter { state.showIssues || it.warning }

            // Pas de limite d'imbrication : quand les blocs sont trop profonds pour l'écran, la zone défile
            // horizontalement (barre en bas d'écran) et les cartes gardent une largeur lisible.
            HorizontalBlockScroll(maxDepth = maxDepth, modifier = Modifier.fillMaxSize().padding(padding)) {
                LazyColumn(
                    modifier = Modifier.fillMaxSize(),
                    contentPadding = PaddingValues(horizontal = BlockListHorizontalPadding, vertical = 16.dp),
                ) {
                    // Tout ce qui n'est pas un bloc reste à sa place pendant le défilement horizontal.
                    pinnedItem {
                        OutlinedTextField(
                            value = draft.name,
                            onValueChange = viewModel::setName,
                            label = { Text("Nom de l'activity") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                        )
                    }
                    pinnedItem {
                        OutlinedTextField(
                            value = draft.description,
                            onValueChange = viewModel::setDescription,
                            label = { Text("Description (facultative)") },
                            modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                        )
                    }
                    pinnedItem {
                        OutlinedButton(
                            onClick = {
                                importLauncher.launch(
                                    arrayOf("application/json", "text/plain", "application/octet-stream")
                                )
                            },
                            modifier = Modifier.fillMaxWidth().padding(bottom = 12.dp),
                        ) {
                            Icon(Icons.Default.FileOpen, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text("Importer depuis un fichier JSON")
                        }
                    }

                    pinnedItem { SectionTitle("Variables globales") }
                    itemsIndexed(draft.variables) { index, variable ->
                        HorizontallyPinned {
                            VariableRow(
                                variable = variable,
                                onChange = { name, value -> viewModel.updateVariable(index, name, value) },
                                onRemove = { viewModel.removeVariable(index) },
                            )
                        }
                    }
                    pinnedItem {
                        OutlinedButton(onClick = viewModel::addVariable, modifier = Modifier.padding(top = 4.dp)) {
                            Icon(Icons.Default.Add, contentDescription = null)
                            Spacer(Modifier.width(8.dp))
                            Text("Ajouter une variable")
                        }
                    }

                    pinnedItem { SectionTitle("Séquence de services") }
                    items(rows, key = { it.key }) { row ->
                        when (row) {
                            is StepRow -> BlockRails(row.depth, Modifier.animateItem()) {
                                StepCard(
                                    row = row,
                                    services = viewModel.services,
                                    variableNames = state.visibleVariables[row.step.id].orEmpty(),
                                    issues = visibleIssues.filter { it.stepId == row.step.id },
                                    highlighted = row.step.id == state.movedStepId,
                                    collapsed = row.step.id in state.collapsedStepIds,
                                    onToggleCollapse = { viewModel.toggleStepCollapsed(row.step.id) },
                                    moveTargets = { viewModel.moveTargets(row.step.id) },
                                    onChangeService = { viewModel.changeService(row.step.id, it) },
                                    onParam = { name, value -> viewModel.setParam(row.step.id, name, value) },
                                    onOutput = { viewModel.setOutputVariable(row.step.id, it) },
                                    onMove = { delta -> viewModel.moveStep(row.step.id, delta) },
                                    onMoveTo = { viewModel.moveStepTo(row.step.id, it) },
                                    onRemove = { viewModel.removeStep(row.step.id) },
                                )
                            }
                            is SlotRow -> BlockRails(row.depth, Modifier.animateItem()) { SlotHeader(row.spec) }
                            is AddRow -> BlockRails(row.depth, Modifier.animateItem()) {
                                val choices = viewModel.servicesFor(row.parentId, row.slot)
                                AddStepButton(
                                    services = choices,
                                    label = when {
                                        row.parentId == null -> "Ajouter un service"
                                        choices.size == 1 -> "Ajouter : ${choices.single().displayName}"
                                        else -> "Ajouter une étape ici"
                                    },
                                    onAdd = { serviceId -> viewModel.addStep(row.parentId, row.slot, serviceId) },
                                )
                            }
                        }
                    }

                    val globalIssues = visibleIssues.filter { it.stepId == null }
                    if (globalIssues.isNotEmpty()) {
                        pinnedItem {
                            Column(Modifier.padding(top = 12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                                globalIssues.forEach { IssueText(it) }
                            }
                        }
                    }
                }
            }
        }
    }

    // Ouverte par « Enregistrer » quand un service de l'activity réclame une ressource absente de l'appareil.
    state.downloadPrompt?.let { prompt ->
        DownloadPromptDialog(
            prompt = prompt,
            onDownload = viewModel::startDownloads,
            onRetry = viewModel::retry,
            onSaveAnyway = viewModel::saveAnyway,
            onCancel = viewModel::dismissDownloadPrompt,
        )
    }
}

/**
 * Pop-up ouverte par « Enregistrer » quand le contrôle des services trouve des ressources à télécharger et/ou des
 * problèmes (affichés **en rouge**, sous les ressources). Boutons selon la situation :
 *  - **proposition** (ressources pas encore demandées) : « Télécharger » / « Plus tard » (enregistre sans) ;
 *  - **en cours** (téléchargement ou nouveau contrôle) : « Annuler » interrompt et revient à l'éditeur ;
 *  - **échec de téléchargement ou problème passager** : « Réessayer » / « Enregistrer quand même » ;
 *  - **problème que seul l'utilisateur peut corriger** (paramètre invalide, service absent) : « Corriger » revient
 *    à l'éditeur, « Enregistrer quand même » passe outre ;
 *  - **téléchargement planifié par le système** : « Enregistrer ».
 * Quand tout est installé et que rien n'est signalé, l'enregistrement se termine tout seul. Fermer la pop-up
 * (retour, clic à côté) annule l'enregistrement, sauf pendant une opération en cours.
 */
@Composable
private fun DownloadPromptDialog(
    prompt: DownloadPrompt,
    onDownload: () -> Unit,
    onRetry: () -> Unit,
    onSaveAnyway: () -> Unit,
    onCancel: () -> Unit,
) {
    val busy = prompt.running || prompt.checking
    val untouched = prompt.items.isNotEmpty() && prompt.items.all { it.status is DownloadStatus.Pending }
    val failedDownload = prompt.items.any { it.status is DownloadStatus.Failed }
    val retryable = failedDownload || prompt.issues.any { it.error.retryable }

    AlertDialog(
        onDismissRequest = { if (!busy) onCancel() },
        title = { Text(if (prompt.items.isEmpty()) "Problème détecté" else "Ressources à télécharger") },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                when {
                    untouched ->
                        Text("Cette activity utilise des ressources qui ne sont pas encore installées sur cet appareil. Les télécharger maintenant ?")
                    prompt.items.isEmpty() ->
                        Text("Le contrôle des ressources de cette activity a rencontré un problème. Vous pouvez quand même l'enregistrer.")
                }
                prompt.items.forEach { DownloadItemRow(it) }
                if (prompt.checking) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                    Text("Nouvelle vérification…", style = MaterialTheme.typography.bodySmall)
                } else {
                    prompt.issues.forEach { DownloadIssueRow(it) }
                }
            }
        },
        confirmButton = {
            when {
                busy -> Unit
                untouched -> TextButton(onClick = onDownload) { Text("Télécharger") }
                retryable -> TextButton(onClick = onRetry) { Text("Réessayer") }
                prompt.issues.isNotEmpty() -> TextButton(onClick = onSaveAnyway) { Text("Enregistrer quand même") }
                else -> TextButton(onClick = onSaveAnyway) { Text("Enregistrer") }
            }
        },
        dismissButton = {
            when {
                busy -> TextButton(onClick = onCancel) { Text("Annuler") }
                untouched -> TextButton(onClick = onSaveAnyway) { Text("Plus tard") }
                retryable -> TextButton(onClick = onSaveAnyway) { Text("Enregistrer quand même") }
                prompt.issues.isNotEmpty() -> TextButton(onClick = onCancel) { Text("Corriger") }
                else -> Unit
            }
        },
    )
}

/** Un problème du contrôle, en rouge : service (et paramètre à corriger), message, puis code technique stable. */
@Composable
private fun DownloadIssueRow(issue: DownloadIssue) {
    val error = issue.error
    val colors = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(
            buildString {
                append(issue.source)
                error.param?.let { append(" · paramètre « ").append(it).append(" »") }
            },
            style = MaterialTheme.typography.titleSmall,
            color = colors.error,
        )
        Text(error.message, style = MaterialTheme.typography.bodySmall, color = colors.error)
        error.code?.let { Text(it, style = MaterialTheme.typography.labelSmall, color = colors.error) }
    }
}

@Composable
private fun DownloadItemRow(item: DownloadItem) {
    val colors = MaterialTheme.colorScheme
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        Text(item.title, style = MaterialTheme.typography.titleSmall)
        if (item.description.isNotBlank()) {
            Text(item.description, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
        }
        when (val status = item.status) {
            is DownloadStatus.Pending -> Unit
            is DownloadStatus.Downloading -> {
                val percent = status.percent
                if (percent == null) {
                    LinearProgressIndicator(Modifier.fillMaxWidth())
                } else {
                    LinearProgressIndicator(progress = { percent / 100f }, modifier = Modifier.fillMaxWidth())
                }
                Text(
                    if (percent == null) "Téléchargement…" else "Téléchargement… $percent %",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            is DownloadStatus.Done ->
                Text("✓ Installé", style = MaterialTheme.typography.bodySmall, color = colors.primary)
            is DownloadStatus.Scheduled ->
                Text(
                    "Téléchargement planifié : il démarrera dès que les conditions le permettent (ex. connexion Wi-Fi).",
                    style = MaterialTheme.typography.bodySmall,
                )
            is DownloadStatus.Failed ->
                Text(status.message, style = MaterialTheme.typography.bodySmall, color = colors.error)
        }
    }
}

@Composable
private fun SectionTitle(text: String) {
    Text(text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 8.dp, bottom = 4.dp))
}

@Composable
private fun IssueText(issue: ValidationIssue) {
    Text(
        (if (issue.warning) "⚠ " else "") + issue.message,
        color = if (issue.warning) MaterialTheme.colorScheme.tertiary else MaterialTheme.colorScheme.error,
        style = MaterialTheme.typography.bodySmall,
    )
}

@Composable
private fun VariableRow(variable: Variable, onChange: (String, String) -> Unit, onRemove: () -> Unit) {
    Row(
        modifier = Modifier.padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OutlinedTextField(
            value = variable.name,
            onValueChange = { onChange(it, variable.value) },
            label = { Text("Nom") },
            singleLine = true,
            modifier = Modifier.weight(1f),
        )
        OutlinedTextField(
            value = variable.value,
            onValueChange = { onChange(variable.name, it) },
            label = { Text("Valeur") },
            singleLine = true,
            modifier = Modifier.weight(1.4f),
        )
        IconButton(onClick = onRemove) { Icon(Icons.Default.Delete, "Supprimer la variable") }
    }
}

/** En-tête d'un emplacement de bloc : « RÉPÉTER », « ARRÊTER QUAND »… */
@Composable
private fun SlotHeader(spec: SlotSpec) {
    Column(Modifier.padding(start = 4.dp)) {
        Text(
            spec.label.uppercase(),
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.Bold,
            color = MaterialTheme.colorScheme.primary,
        )
        if (spec.description.isNotBlank()) {
            Text(spec.description, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
    }
}

/** Bouton qui ouvre directement la liste des services : on choisit puis l'étape est créée (pas de service « par défaut »). */
@Composable
private fun AddStepButton(services: List<NextService>, label: String, onAdd: (String) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    Box {
        OutlinedButton(onClick = { if (services.size == 1) onAdd(services.single().id) else expanded = true }) {
            Icon(Icons.Default.Add, contentDescription = null)
            Spacer(Modifier.width(8.dp))
            Text(label)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            services.forEach { service ->
                DropdownMenuItem(
                    text = {
                        Column {
                            Text(service.displayName)
                            Text(service.description, style = MaterialTheme.typography.bodySmall)
                        }
                    },
                    onClick = {
                        expanded = false
                        onAdd(service.id)
                    },
                )
            }
        }
    }
}

@Composable
private fun StepCard(
    row: StepRow,
    services: List<NextService>,
    variableNames: List<String>,
    issues: List<ValidationIssue>,
    highlighted: Boolean,
    collapsed: Boolean,
    onToggleCollapse: () -> Unit,
    moveTargets: () -> List<MoveTarget>,
    onChangeService: (String) -> Unit,
    onParam: (String, String) -> Unit,
    onOutput: (String) -> Unit,
    onMove: (Int) -> Unit,
    onMoveTo: (MoveTarget) -> Unit,
    onRemove: () -> Unit,
) {
    val step = row.step
    val service = services.firstOrNull { it.id == step.serviceId }
    val colors = MaterialTheme.colorScheme
    // Fondu vers la couleur d'accent puis retour : signale clairement « cette étape vient de bouger ».
    val container by animateColorAsState(
        targetValue = when {
            highlighted -> colors.primaryContainer
            row.isBlock -> colors.surfaceContainerHigh // un bloc se distingue d'une étape simple
            else -> colors.surfaceContainerLow
        },
        animationSpec = tween(durationMillis = 500),
        label = "stepContainer",
    )
    var menuOpen by remember { mutableStateOf(false) }
    var helpOpen by remember { mutableStateOf(false) }

    // Chevron animé : 0° = replié (pointe à droite), 90° = déplié (pointe en bas).
    val chevronRotation by animateFloatAsState(
        targetValue = if (collapsed) 0f else 90f,
        label = "chevronRotation",
    )

    ElevatedCard(Modifier.fillMaxWidth(), colors = CardDefaults.elevatedCardColors(containerColor = container)) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = onToggleCollapse) {
                    Icon(
                        Icons.AutoMirrored.Filled.KeyboardArrowRight,
                        contentDescription = if (collapsed) "Développer l'étape" else "Réduire l'étape",
                        modifier = Modifier.rotate(chevronRotation),
                    )
                }
                Column(
                    modifier = Modifier
                        .weight(1f)
                        .clickable(onClick = onToggleCollapse) // cible de tap plus grande
                        .padding(vertical = 4.dp),
                ) {
                    Text(
                        (if (row.isBlock) "Bloc " else "Étape ") + row.number,
                        style = MaterialTheme.typography.titleSmall,
                    )
                    if (collapsed) {
                        Text(
                            text = service?.displayName.orEmpty(),
                            style = MaterialTheme.typography.bodySmall,
                            color = colors.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
                IconButton(onClick = { onMove(-1) }, enabled = row.indexInSlot > 0) {
                    Icon(Icons.Default.KeyboardArrowUp, "Monter")
                }
                IconButton(onClick = { onMove(1) }, enabled = row.indexInSlot < row.siblingCount - 1) {
                    Icon(Icons.Default.KeyboardArrowDown, "Descendre")
                }
                Box {
                    IconButton(onClick = { menuOpen = true }) { Icon(Icons.Default.MoreVert, "Plus d'actions") }
                    DropdownMenu(expanded = menuOpen, onDismissRequest = { menuOpen = false }) {
                        val targets = if (menuOpen) moveTargets() else emptyList()
                        if (targets.isEmpty()) {
                            DropdownMenuItem(
                                text = { Text("Aucun autre emplacement") },
                                onClick = { menuOpen = false },
                                enabled = false,
                            )
                        }
                        targets.forEach { target ->
                            DropdownMenuItem(
                                text = { Text("Déplacer vers : ${target.label}") },
                                onClick = { menuOpen = false; onMoveTo(target) },
                            )
                        }
                    }
                }
                IconButton(onClick = onRemove) { Icon(Icons.Default.Delete, "Supprimer") }
            }

            // Erreurs toujours visibles, même replié.
            if (collapsed) {
                issues.forEach { IssueText(it) }
            }

            AnimatedVisibility(visible = !collapsed) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ServicePicker(
                        selectedId = step.serviceId,
                        services = services.filter { it.standalone || it.id == step.serviceId },
                        onSelect = onChangeService,
                    )

                    service?.parameters?.forEach { spec ->
                        val value = step.params[spec.name].orEmpty()
                        // Valeurs prédéfinies (ex. opérateur d'un Case) : liste déroulante plutôt que saisie libre.
                        if (spec.choices.isNotEmpty()) {
                            DropdownField(
                                label = spec.name + (if (spec.required) " *" else ""),
                                selectedId = value.ifBlank { spec.defaultValue },
                                options = spec.choices.map { it to it },
                                onSelect = { onParam(spec.name, it) },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            if (spec.description.isNotBlank()) {
                                Text(spec.description, style = MaterialTheme.typography.bodySmall, color = colors.onSurfaceVariant)
                            }
                        } else {
                            // Erreur de syntaxe d'une expression (ou d'une liste d'expressions) : signalée en direct, pendant la saisie.
                            val syntaxError = when {
                                value.isBlank() -> null
                                spec.expression -> ExpressionParser.check(value)
                                spec.expressionList -> ExpressionParser.checkList(value)
                                else -> null
                            }
                            OutlinedTextField(
                                value = value,
                                onValueChange = { onParam(spec.name, it) },
                                label = { Text(spec.name + (if (spec.required) " *" else "") + " (${spec.type.label})") },
                                placeholder = { spec.defaultValue?.let { Text(it) } },
                                isError = syntaxError != null,
                                supportingText = {
                                    if (syntaxError != null) Text(syntaxError, color = colors.error)
                                    else if (spec.description.isNotBlank()) Text(spec.description)
                                },
                                modifier = Modifier.fillMaxWidth(),
                            )
                            if (spec.expression || spec.expressionList) {
                                TextButton(onClick = { helpOpen = true }) { Text("Aide : syntaxe des expressions") }
                            }
                            if (variableNames.isNotEmpty()) {
                                // Raccourcis : touche une variable pour l'insérer à la fin du champ.
                                Row(
                                    Modifier.horizontalScroll(rememberScrollState()),
                                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                                ) {
                                    variableNames.forEach { name ->
                                        AssistChip(
                                            onClick = {
                                                val separator = when {
                                                    spec.variableList && value.isNotBlank() -> ", "
                                                    (spec.expression || spec.expressionList) && value.isNotBlank() && !value.endsWith(" ") -> " "
                                                    else -> ""
                                                }
                                                onParam(spec.name, value + separator + "\$" + name)
                                            },
                                            label = { Text("\$$name") },
                                        )
                                    }
                                }
                            }
                        }
                    }

                    OutlinedTextField(
                        value = step.outputVariable.orEmpty(),
                        onValueChange = onOutput,
                        label = { Text("Stocker la sortie dans la variable (facultatif)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    issues.forEach { IssueText(it) }
                }
            }
        }
    }

    if (helpOpen) {
        AlertDialog(
            onDismissRequest = { helpOpen = false },
            title = { Text("Expressions") },
            text = { Text(ExpressionHelp.TEXT, modifier = Modifier.verticalScroll(rememberScrollState()), style = MaterialTheme.typography.bodySmall) },
            confirmButton = { TextButton(onClick = { helpOpen = false }) { Text("Fermer") } },
        )
    }
}

/** Liste déroulante des services enregistrés (alimentée par le ServiceRegistry). */
@Composable
private fun ServicePicker(selectedId: String, services: List<NextService>, onSelect: (String) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    val selected = services.firstOrNull { it.id == selectedId }
    Box {
        OutlinedButton(onClick = { expanded = true }, modifier = Modifier.fillMaxWidth()) {
            Text(selected?.displayName ?: "$selectedId (introuvable)")
            Spacer(Modifier.weight(1f))
            Icon(Icons.Default.ArrowDropDown, contentDescription = null)
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            services.forEach { service ->
                DropdownMenuItem(
                    text = {
                        Column {
                            Text(service.displayName)
                            Text(service.description, style = MaterialTheme.typography.bodySmall)
                        }
                    },
                    onClick = {
                        expanded = false
                        onSelect(service.id)
                    },
                )
            }
        }
    }
}
