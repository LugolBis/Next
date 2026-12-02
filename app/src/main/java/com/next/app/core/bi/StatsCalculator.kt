package com.next.app.core.bi

import com.next.app.core.time.Timestamps
import kotlin.math.sqrt

/** Calculs statistiques purs (sans Android ni base de données) : entièrement testables en JVM. */
object StatsCalculator {

    fun numericStats(values: List<Double>): NumericStats? {
        if (values.isEmpty()) return null
        val sorted = values.sorted()
        val avg = values.average()
        val median = if (sorted.size % 2 == 1) sorted[sorted.size / 2]
        else (sorted[sorted.size / 2 - 1] + sorted[sorted.size / 2]) / 2.0
        val variance = values.sumOf { (it - avg) * (it - avg) } / values.size // écart-type de population
        return NumericStats(values.size, sorted.first(), sorted.last(), avg, median, sqrt(variance))
    }

    fun compute(activityId: String, runs: List<Run>, deltas: List<DeltaSpec> = emptyList()): Stats {
        val sorted = runs.sortedBy { it.timestamp }

        val intervalPoints = sorted.zipWithNext { a, b ->
            SeriesPoint(runTimestamp = b.timestamp, value = (b.timestamp - a.timestamp).toDouble())
        }
        val intervals = SeriesStats(intervalPoints, numericStats(intervalPoints.map { it.value }))

        return Stats(
            activityId = activityId,
            runCount = sorted.size,
            firstRunAt = sorted.firstOrNull()?.timestamp,
            lastRunAt = sorted.lastOrNull()?.timestamp,
            intervals = intervals,
            deltas = deltas.map { delta(sorted, it) },
            variables = variableStats(sorted),
        )
    }

    private fun delta(runs: List<Run>, spec: DeltaSpec): DeltaStats {
        val points = mutableListOf<SeriesPoint>()
        var skipped = 0
        for (run in runs) {
            val from = run.variables[spec.fromVariable]?.let(Timestamps::parse)
            val to = run.variables[spec.toVariable]?.let(Timestamps::parse)
            if (from == null || to == null) skipped++
            else points += SeriesPoint(run.timestamp, (to.toEpochMilli() - from.toEpochMilli()).toDouble())
        }
        return DeltaStats(spec, SeriesStats(points, numericStats(points.map { it.value })), skipped)
    }

    private fun variableStats(runs: List<Run>): List<VariableStats> =
        runs.flatMap { it.variables.keys }.distinct().sorted().map { name ->
            val values = runs.mapNotNull { it.variables[name] }
            val instants = values.map { Timestamps.parse(it) }
            val numbers = values.map { it.trim().toDoubleOrNull() }
            when {
                instants.all { it != null } -> VariableStats(
                    name, values.size, VariableKind.TIMESTAMP, values.distinct().size,
                    earliest = instants.minOf { it!!.toEpochMilli() },
                    latest = instants.maxOf { it!!.toEpochMilli() },
                )
                numbers.all { it != null } -> {
                    val points = runs.mapNotNull { run ->
                        val raw = run.variables[name] ?: return@mapNotNull null
                        val value = raw.trim().toDoubleOrNull() ?: return@mapNotNull null
                        SeriesPoint(run.timestamp, value)
                    }
                    VariableStats(
                        name, values.size, VariableKind.NUMBER, values.distinct().size,
                        series = SeriesStats(points, numericStats(points.map { it.value })),
                    )
                }
                else -> VariableStats(name, values.size, VariableKind.TEXT, values.distinct().size)
            }
        }
}
