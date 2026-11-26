package com.next.app.storage

import com.next.app.core.model.Activity
import kotlinx.coroutines.flow.Flow

/** Accès aux activities persistées. L'UI ne connaît que cette interface (donc facile à simuler). */
interface ActivityRepository {
    /** Liste courante, réémise à chaque modification. */
    val activities: Flow<List<Activity>>

    suspend fun get(id: String): Activity?

    /** Crée ou remplace (selon l'`id`). */
    suspend fun save(activity: Activity)

    suspend fun delete(id: String)
}
