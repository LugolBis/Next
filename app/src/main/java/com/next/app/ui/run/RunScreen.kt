package com.next.app.ui.run

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.compose.collectAsStateWithLifecycle

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RunScreen(onBack: () -> Unit, viewModel: RunViewModel = hiltViewModel()) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current

    // Garde l'écran allumé pendant l'exécution (le micro n'écoute qu'au premier plan).
    val view = LocalView.current
    DisposableEffect(state.running) {
        view.keepScreenOn = state.running
        onDispose { view.keepScreenOn = false }
    }

    // Demande des permissions runtime (RECORD_AUDIO…) ; démarre si tout est accordé.
    val permissionLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) { result ->
        viewModel.refreshPermissions()
        if (result.values.all { it }) viewModel.start() else viewModel.onPermissionDenied()
    }

    Scaffold(
        topBar = {
            TopAppBar(
                title = { Text(state.title.ifBlank { "Exécution" }) },
                navigationIcon = { IconButton(onClick = onBack) { Icon(Icons.AutoMirrored.Filled.ArrowBack, "Retour") } },
            )
        },
    ) { padding ->
        if (state.loading) {
            Box(Modifier.fillMaxSize().padding(padding), Alignment.Center) { CircularProgressIndicator() }
        } else {
            Column(
                modifier = Modifier.fillMaxSize().padding(padding).padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                Button(
                    enabled = state.steps.isNotEmpty(),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        when {
                            state.running -> viewModel.stop()
                            state.missingPermissions.isEmpty() -> viewModel.start()
                            else -> permissionLauncher.launch(state.missingPermissions.toTypedArray())
                        }
                    },
                ) { Text(if (state.running) "Arrêter" else "Démarrer") }

                state.message?.let { Text(it, style = MaterialTheme.typography.bodyMedium) }

                if (state.permissionDenied) {
                    OutlinedButton(onClick = {
                        context.startActivity(
                            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)),
                        )
                    }) { Text("Ouvrir les paramètres de l'application") }
                } else if (state.missingPermissions.isNotEmpty() && !state.running) {
                    Text(
                        "Cette activity a besoin d'accéder au micro. L'autorisation sera demandée au démarrage.",
                        style = MaterialTheme.typography.bodySmall,
                    )
                }

                LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    itemsIndexed(state.steps) { index, step -> StepRow(index, step) }
                }
            }
        }
    }
}

@Composable
private fun StepRow(index: Int, step: StepUi) {
    ElevatedCard(Modifier.fillMaxWidth()) {
        Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            StatusIcon(step.status)
            Column(Modifier.weight(1f)) {
                Text("${index + 1}. ${step.label}", style = MaterialTheme.typography.titleSmall)
                if (step.params.isNotBlank()) Text(step.params, style = MaterialTheme.typography.bodySmall)
                step.detail?.let {
                    Text(
                        it,
                        style = MaterialTheme.typography.bodySmall,
                        color = if (step.status == StepStatus.FAILED) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                    )
                }
            }
        }
    }
}

@Composable
private fun StatusIcon(status: StepStatus) {
    when (status) {
        StepStatus.PENDING -> Text("•")
        StepStatus.RUNNING -> CircularProgressIndicator(Modifier.size(20.dp), strokeWidth = 2.dp)
        StepStatus.DONE -> Icon(Icons.Default.Check, "Terminé", tint = MaterialTheme.colorScheme.primary)
        StepStatus.FAILED -> Icon(Icons.Default.Close, "Échec", tint = MaterialTheme.colorScheme.error)
    }
}
