package com.next.app.storage

import com.next.app.core.model.Dashboard
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.serialization.Serializable
import kotlinx.serialization.json.Json
import java.io.File

/** CRUD des dashboards (mêmes garanties que les activities). */
interface DashboardRepository {
    val dashboards: Flow<List<Dashboard>>
    suspend fun get(id: String): Dashboard?

    /** Crée ou remplace (selon l'`id`). */
    suspend fun save(dashboard: Dashboard)
    suspend fun delete(id: String)

    /** Retrouve un dashboard par identifiant **ou** par nom (insensible à la casse). */
    suspend fun findByIdOrName(query: String): Dashboard? =
        dashboards.first().firstOrNull { it.id == query || it.name.equals(query.trim(), ignoreCase = true) }
}

/** Enveloppe versionnée de `dashboards.json`. */
@Serializable
data class DashboardsFile(
    val version: Int = CURRENT_VERSION,
    val dashboards: List<Dashboard> = emptyList(),
) {
    companion object {
        const val CURRENT_VERSION = 1
    }
}

class JsonDashboardRepository(
    file: File,
    private val json: Json = NextJson,
    io: CoroutineDispatcher = Dispatchers.IO,
) : DashboardRepository {

    private val store = JsonListStore(
        file = file,
        seed = emptyList<Dashboard>(),
        io = io,
        idOf = Dashboard::id,
        decode = { text ->
            val parsed = json.decodeFromString(DashboardsFile.serializer(), text)
            require(parsed.version <= DashboardsFile.CURRENT_VERSION) {
                "Version de fichier non supportée : ${parsed.version}"
            }
            parsed.dashboards // point d'extension : migrations de version
        },
        encode = { json.encodeToString(DashboardsFile.serializer(), DashboardsFile(dashboards = it)) },
    )

    override val dashboards: Flow<List<Dashboard>> = store.items
    override suspend fun get(id: String): Dashboard? = store.get(id)
    override suspend fun save(dashboard: Dashboard) = store.upsert(dashboard)
    override suspend fun delete(id: String) = store.delete(id)
}
