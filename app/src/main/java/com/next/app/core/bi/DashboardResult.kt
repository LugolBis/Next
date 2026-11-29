package com.next.app.core.bi

/** Couple libellé/valeur déjà formaté (« Moyenne » / « 842 ms »). */
data class Metric(val label: String, val value: String)

data class ChartPoint(val label: String, val value: Double)

/** Données de tracé : bornes et libellés d'axe fournis par la BI, l'UI ne fait que dessiner. */
data class ChartData(
    val kind: com.next.app.core.model.ChartKind,
    val points: List<ChartPoint>,
    val min: Double,
    val max: Double,
    val minLabel: String,
    val maxLabel: String,
    val firstLabel: String,
    val lastLabel: String,
)

/** Résultat prêt à afficher d'un widget. */
data class WidgetResult(
    val widgetId: String,
    val title: String,
    val metrics: List<Metric>,
    val chart: ChartData? = null,
    val note: String? = null,
)

data class DashboardResult(
    val dashboardId: String,
    val title: String,
    val runCount: Int,
    val widgets: List<WidgetResult>,
) {
    /** Résumé textuel (sortie du service `DashBoard`). */
    val summaryText: String
        get() = widgets.filter { it.metrics.isNotEmpty() }.joinToString(" · ") { w ->
            "${w.title}: " + w.metrics.take(3).joinToString(", ") { "${it.label} ${it.value}" }
        }
}
