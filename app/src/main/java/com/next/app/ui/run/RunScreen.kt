package com.next.app.ui.run

import android.content.Intent
import android.net.Uri
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.automirrored.filled.ArrowBack
import androidx.compose.material.icons.filled.Check
import androidx.compose.material.icons.filled.Close
import androidx.compose.material.icons.filled.PlayArrow
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedCard
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.FilledTonalButton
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
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.unit.dp
import androidx.hilt.navigation.compose.hiltViewModel
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.next.app.platform.BatteryOptimizations
import com.next.app.ui.common.BlockListHorizontalPadding
import com.next.app.ui.common.BlockRails
import com.next.app.ui.common.HorizontalBlockScroll
import com.next.app.run.RowKind
import com.next.app.run.StepState
import com.next.app.run.StepStatus

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RunScreen(onBack: () -> Unit, viewModel: RunViewModel = hiltViewModel()) {
    val state by viewModel.state.collectAsStateWithLifecycle()
    val context = LocalContext.current

    // Écran maintenu allumé pendant une exécution LIÉE À L'ÉCRAN. Pour une exécution en arrière-plan
    // (Foreground Service), on laisse volontairement l'écran se verrouiller : c'est tout l'intérêt.
    val view = LocalView.current
    val keepAwake = state.running && !state.usesForeground
    DisposableEffect(keepAwake) {
        view.keepScreenOn = keepAwake
        onDispose { view.keepScreenOn = false }
    }

    // Optimisation de batterie : relue à chaque retour au premier plan (l'utilisateur vient des Paramètres).
    val lifecycleOwner = LocalLifecycleOwner.current
    var batteryOptimized by remember { mutableStateOf(!BatteryOptimizations.isIgnoring(context)) }
    DisposableEffect(lifecycleOwner) {
        val observer = LifecycleEventObserver { _, event ->
            if (event == Lifecycle.Event.ON_RESUME) batteryOptimized = !BatteryOptimizations.isIgnoring(context)
        }
        lifecycleOwner.lifecycle.addObserver(observer)
        onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
    }

    // Permissions runtime : RECORD_AUDIO (bloquante) + POST_NOTIFICATIONS (Android 13+, non bloquante).
    val permissionLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        viewModel.onPermissionsResult()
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
            // Pas de limite d'imbrication : si les blocs sont trop profonds pour l'écran, la liste des étapes défile
            // horizontalement (barre en bas d'écran). L'en-tête (bouton, messages) reste en place.
            val maxDepth = remember(state.steps) { state.steps.maxOfOrNull { it.depth } ?: 0 }
            Column(Modifier.fillMaxSize().padding(padding)) {
                Column(
                    modifier = Modifier.padding(start = 16.dp, top = 16.dp, end = 16.dp, bottom = 12.dp),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Button(
                        enabled = state.steps.isNotEmpty() && !state.busyElsewhere,
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            when {
                                state.running -> viewModel.stop()
                                state.permissionsToRequest.isNotEmpty() -> permissionLauncher.launch(state.permissionsToRequest.toTypedArray())
                                else -> viewModel.start()
                            }
                        },
                    ) { Text(if (state.running) "Arrêter" else "Démarrer") }

                    if (state.busyElsewhere) Hint("Une autre activity est en cours d'exécution : arrêtez-la (notification ou écran de cette activity) avant de lancer celle-ci.")
                    state.message?.let { Text(it, style = MaterialTheme.typography.bodyMedium) }

                    if (state.awaitingResume) {
                        Text(
                            "L'activity est en pause sur une erreur. Corrigez la cause si besoin (micro, voix, connexion…), " +
                                "puis touchez « Reprendre ici » sur l'étape en échec — ou arrêtez l'activity.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.error,
                        )
                    }

                    if (state.permissionDenied) {
                        OutlinedButton(onClick = {
                            context.startActivity(
                                Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", context.packageName, null)),
                            )
                        }) { Text("Ouvrir les paramètres de l'application") }
                    } else if (state.missingPermissions.isNotEmpty() && !state.running) {
                        Hint("Cette activity a besoin d'accéder au micro. L'autorisation sera demandée au démarrage.")
                    }

                    if (state.usesForeground) {
                        Hint(
                            if (state.inBackground) "L'activity continue en arrière-plan, écran verrouillé compris. Arrêtez-la avec le bouton ci-dessus ou depuis la notification."
                            else "Cette activity écoute le micro en arrière-plan : une notification persistante s'affichera et l'écoute continuera écran éteint.",
                        )
                        if (batteryOptimized) {
                            OutlinedButton(onClick = { context.startActivity(BatteryOptimizations.settingsIntent()) }) {
                                Text("Désactiver l'optimisation de batterie")
                            }
                            Hint("Si votre téléphone suspend l'écoute écran éteint, excluez Next des optimisations de batterie (Doze).")
                        }
                    }
                }

                HorizontalBlockScroll(maxDepth = maxDepth, modifier = Modifier.weight(1f)) {
                    LazyColumn(
                        modifier = Modifier.fillMaxSize(),
                        contentPadding = PaddingValues(start = BlockListHorizontalPadding, end = BlockListHorizontalPadding, bottom = 16.dp),
                    ) {
                        items(state.steps, key = { it.id }) { row -> RunRow(row, onResume = viewModel::resume) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Hint(text: String) {
    Text(text, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

@Composable
private fun RunRow(row: StepState, onResume: () -> Unit) {
    BlockRails(row.depth) {
        if (row.kind == RowKind.SLOT) {
            Text(
                row.label.uppercase(),
                style = MaterialTheme.typography.labelLarge,
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(start = 4.dp),
            )
        } else {
            ElevatedCard(Modifier.fillMaxWidth()) {
                Row(Modifier.padding(12.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                    StatusIcon(row.status)
                    Column(Modifier.weight(1f)) {
                        Text(
                            "${row.number}. ${row.label}" + (row.iteration?.let { "  ·  itération $it" } ?: ""),
                            style = MaterialTheme.typography.titleSmall,
                        )
                        if (row.params.isNotBlank()) Text(row.params, style = MaterialTheme.typography.bodySmall)
                        row.detail?.let {
                            Text(
                                it,
                                style = MaterialTheme.typography.bodySmall,
                                color = if (row.status == StepStatus.FAILED) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.primary,
                            )
                        }
                        if (row.resumable) {
                            // Relance le service de cette étape puis poursuit l'activity là où elle s'est arrêtée.
                            FilledTonalButton(onClick = onResume, modifier = Modifier.padding(top = 8.dp)) {
                                Icon(Icons.Default.PlayArrow, contentDescription = null, modifier = Modifier.size(18.dp))
                                Spacer(Modifier.width(8.dp))
                                Text("Reprendre ici")
                            }
                        }
                    }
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
