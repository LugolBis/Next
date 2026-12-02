package com.next.app.core.bi

import com.next.app.core.model.ChartKind
import com.next.app.core.model.Dashboard
import com.next.app.core.model.Widget
import com.next.app.core.model.WidgetType
import java.time.Clock
import javax.inject.Inject

/**
 * Transforme la définition d'un [Dashboard] en [DashboardResult] prêt à afficher, en interrogeant
 * **uniquement** [BiRepository]. Toute la logique métier de calcul/mise en forme est ici (pas dans l'UI).
 */
class DashboardEvaluator @Inject constructor(
    private val bi: BiRepository,
    private val clock: Clock = Clock.systemUTC(),
) {
    suspend fun evaluate(dashboard: Dashboard): DashboardResult {
        val filters = RunFilters(
            fromMillis = dashboard.filters.sinceDays?.let { clock.millis() - it * DAY_MILLIS },
            lastN = dashboard.filters.lastRuns,
        )
        val deltaSpecs = dashboard.widgets
            .filter { it.type == WidgetType.DELTA }
            .mapNotNull { w -> if (w.fromVariable != null && w.toVariable != null) DeltaSpec(w.fromVariable, w.toVariable) else null }
            .distinct()

        val stats = bi.runStats(dashboard.activityId, filters, deltaSpecs)
        return DashboardResult(
            dashboardId = dashboard.id,
            title = dashboard.name,
            runCount = stats.runCount,
            widgets = dashboard.widgets.map { widgetResult(it, stats) },
        )
    }

    private fun widgetResult(widget: Widget, stats: Stats): WidgetResult = when (widget.type) {
        WidgetType.SUMMARY -> WidgetResult(
            widget.id, widget.title.ifBlank { "Vue d'ensemble" },
            listOf(
                Metric("Runs", stats.runCount.toString()),
                Metric("Premier run", StatsFormatter.instant(stats.firstRunAt)),
                Metric("Dernier run", StatsFormatter.instant(stats.lastRunAt)),
            ),
        )

        WidgetType.INTERVALS -> series(
            widget, widget.title.ifBlank { "Écart entre runs" }, stats.intervals,
            note = if (stats.runCount < 2) "Au moins 2 runs sont nécessaires." else null,
        )

        WidgetType.DELTA -> {
            val spec = if (widget.fromVariable != null && widget.toVariable != null) DeltaSpec(widget.fromVariable, widget.toVariable) else null
            val delta = stats.deltas.firstOrNull { it.spec == spec }
            if (spec == null || delta == null) {
                WidgetResult(widget.id, widget.title.ifBlank { "Delta" }, emptyList(), note = "Widget incomplet : choisissez les deux variables.")
            } else {
                series(
                    widget, widget.title.ifBlank { spec.label }, delta.series,
                    note = if (delta.skippedRuns > 0) "${delta.skippedRuns} run(s) ignoré(s) : variable absente ou non horodatée." else null,
                )
            }
        }

        WidgetType.VARIABLE -> {
            val v = stats.variables.firstOrNull { it.name == widget.variable }
            val title = widget.title.ifBlank { widget.variable ?: "Variable" }
            when {
                v == null -> WidgetResult(widget.id, title, emptyList(), note = "Aucune valeur enregistrée pour « ${widget.variable.orEmpty()} ».")
                v.kind == VariableKind.NUMBER && v.series != null -> series(
                    widget, title, v.series,
                    note = null,
                    fmt = StatsFormatter::number,
                    extraMetrics = listOf(Metric("Valeurs distinctes", v.distinctValues.toString())),
                )
                v.kind == VariableKind.TIMESTAMP -> WidgetResult(
                    widget.id, title,
                    listOf(
                        Metric("Occurrences", v.occurrences.toString()),
                        Metric("Plus ancienne", StatsFormatter.instant(v.earliest)),
                        Metric("Plus récente", StatsFormatter.instant(v.latest)),
                    ),
                )
                else -> WidgetResult(
                    widget.id, title,
                    listOf(Metric("Occurrences", v.occurrences.toString()), Metric("Valeurs distinctes", v.distinctValues.toString())),
                )
            }
        }
    }

    private fun series(
        widget: Widget,
        title: String,
        series: SeriesStats,
        note: String?,
        fmt: (Double) -> String = StatsFormatter::duration,
        extraMetrics: List<Metric> = emptyList(),
    ): WidgetResult {
        val summary = series.summary
            ?: return WidgetResult(widget.id, title, listOf(Metric("Mesures", "0")) + extraMetrics, note = note ?: "Aucune donnée.")
        val chart = if (widget.chart == ChartKind.NONE || series.points.size < 2 && widget.chart == ChartKind.LINE) null
        else ChartData(
            kind = widget.chart,
            points = series.points.map { ChartPoint(StatsFormatter.instant(it.runTimestamp), it.value) },
            min = summary.min,
            max = summary.max,
            minLabel = fmt(summary.min),
            maxLabel = fmt(summary.max),
            firstLabel = StatsFormatter.instant(series.points.first().runTimestamp),
            lastLabel = StatsFormatter.instant(series.points.last().runTimestamp),
        )
        return WidgetResult(widget.id, title, numericMetrics(summary, fmt) + extraMetrics, chart, note)
    }

    private fun numericMetrics(s: NumericStats, fmt: (Double) -> String) = listOf(
        Metric("Mesures", s.count.toString()),
        Metric("Moyenne", fmt(s.avg)),
        Metric("Médiane", fmt(s.median)),
        Metric("Min", fmt(s.min)),
        Metric("Max", fmt(s.max)),
        Metric("Écart-type", fmt(s.stdDev)),
    )

    private companion object {
        const val DAY_MILLIS = 86_400_000L
    }
}
