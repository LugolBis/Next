package com.next.app.ui.list

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Add
import androidx.compose.material.icons.filled.Delete
import androidx.compose.material.icons.filled.Edit
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.next.app.core.model.Activity
import com.next.app.core.model.StepTree
import com.next.app.ui.navigation.HomeScaffold
import com.next.app.ui.navigation.Section

@Composable
fun ActivityListScreen(
    onNavigate: (Section) -> Unit,
    onCreate: () -> Unit,
    onEdit: (String) -> Unit,
    onRun: (String) -> Unit,
    viewModel: ActivityListViewModel = hiltViewModel(),
) {
    val activities by viewModel.activities.collectAsStateWithLifecycle()
    var pendingDelete by remember { mutableStateOf<Activity?>(null) }

    HomeScaffold(
        section = Section.NEXT,
        onNavigate = onNavigate,
        floatingActionButton = {
            FloatingActionButton(onClick = onCreate) {
                Icon(Icons.Default.Add, contentDescription = "Créer une activity")
            }
        },
    ) { padding ->
        val list = activities
        when {
            list == null -> Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) {
                CircularProgressIndicator()
            }
            list.isEmpty() -> Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) {
                Text("Aucune activity. Appuyez sur + pour en créer une.", modifier = Modifier.padding(32.dp))
            }
            else -> LazyColumn(
                modifier = Modifier.fillMaxSize().padding(padding),
                contentPadding = PaddingValues(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(list, key = { it.id }) { activity ->
                    ActivityCard(
                        activity = activity,
                        onRun = { onRun(activity.id) },
                        onEdit = { onEdit(activity.id) },
                        onDelete = { pendingDelete = activity },
                    )
                }
            }
        }
    }

    pendingDelete?.let { activity ->
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("Supprimer « ${activity.name} » ?") },
            text = { Text("Cette action est définitive.") },
            confirmButton = {
                TextButton(onClick = { viewModel.delete(activity.id); pendingDelete = null }) { Text("Supprimer") }
            },
            dismissButton = { TextButton(onClick = { pendingDelete = null }) { Text("Annuler") } },
        )
    }
}

@Composable
private fun ActivityCard(activity: Activity, onRun: () -> Unit, onEdit: () -> Unit, onDelete: () -> Unit) {
    ElevatedCard(Modifier.fillMaxWidth()) {
        androidx.compose.foundation.layout.Column(Modifier.padding(start = 16.dp, top = 16.dp, end = 8.dp, bottom = 8.dp)) {
            Text(activity.name, style = MaterialTheme.typography.titleMedium)
            if (activity.description.isNotBlank()) {
                Text(activity.description, style = MaterialTheme.typography.bodyMedium)
            }
            Text(
                "${StepTree.count(activity.steps)} étape(s) · ${activity.variables.size} variable(s)",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                IconButton(onClick = onRun) { Icon(Icons.Default.PlayArrow, "Lancer l'activity") }
                IconButton(onClick = onEdit) { Icon(Icons.Default.Edit, "Modifier l'activity") }
                IconButton(onClick = onDelete) { Icon(Icons.Default.Delete, "Supprimer l'activity") }
            }
        }
    }
}
