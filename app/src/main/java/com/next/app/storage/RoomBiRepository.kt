package com.next.app.storage

import androidx.room.withTransaction
import com.next.app.core.bi.BiRepository
import com.next.app.core.bi.DeltaSpec
import com.next.app.core.bi.Run
import com.next.app.core.bi.RunFilters
import com.next.app.core.bi.RunSummary
import com.next.app.core.bi.Stats
import com.next.app.core.bi.StatsCalculator
import kotlinx.serialization.builtins.MapSerializer
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json

/**
 * Implémentation Room de la BI : le filtrage et les agrégats de base sont faits par SQLite, les
 * statistiques par [StatsCalculator] (Kotlin pur) — jamais par l'UI.
 */
class RoomBiRepository(
    private val db: NextDatabase,
    private val json: Json = Json { ignoreUnknownKeys = true },
) : BiRepository {

    private val dao = db.runDao()
    private val mapSerializer = MapSerializer(String.serializer(), String.serializer())

    override suspend fun recordRun(activityId: String, timestamp: Long, variables: Map<String, String>) {
        db.withTransaction {
            val existing = dao.find(activityId, timestamp)?.let { decode(it.variablesJson) }.orEmpty()
            dao.upsert(RunEntity(activityId, timestamp, encode(existing + variables)))
        }
    }

    override suspend fun listRuns(activityId: String, filters: RunFilters): List<Run> =
        dao.runs(activityId, filters.from(), filters.to(), filters.limit()).map { it.toRun() }

    override suspend fun runSummary(activityId: String, filters: RunFilters): RunSummary =
        dao.summary(activityId, filters.from(), filters.to(), filters.limit())
            .let { RunSummary(it.count, it.firstTimestamp, it.lastTimestamp) }

    override suspend fun runStats(activityId: String, filters: RunFilters, deltas: List<DeltaSpec>): Stats =
        StatsCalculator.compute(activityId, listRuns(activityId, filters), deltas)

    override suspend fun deleteRun(activityId: String, timestamp: Long) = dao.delete(activityId, timestamp)

    override suspend fun deleteRuns(activityId: String) {
        dao.deleteForActivity(activityId)
    }

    override suspend fun activityIds(): List<String> = dao.activityIds()

    override suspend fun exportAll(): List<Run> = dao.all().map { it.toRun() }

    override suspend fun importAll(runs: List<Run>): Int {
        dao.upsertAll(runs.map { RunEntity(it.activityId, it.timestamp, encode(it.variables)) })
        return runs.size
    }

    private fun RunEntity.toRun() = Run(idActivity, timestamp, decode(variablesJson))
    private fun encode(map: Map<String, String>): String = json.encodeToString(mapSerializer, map)
    private fun decode(text: String): Map<String, String> = json.decodeFromString(mapSerializer, text)

    private fun RunFilters.from() = fromMillis ?: Long.MIN_VALUE
    private fun RunFilters.to() = toMillis ?: Long.MAX_VALUE
    private fun RunFilters.limit() = lastN?.takeIf { it > 0 } ?: -1
}
