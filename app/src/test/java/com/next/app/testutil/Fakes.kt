package com.next.app.testutil

import com.next.app.core.bi.BiRepository
import com.next.app.core.bi.DeltaSpec
import com.next.app.core.bi.Run
import com.next.app.core.bi.RunFilters
import com.next.app.core.bi.RunSummary
import com.next.app.core.bi.Stats
import com.next.app.core.bi.StatsCalculator
import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.storage.ActivityRepository
import com.next.app.storage.DashboardRepository
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow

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

class InMemoryActivityRepository(initial: List<Activity> = emptyList()) : ActivityRepository {
    private val state = MutableStateFlow(initial)
    override val activities: Flow<List<Activity>> = state
    override suspend fun get(id: String) = state.value.firstOrNull { it.id == id }
    override suspend fun save(activity: Activity) {
        state.value = state.value.filterNot { it.id == activity.id } + activity
    }
    override suspend fun delete(id: String) {
        state.value = state.value.filterNot { it.id == id }
    }
}

class InMemoryDashboardRepository(initial: List<Dashboard> = emptyList()) : DashboardRepository {
    private val state = MutableStateFlow(initial)
    override val dashboards: Flow<List<Dashboard>> = state
    override suspend fun get(id: String) = state.value.firstOrNull { it.id == id }
    override suspend fun save(dashboard: Dashboard) {
        state.value = state.value.filterNot { it.id == dashboard.id } + dashboard
    }
    override suspend fun delete(id: String) {
        state.value = state.value.filterNot { it.id == id }
    }
}
