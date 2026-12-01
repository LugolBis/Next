package com.next.app.testutil

import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.storage.ActivityRepository
import com.next.app.storage.DashboardRepository
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow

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
