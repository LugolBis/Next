package com.next.app.storage

import com.next.app.core.model.Activity
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import java.io.File

/**
 * Persistance dans un unique fichier JSON (`filesDir/activities.json`).
 *
 *  - cache mémoire + [Mutex] : lectures/écritures sérialisées, pas de condition de course ;
 *  - écriture **atomique** (fichier temporaire puis renommage) : un crash ne corrompt pas le fichier ;
 *  - fichier illisible ou trop récent : copié en `.corrupt` (rien n'est perdu), l'app repart d'une liste vide.
 *
 * @param seed activities proposées tant qu'aucun fichier n'existe (démo au premier lancement).
 */
class JsonActivityRepository(
    private val file: File,
    private val json: Json = NextJson,
    private val seed: List<Activity> = emptyList(),
    private val io: CoroutineDispatcher = Dispatchers.IO,
) : ActivityRepository {

    private val mutex = Mutex()
    private val cache = MutableStateFlow<List<Activity>?>(null)

    override val activities: Flow<List<Activity>> = cache
        .onStart { mutex.withLock { loadLocked() } }
        .filterNotNull()
        .distinctUntilChanged()

    override suspend fun get(id: String): Activity? =
        mutex.withLock { loadLocked().firstOrNull { it.id == id } }

    override suspend fun save(activity: Activity) = update { list ->
        if (list.any { it.id == activity.id }) list.map { if (it.id == activity.id) activity else it }
        else list + activity
    }

    override suspend fun delete(id: String) = update { list -> list.filterNot { it.id == id } }

    private suspend fun update(transform: (List<Activity>) -> List<Activity>) = mutex.withLock {
        val updated = transform(loadLocked())
        withContext(io) { writeAtomically(updated) }
        cache.value = updated
    }

    /** À appeler uniquement avec [mutex] verrouillé. */
    private suspend fun loadLocked(): List<Activity> =
        cache.value ?: withContext(io) { readFromDisk() }.also { cache.value = it }

    private fun readFromDisk(): List<Activity> {
        if (!file.exists()) return seed
        return try {
            val parsed = json.decodeFromString(ActivitiesFile.serializer(), file.readText())
            require(parsed.version <= ActivitiesFile.CURRENT_VERSION) {
                "Version de fichier non supportée : ${parsed.version}"
            }
            migrate(parsed).activities
        } catch (e: IllegalArgumentException) { // inclut SerializationException
            runCatching { file.copyTo(File(file.parentFile, file.name + ".corrupt"), overwrite = true) }
            emptyList()
        }
    }

    /** Point d'extension : transformer ici les anciennes versions du fichier vers la version courante. */
    private fun migrate(parsed: ActivitiesFile): ActivitiesFile = parsed

    private fun writeAtomically(list: List<Activity>) {
        val text = json.encodeToString(ActivitiesFile.serializer(), ActivitiesFile(activities = list))
        file.parentFile?.mkdirs()
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(file)) { // repli si le renommage atomique échoue
            file.writeText(text)
            tmp.delete()
        }
    }
}
