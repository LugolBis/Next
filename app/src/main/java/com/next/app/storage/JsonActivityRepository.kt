package com.next.app.storage

import com.next.app.core.model.Activity
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.serialization.json.Json
import java.io.File

/**
 * Persistance des activities dans un fichier JSON versionné (voir [ActivitiesFile]).
 * Mécanique de lecture/écriture atomique : [JsonListStore].
 *
 * @param seed activities proposées tant qu'aucun fichier n'existe (démo au premier lancement).
 */
class JsonActivityRepository(
    file: File,
    private val json: Json = NextJson,
    seed: List<Activity> = emptyList(),
    io: CoroutineDispatcher = Dispatchers.IO,
) : ActivityRepository {

    private val store = JsonListStore(
        file = file,
        seed = seed,
        io = io,
        idOf = Activity::id,
        decode = { text ->
            val parsed = json.decodeFromString(ActivitiesFile.serializer(), text)
            require(parsed.version <= ActivitiesFile.CURRENT_VERSION) {
                "Version de fichier non supportée : ${parsed.version}"
            }
            migrate(parsed).activities
        },
        encode = { json.encodeToString(ActivitiesFile.serializer(), ActivitiesFile(activities = it)) },
    )

    override val activities: Flow<List<Activity>> = store.items
    override suspend fun get(id: String): Activity? = store.get(id)
    override suspend fun save(activity: Activity) = store.upsert(activity)
    override suspend fun delete(id: String) = store.delete(id)

    /** Point d'extension : transformer ici les anciennes versions du fichier vers la version courante. */
    private fun migrate(parsed: ActivitiesFile): ActivitiesFile = parsed
}
