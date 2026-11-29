package com.next.app.ui.navigation

import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.hilt.navigation.compose.hiltViewModel
import com.next.app.ui.backup.BackupViewModel
import java.time.LocalDate

/**
 * Cadre commun aux deux pages de premier niveau (activities / dashboards) : header Next/Previous,
 * menu de sauvegarde (export/import JSON) et zone de messages.
 */
@Composable
fun HomeScaffold(
    section: Section,
    onNavigate: (Section) -> Unit,
    floatingActionButton: @Composable () -> Unit = {},
    backup: BackupViewModel = hiltViewModel(),
    content: @Composable (PaddingValues) -> Unit,
) {
    val snackbar = remember { SnackbarHostState() }
    LaunchedEffect(backup) { backup.messages.collect { snackbar.showSnackbar(it) } }

    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/json")) { uri ->
        if (uri != null) backup.exportTo(uri)
    }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) backup.importFrom(uri)
    }

    Scaffold(
        topBar = {
            NextHeader(
                section = section,
                onNavigate = onNavigate,
                onExport = { exportLauncher.launch("next-backup-${LocalDate.now()}.json") },
                onImport = { importLauncher.launch(arrayOf("*/*")) },
            )
        },
        snackbarHost = { SnackbarHost(snackbar) },
        floatingActionButton = floatingActionButton,
        content = content,
    )
}
