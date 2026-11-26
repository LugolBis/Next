package com.next.app.ui.navigation

import androidx.compose.runtime.Composable
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.next.app.ui.editor.ActivityEditorScreen
import com.next.app.ui.list.ActivityListScreen
import com.next.app.ui.run.RunScreen

/** Identifiant spécial pour la création : `edit/new`. */
const val NEW_ACTIVITY_ID = "new"

@Composable
fun NextNavHost() {
    val nav = rememberNavController()
    NavHost(navController = nav, startDestination = "list") {
        composable("list") {
            ActivityListScreen(
                onCreate = { nav.navigate("edit/$NEW_ACTIVITY_ID") },
                onEdit = { id -> nav.navigate("edit/$id") },
                onRun = { id -> nav.navigate("run/$id") },
            )
        }
        // L'argument « id » est lu par les ViewModels via SavedStateHandle.
        composable("edit/{id}") { ActivityEditorScreen(onClose = { nav.popBackStack() }) }
        composable("run/{id}") { RunScreen(onBack = { nav.popBackStack() }) }
    }
}
