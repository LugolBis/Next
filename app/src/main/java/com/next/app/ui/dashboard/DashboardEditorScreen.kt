package com.next.app.ui.dashboard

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
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material3.AssistChip
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.next.app.core.model.ChartKind
import com.next.app.core.model.Widget
import com.next.app.core.model.WidgetType
import com.next.app.ui.common.DropdownField

private val WIDGET_LABELS = mapOf(
    WidgetType.SUMMARY to "Vue d'ensemble (nb de runs, premier/dernier)",
    WidgetType.INTERVALS to "Écart entre runs consécutifs",
    WidgetType.DELTA to "Delta entre deux variables (ex. temps de réaction)",
    WidgetType.VARIABLE to "Statistiques d'une variable",
)
private val CHART_LABELS = mapOf(ChartKind.NONE to "Aucun graphique", ChartKind.LINE to "Courbe", ChartKind.BARS to "Barres")

/** CRUD d'un DashBoard : activity ciblée, filtres, liste de widgets (métriques) à afficher. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun DashboardEditorScreen(
    onClose: () -> Unit,
    viewModel: DashboardEditorViewModel = hiltViewModel(),
) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    LaunchedEffect(state.saved) { if (state.saved) onClose() }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(if (state.isNew) "Nouveau DashBoard" else "Modifier le DashBoard") },
                navigationIcon = { IconButton(onClick = onClose) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Retour") } },
                actions = { TextButton(onClick = viewModel::save) { Text("Enregistrer") } },
            )
        },
    ) { padding ->
        if (state.loading) {
            Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) { CircularProgressIndicator() }
            return@Scaffold
        }
        val draft = state.draft
        LazyColumn(
            modifier = Modifier.fillMaxSize().padding(padding),
            contentPadding = PaddingValues(16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                OutlinedTextField(
                    value = draft.name, onValueChange = viewModel::setName,
                    label = { Text("Nom du DashBoard") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
                )
            }
            item {
                DropdownField(
                    label = "Activity",
                    selectedId = draft.activityId,
                    options = state.activities.map { it.id to it.name },
                    onSelect = viewModel::setActivity,
                    placeholder = if (state.activities.isEmpty()) "Aucune activity : créez-en une d'abord" else "Choisir…",
                )
            }
            item { Text("Filtres (facultatifs)", style = MaterialTheme.typography.titleMedium) }
            item {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = draft.filters.lastRuns?.toString().orEmpty(),
                        onValueChange = viewModel::setLastRuns,
                        label = { Text("N derniers runs") }, singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = draft.filters.sinceDays?.toString().orEmpty(),
                        onValueChange = viewModel::setSinceDays,
                        label = { Text("Depuis N jours") }, singleLine = true,
                        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                        modifier = Modifier.weight(1f),
                    )
                }
            }

            item { Text("Métriques affichées", style = MaterialTheme.typography.titleMedium) }
            itemsIndexed(draft.widgets, key = { _, w -> w.id }) { index, widget ->
                WidgetEditor(
                    widget = widget,
                    suggestions = state.variableSuggestions,
                    onChange = { transform -> viewModel.updateWidget(index, transform) },
                    onRemove = { viewModel.removeWidget(index) },
                    modifier = Modifier.animateItem(),
                )
            }
            item { AddWidgetButton(onAdd = viewModel::addWidget) }

            if (state.showIssues && state.issues.isNotEmpty()) {
                item {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        state.issues.forEach { Text(it, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall) }
                    }
                }
            }
        }
    }
}

@Composable
private fun AddWidgetButton(onAdd: (WidgetType) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    Box {
        Button(onClick = { expanded = true }) {
            Icon(Icons.Default.Add, contentDescription = null)
            Spacer(Modifier.width(8.dp))
            Text("Ajouter une métrique")
        }
        DropdownMenu(expanded = expanded, onDismissRequest = { expanded = false }) {
            WidgetType.entries.forEach { type ->
                DropdownMenuItem(text = { Text(WIDGET_LABELS.getValue(type)) }, onClick = { expanded = false; onAdd(type) })
            }
        }
    }
}

@Composable
private fun WidgetEditor(
    widget: Widget,
    suggestions: List<String>,
    onChange: ((Widget) -> Widget) -> Unit,
    onRemove: () -> Unit,
    modifier: Modifier = Modifier,
) {
    ElevatedCard(modifier.fillMaxWidth()) {
        Column(Modifier.padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(WIDGET_LABELS.getValue(widget.type), style = MaterialTheme.typography.titleSmall, modifier = Modifier.weight(1f))
                IconButton(onClick = onRemove) { Icon(Icons.Default.Delete, "Supprimer la métrique") }
            }
            OutlinedTextField(
                value = widget.title, onValueChange = { v -> onChange { it.copy(title = v) } },
                label = { Text("Titre (facultatif)") }, singleLine = true, modifier = Modifier.fillMaxWidth(),
            )
            when (widget.type) {
                WidgetType.DELTA -> {
                    VariableField("Variable de départ (ex. T0)", widget.fromVariable.orEmpty(), suggestions) { v -> onChange { it.copy(fromVariable = v) } }
                    VariableField("Variable d'arrivée (ex. T_DETECT)", widget.toVariable.orEmpty(), suggestions) { v -> onChange { it.copy(toVariable = v) } }
                }
                WidgetType.VARIABLE ->
                    VariableField("Variable à analyser", widget.variable.orEmpty(), suggestions) { v -> onChange { it.copy(variable = v) } }
                else -> Unit
            }
            if (widget.type == WidgetType.DELTA || widget.type == WidgetType.INTERVALS || widget.type == WidgetType.VARIABLE) {
                DropdownField(
                    label = "Graphique",
                    selectedId = widget.chart.name,
                    options = ChartKind.entries.map { it.name to CHART_LABELS.getValue(it) },
                    onSelect = { name -> onChange { it.copy(chart = ChartKind.valueOf(name)) } },
                )
            }
        }
    }
}

/** Champ de nom de variable (sans `$`) avec des suggestions cliquables tirées de l'activity ciblée. */
@Composable
private fun VariableField(label: String, value: String, suggestions: List<String>, onValue: (String) -> Unit) {
    OutlinedTextField(
        value = value,
        onValueChange = { onValue(it.trim().removePrefix("$")) },
        label = { Text(label) },
        singleLine = true,
        modifier = Modifier.fillMaxWidth(),
    )
    if (suggestions.isNotEmpty()) {
        Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            suggestions.forEach { name -> AssistChip(onClick = { onValue(name) }, label = { Text(name) }) }
        }
    }
}
