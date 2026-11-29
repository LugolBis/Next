package com.next.app.storage

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.flow.onStart
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import java.io.File

/**
 * Magasin générique « une liste d'objets dans un fichier JSON » (activities, dashboards).
 *
 *  - cache mémoire + [Mutex] : lectures/écritures sérialisées, pas de condition de course ;
 *  - écriture **atomique** (fichier temporaire puis renommage) : un crash ne corrompt pas le fichier ;
 *  - fichier illisible ou de version trop récente : copié en `.corrupt` (rien n'est perdu), liste vide.
 *
 * @param decode lit le contenu du fichier ; doit lancer [IllegalArgumentException] (dont
 *   `SerializationException`) si le contenu est invalide ou trop récent.
 */
internal class JsonListStore<T>(
    private val file: File,
    private val seed: List<T>,
    private val io: CoroutineDispatcher,
    private val idOf: (T) -> String,
    private val decode: (String) -> List<T>,
    private val encode: (List<T>) -> String,
) {
    private val mutex = Mutex()
    private val cache = MutableStateFlow<List<T>?>(null)

    val items: Flow<List<T>> = cache
        .onStart { mutex.withLock { loadLocked() } }
        .filterNotNull()
        .distinctUntilChanged()

    suspend fun get(id: String): T? = mutex.withLock { loadLocked().firstOrNull { idOf(it) == id } }

    suspend fun snapshot(): List<T> = mutex.withLock { loadLocked() }

    suspend fun upsert(item: T) = upsertAll(listOf(item))

    /** Crée ou remplace (selon l'identifiant) chaque élément, en une seule écriture. */
    suspend fun upsertAll(items: List<T>) = update { list ->
        val byId = items.associateBy(idOf)
        list.map { byId[idOf(it)] ?: it } + items.filter { n -> list.none { idOf(it) == idOf(n) } }.distinctBy(idOf)
    }

    suspend fun delete(id: String) = update { list -> list.filterNot { idOf(it) == id } }

    private suspend fun update(transform: (List<T>) -> List<T>) = mutex.withLock {
        val updated = transform(loadLocked())
        withContext(io) { writeAtomically(updated) }
        cache.value = updated
    }

    /** À appeler uniquement avec [mutex] verrouillé. */
    private suspend fun loadLocked(): List<T> =
        cache.value ?: withContext(io) { readFromDisk() }.also { cache.value = it }

    private fun readFromDisk(): List<T> {
        if (!file.exists()) return seed
        return try {
            decode(file.readText())
        } catch (e: IllegalArgumentException) {
            runCatching { file.copyTo(File(file.parentFile, file.name + ".corrupt"), overwrite = true) }
            emptyList()
        }
    }

    private fun writeAtomically(list: List<T>) {
        val text = encode(list)
        file.parentFile?.mkdirs()
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeText(text)
        if (!tmp.renameTo(file)) { // repli si le renommage atomique échoue
            file.writeText(text)
            tmp.delete()
        }
    }
}
