package com.next.app.ui.editor

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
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
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.ArrowDropDown
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.KeyboardArrowDown
import androidx.compose.material.icons.filled.KeyboardArrowUp
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.ui.platform.LocalContext
import androidx.compose.material.icons.filled.FileOpen
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.material.icons.automirrored.filled.KeyboardArrowRight
import androidx.compose.ui.draw.rotate
import androidx.compose.foundation.clickable
import com.next.app.core.engine.ValidationIssue
import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.service.NextService

/** Éditeur sous forme de formulaire : infos, variables globales, puis séquence d'étapes. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun ActivityEditorScreen(
    onClose: () -> Unit,
    viewModel: ActivityEditorViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()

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

    LaunchedEffect(state.saved) { if (state.saved) onClose() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(if (state.isNew) "Nouvelle activity" else "Modifier l'activity") },
                navigationIcon = {
                    IconButton(onClick = onClose) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Retour") }
                },
                actions = { TextButton(onClick = viewModel::save) { Text("Enregistrer") } },
            )
        },
    ) { padding ->
        if (state.loading) {
            Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) { CircularProgressIndicator() }
        } else {
            val draft = state.draft
            val globalIssues = state.issues.filter { it.stepIndex == null }
            LazyColumn(
                modifier = Modifier.fillMaxSize().padding(padding),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                item {
                    OutlinedTextField(
                        value = draft.name,
                        onValueChange = viewModel::setName,
                        label = { Text("Nom de l'activity") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                item {
                    OutlinedTextField(
                        value = draft.description,
                        onValueChange = viewModel::setDescription,
                        label = { Text("Description (facultative)") },
                        modifier = Modifier.fillMaxWidth(),
                    )
                }

                item {
                    OutlinedButton(
                        onClick = {
                            importLauncher.launch(
                                arrayOf("application/json", "text/plain", "application/octet-stream")
                            )
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Default.FileOpen, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Importer depuis un fichier JSON")
                    }
                }

                item { SectionTitle("Variables globales") }
                itemsIndexed(draft.variables) { index, variable ->
                    VariableRow(
                        variable = variable,
                        onChange = { name, value -> viewModel.updateVariable(index, name, value) },
                        onRemove = { viewModel.removeVariable(index) },
                    )
                }
                item {
                    OutlinedButton(onClick = viewModel::addVariable) {
                        Icon(Icons.Default.Add, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Ajouter une variable")
                    }
                }

                item { SectionTitle("Séquence de services") }
                itemsIndexed(draft.steps, key = { _, step -> step.id }) { index, step ->
                    StepCard(
                        modifier = Modifier.animateItem(), // glisse en douceur vers sa nouvelle position
                        highlighted = step.id == state.movedStepId,
                        collapsed = step.id in state.collapsedStepIds,
                        onToggleCollapse = { viewModel.toggleStepCollapsed(step.id) },
                        index = index,
                        count = draft.steps.size,
                        step = step,
                        services = viewModel.services,
                        variableNames = availableVariables(draft, index),
                        issues = state.issues.filter { it.stepIndex == index },
                        onChangeService = { viewModel.changeService(index, it) },
                        onParam = { name, value -> viewModel.setParam(index, name, value) },
                        onOutput = { viewModel.setOutputVariable(index, it) },
                        onMove = { delta -> viewModel.moveStep(index, delta) },
                        onRemove = { viewModel.removeStep(index) },
                    )
                }
                item {
                    Button(onClick = viewModel::addStep) {
                        Icon(Icons.Default.Add, contentDescription = null)
                        Spacer(Modifier.width(8.dp))
                        Text("Ajouter un service")
                    }
                }

                if (state.showIssues && globalIssues.isNotEmpty()) {
                    item {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            globalIssues.forEach { ErrorText(it.message) }
                        }
                    }
                }
            }
        }
    }
}

/** Variables utilisables à l'étape [stepIndex] : globales + sorties des étapes précédentes. */
private fun availableVariables(draft: Activity, stepIndex: Int): List<String> =
    (draft.variables.map { it.name } + draft.steps.take(stepIndex).mapNotNull { it.outputVariable })
        .filter { it.isNotBlank() }
        .distinct()

@Composable
private fun SectionTitle(text: String) {
    Text(text, style = MaterialTheme.typography.titleMedium, modifier = Modifier.padding(top = 8.dp))
}

@Composable
private fun ErrorText(text: String) {
    Text(text, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
}

@Composable
private fun VariableRow(variable: Variable, onChange: (String, String) -> Unit, onRemove: () -> Unit) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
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

@Composable
private fun StepCard(
    modifier: Modifier,
    highlighted: Boolean,
    collapsed: Boolean,
    onToggleCollapse: () -> Unit,
    index: Int,
    count: Int,
    step: ServiceCall,
    services: List<NextService>,
    variableNames: List<String>,
    issues: List<ValidationIssue>,
    onChangeService: (String) -> Unit,
    onParam: (String, String) -> Unit,
    onOutput: (String) -> Unit,
    onMove: (Int) -> Unit,
    onRemove: () -> Unit,
) {
    val service = services.firstOrNull { it.id == step.serviceId }
    
    // Fondu vers la couleur d'accent puis retour : signale clairement « cette étape vient de bouger ».
    val container by animateColorAsState(
        targetValue = if (highlighted) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerLow,
        animationSpec = tween(durationMillis = 500),
        label = "stepHighlight",
    )

    val chevronRotation by animateFloatAsState(
        targetValue = if (collapsed) 0f else 90f,
        label = "chevronRotation",
    )

    ElevatedCard(modifier.fillMaxWidth(), colors = CardDefaults.elevatedCardColors(containerColor = container)) {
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
                        .clickable(onClick = onToggleCollapse)   // cible de tap plus grande
                        .padding(vertical = 4.dp),
                ) {
                    Text("Étape ${index + 1}", style = MaterialTheme.typography.titleSmall)
                    if (collapsed) {
                        Text(
                            text = service?.displayName.orEmpty(),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                            maxLines = 1,
                        )
                    }
                }
                IconButton(onClick = { onMove(-1) }, enabled = index > 0) {
                    Icon(Icons.Default.KeyboardArrowUp, "Monter l'étape")
                }
                IconButton(onClick = { onMove(1) }, enabled = index < count - 1) {
                    Icon(Icons.Default.KeyboardArrowDown, "Descendre l'étape")
                }
                IconButton(onClick = onRemove) { Icon(Icons.Default.Delete, "Supprimer l'étape") }
            }

            // Erreurs toujours visibles, même replié
            if (collapsed) {
                issues.forEach { ErrorText(it.message) }
            }

            AnimatedVisibility(visible = !collapsed) {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    ServicePicker(selectedId = step.serviceId, services = services, onSelect = onChangeService)

                    service?.parameters?.forEach { spec ->
                        val value = step.params[spec.name].orEmpty()
                        OutlinedTextField(
                            value = value,
                            onValueChange = { onParam(spec.name, it) },
                            label = { Text(spec.name + (if (spec.required) " *" else "") + " (${spec.type.label})") },
                            placeholder = { spec.defaultValue?.let { Text(it) } },
                            supportingText = { if (spec.description.isNotBlank()) Text(spec.description) },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        if (variableNames.isNotEmpty()) {
                            Row(
                                Modifier.horizontalScroll(rememberScrollState()),
                                horizontalArrangement = Arrangement.spacedBy(8.dp),
                            ) {
                                variableNames.forEach { name ->
                                    AssistChip(
                                        onClick = {
                                            val separator = if (spec.variableList && value.isNotBlank()) ", " else ""
                                            onParam(spec.name, value + separator + "\$" + name)
                                        },
                                        label = { Text("\$$name") },
                                    )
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

                    issues.forEach { ErrorText(it.message) }
                }
            }
        }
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
