package com.next.app.core.model

import kotlinx.serialization.Serializable

/**
 * Un DashBoard paramétrable : quelle activity, quels filtres, quelles métriques afficher.
 * Persisté dans `dashboards.json` comme les activities.
 */
@Serializable
data class Dashboard(
    val id: String = newId(),
    val name: String,
    /** Activity ciblée (ses runs sont lus dans la base BI). */
    val activityId: String,
    val filters: DashboardFilters = DashboardFilters(),
    val widgets: List<Widget> = defaultWidgets(),
) {
    companion object {
        fun defaultWidgets(): List<Widget> = listOf(
            Widget(type = WidgetType.SUMMARY, title = "Vue d'ensemble"),
            Widget(type = WidgetType.INTERVALS, title = "Cadence des runs", chart = ChartKind.LINE),
        )
    }
}

/** Filtres de période (évalués au moment de l'affichage : « 7 derniers jours » reste glissant). */
@Serializable
data class DashboardFilters(
    /** Ne garder que les N runs les plus récents. */
    val lastRuns: Int? = null,
    /** Ne garder que les runs des N derniers jours. */
    val sinceDays: Int? = null,
)

enum class WidgetType {
    /** Nombre de runs, premier et dernier run. */
    SUMMARY,

    /** Écarts entre runs consécutifs. */
    INTERVALS,

    /** Delta `toVariable − fromVariable` pour chaque run (ex. temps de réaction T_DETECT − T0). */
    DELTA,

    /** Statistiques d'une variable enregistrée par BI. */
    VARIABLE,
}

enum class ChartKind { NONE, LINE, BARS }

@Serializable
data class Widget(
    val id: String = newId(),
    val type: WidgetType,
    val title: String = "",
    /** [WidgetType.DELTA] : variable de départ et d'arrivée (noms sans `$`). */
    val fromVariable: String? = null,
    val toVariable: String? = null,
    /** [WidgetType.VARIABLE] : variable analysée. */
    val variable: String? = null,
    val chart: ChartKind = ChartKind.NONE,
)
