package com.next.app.storage

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query

/**
 * Accès SQL aux runs. Convention des filtres : `from`/`to` bornes incluses (epoch millis),
 * `limit` = nombre de runs **les plus récents** à garder (`-1` = pas de limite).
 */
@Dao
interface RunDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(run: RunEntity)

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(runs: List<RunEntity>)

    @Query("SELECT * FROM runs WHERE id_activity = :activityId AND timestamp = :timestamp")
    suspend fun find(activityId: String, timestamp: Long): RunEntity?

    /** Runs filtrés, renvoyés du plus ancien au plus récent. */
    @Query(
        """
        SELECT * FROM (
            SELECT * FROM runs
            WHERE id_activity = :activityId AND timestamp BETWEEN :from AND :to
            ORDER BY timestamp DESC
            LIMIT :limit
        ) ORDER BY timestamp ASC
        """,
    )
    suspend fun runs(activityId: String, from: Long, to: Long, limit: Int): List<RunEntity>

    /** Agrégat calculé par SQLite : nombre de runs, premier et dernier timestamp. */
    @Query(
        """
        SELECT COUNT(*) AS count, MIN(timestamp) AS firstTimestamp, MAX(timestamp) AS lastTimestamp FROM (
            SELECT timestamp FROM runs
            WHERE id_activity = :activityId AND timestamp BETWEEN :from AND :to
            ORDER BY timestamp DESC
            LIMIT :limit
        )
        """,
    )
    suspend fun summary(activityId: String, from: Long, to: Long, limit: Int): RunSummaryRow

    @Query("DELETE FROM runs WHERE id_activity = :activityId AND timestamp = :timestamp")
    suspend fun delete(activityId: String, timestamp: Long)

    @Query("DELETE FROM runs WHERE id_activity = :activityId")
    suspend fun deleteForActivity(activityId: String): Int

    @Query("SELECT DISTINCT id_activity FROM runs ORDER BY id_activity")
    suspend fun activityIds(): List<String>

    @Query("SELECT * FROM runs ORDER BY id_activity, timestamp")
    suspend fun all(): List<RunEntity>
}
