package com.next.app.ui.navigation

import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.navigation.compose.NavHost
import androidx.navigation.compose.composable
import androidx.navigation.compose.rememberNavController
import com.next.app.ui.dashboard.DashboardEditorScreen
import com.next.app.ui.dashboard.DashboardListScreen
import com.next.app.ui.dashboard.DashboardScreen
import com.next.app.ui.editor.ActivityEditorScreen
import com.next.app.ui.list.ActivityListScreen
import com.next.app.ui.run.RunScreen

/** Identifiant spécial pour la création : `edit/new`, `dashboard-edit/new`. */
const val NEW_ACTIVITY_ID = "new"

/**
 * Graphe de navigation.
 *  - « Next »     → `list` (activities)        - « Previous » → `dashboards`
 *  - `edit/{id}` éditeur d'activity            - `run/{id}` exécution
 *  - `dashboard/{id}` affichage                - `dashboard-edit/{id}` éditeur de dashboard
 *
 * @param openRunId activity à ouvrir (clic sur la notification du Foreground Service).
 */
@Composable
fun NextNavHost(openRunId: String? = null, onRunOpened: () -> Unit = {}) {
    val nav = rememberNavController()

    // Bascule entre les deux pages de premier niveau, sans empiler de doublons.
    val switchSection: (Section) -> Unit = { section ->
        nav.navigate(if (section == Section.NEXT) "list" else "dashboards") {
            popUpTo("list")
            launchSingleTop = true
        }
    }

    LaunchedEffect(openRunId) {
        if (openRunId != null) {
            nav.navigate("run/$openRunId") { launchSingleTop = true }
            onRunOpened()
        }
    }

    NavHost(navController = nav, startDestination = "list") {
        composable("list") {
            ActivityListScreen(
                onNavigate = switchSection,
                onCreate = { nav.navigate("edit/$NEW_ACTIVITY_ID") },
                onEdit = { id -> nav.navigate("edit/$id") },
                onRun = { id -> nav.navigate("run/$id") },
            )
        }
        // L'argument « id » est lu par les ViewModels via SavedStateHandle.
        composable("edit/{id}") { ActivityEditorScreen(onClose = { nav.popBackStack() }) }
        composable("run/{id}") { RunScreen(onBack = { nav.popBackStack() }) }

        composable("dashboards") {
            DashboardListScreen(
                onNavigate = switchSection,
                onCreate = { nav.navigate("dashboard-edit/$NEW_ACTIVITY_ID") },
                onOpen = { id -> nav.navigate("dashboard/$id") },
                onEdit = { id -> nav.navigate("dashboard-edit/$id") },
            )
        }
        composable("dashboard/{id}") {
            DashboardScreen(
                onBack = { nav.popBackStack() },
                onEdit = { id -> nav.navigate("dashboard-edit/$id") },
            )
        }
        composable("dashboard-edit/{id}") { DashboardEditorScreen(onClose = { nav.popBackStack() }) }
    }
}
