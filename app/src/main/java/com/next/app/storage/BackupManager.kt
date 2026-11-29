package com.next.app.storage

import com.next.app.core.bi.BiRepository
import com.next.app.core.bi.Run
import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.core.time.Timestamps
import kotlinx.coroutines.flow.first
import kotlinx.serialization.Serializable
import java.time.Clock
import javax.inject.Inject

/** Contenu d'un fichier de sauvegarde : tout ce qui est persisté par l'app, en un seul JSON lisible. */
@Serializable
data class BackupFile(
    val format: String = FORMAT,
    val version: Int = CURRENT_VERSION,
    val exportedAt: String = "",
    val activities: List<Activity> = emptyList(),
    val dashboards: List<Dashboard> = emptyList(),
    val runs: List<BackupRun> = emptyList(),
) {
    companion object {
        const val FORMAT = "next-backup"
        const val CURRENT_VERSION = 1
    }
}

@Serializable
data class BackupRun(val activityId: String, val timestamp: Long, val variables: Map<String, String>)

data class ImportReport(val activities: Int, val dashboards: Int, val runs: Int)

/**
 * Export/import de sauvegarde (accessible depuis l'UI via le Storage Access Framework). C'est le seul
 * filet qui survit à une désinstallation et permet de changer de téléphone.
 *
 * L'import **fusionne** : activities et dashboards sont créés ou remplacés selon leur `id`, les runs selon
 * `(id_activity, timestamp)`. Il ne supprime jamais rien.
 */
class BackupManager @Inject constructor(
    private val activities: ActivityRepository,
    private val dashboards: DashboardRepository,
    private val bi: BiRepository,
    private val clock: Clock = Clock.systemUTC(),
) {
    suspend fun export(): String {
        val file = BackupFile(
            exportedAt = Timestamps.format(clock.instant()),
            activities = activities.activities.first(),
            dashboards = dashboards.dashboards.first(),
            runs = bi.exportAll().map { BackupRun(it.activityId, it.timestamp, it.variables) },
        )
        return NextJson.encodeToString(BackupFile.serializer(), file)
    }

    /** @throws IllegalArgumentException si [text] n'est pas une sauvegarde Next valide ou supportée. */
    suspend fun import(text: String): ImportReport {
        val file = try {
            NextJson.decodeFromString(BackupFile.serializer(), text)
        } catch (e: IllegalArgumentException) {
            throw IllegalArgumentException("Ce fichier n'est pas une sauvegarde Next valide.", e)
        }
        require(file.format == BackupFile.FORMAT) { "Ce fichier n'est pas une sauvegarde Next." }
        require(file.version <= BackupFile.CURRENT_VERSION) {
            "Sauvegarde créée par une version plus récente de Next (format v${file.version})."
        }
        file.activities.forEach { activities.save(it) }
        file.dashboards.forEach { dashboards.save(it) }
        val runs = bi.importAll(file.runs.map { Run(it.activityId, it.timestamp, it.variables) })
        return ImportReport(file.activities.size, file.dashboards.size, runs)
    }
}
