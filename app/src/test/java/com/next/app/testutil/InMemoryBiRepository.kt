package com.next.app.testutil

import com.next.app.core.bi.BiRepository
import com.next.app.core.bi.DeltaSpec
import com.next.app.core.bi.Run
import com.next.app.core.bi.RunFilters
import com.next.app.core.bi.RunSummary
import com.next.app.core.bi.Stats
import com.next.app.core.bi.StatsCalculator

/** BI en mémoire (mêmes règles de fusion/filtrage que la version Room) : sert aux tests sans base. */
class InMemoryBiRepository : BiRepository {
    val runs = mutableListOf<Run>()

    override suspend fun recordRun(activityId: String, timestamp: Long, variables: Map<String, String>) {
        val old = runs.firstOrNull { it.activityId == activityId && it.timestamp == timestamp }
        runs.removeAll { it === old }
        runs += Run(activityId, timestamp, (old?.variables ?: emptyMap()) + variables)
    }

    override suspend fun listRuns(activityId: String, filters: RunFilters): List<Run> =
        runs.filter { it.activityId == activityId && it.timestamp >= (filters.fromMillis ?: Long.MIN_VALUE) && it.timestamp <= (filters.toMillis ?: Long.MAX_VALUE) }
            .sortedBy { it.timestamp }
            .let { list -> filters.lastN?.let { list.takeLast(it) } ?: list }

    override suspend fun runSummary(activityId: String, filters: RunFilters): RunSummary =
        listRuns(activityId, filters).let { RunSummary(it.size, it.firstOrNull()?.timestamp, it.lastOrNull()?.timestamp) }

    override suspend fun runStats(activityId: String, filters: RunFilters, deltas: List<DeltaSpec>): Stats =
        StatsCalculator.compute(activityId, listRuns(activityId, filters), deltas)

    override suspend fun deleteRun(activityId: String, timestamp: Long) {
        runs.removeAll { it.activityId == activityId && it.timestamp == timestamp }
    }

    override suspend fun deleteRuns(activityId: String) {
        runs.removeAll { it.activityId == activityId }
    }

    override suspend fun activityIds(): List<String> = runs.map { it.activityId }.distinct()
    override suspend fun exportAll(): List<Run> = runs.toList()
    override suspend fun importAll(runs: List<Run>): Int {
        runs.forEach { r -> this.runs.removeAll { it.activityId == r.activityId && it.timestamp == r.timestamp }; this.runs += r }
        return runs.size
    }
}