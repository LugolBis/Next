package com.next.app.core.bi

import com.next.app.core.model.Dashboard
import com.next.app.core.model.WidgetType

/** Validation statique d'un dashboard avant sauvegarde. */
object DashboardValidator {
    fun validate(dashboard: Dashboard, knownActivityIds: Set<String>): List<String> {
        val issues = mutableListOf<String>()
        if (dashboard.name.isBlank()) issues += "Le nom du dashboard est obligatoire."
        if (dashboard.activityId.isBlank()) issues += "Choisissez l'activity à analyser."
        else if (dashboard.activityId !in knownActivityIds) issues += "L'activity sélectionnée n'existe plus."
        dashboard.filters.lastRuns?.let { if (it <= 0) issues += "« N derniers runs » doit être positif." }
        dashboard.filters.sinceDays?.let { if (it <= 0) issues += "« Depuis N jours » doit être positif." }
        dashboard.widgets.forEachIndexed { i, w ->
            val n = i + 1
            when (w.type) {
                WidgetType.DELTA ->
                    if (w.fromVariable.isNullOrBlank() || w.toVariable.isNullOrBlank()) issues += "Widget $n : renseignez les variables de départ et d'arrivée."
                WidgetType.VARIABLE ->
                    if (w.variable.isNullOrBlank()) issues += "Widget $n : renseignez la variable à analyser."
                else -> Unit
            }
        }
        return issues
    }
}
