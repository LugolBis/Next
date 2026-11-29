package com.next.app.storage

import android.content.Context
import android.os.Environment
import dagger.hilt.android.qualifiers.ApplicationContext
import java.io.File
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Emplacement **unique** des données de l'app (JSON + base SQLite).
 *
 * Racine = `getExternalFilesDir(null)` (`/storage/emulated/0/Android/data/com.next.app/files`) si le
 * stockage externe app-spécifique est monté, sinon `filesDir` (stockage interne).
 *
 * Garanties (détail dans le README, § Persistance) :
 *  - mise à jour de l'APK (`adb install -r`, ou ouverture d'un APK signé avec la **même clé**) : données conservées ;
 *  - désinstallation, « Effacer les données », changement de clé de signature (désinstallation forcée) : données perdues
 *    → d'où l'export/import JSON et l'Auto Backup.
 * Le dossier est lisible par l'utilisateur via USB/MTP et `adb pull` (restrictions d'Android 11+ sur `Android/data`
 * pour les autres applications).
 */
@Singleton
class AppStorage @Inject constructor(@ApplicationContext context: Context) {

    val root: File
    val usesExternalStorage: Boolean
    val activitiesFile: File
    val dashboardsFile: File
    val databaseFile: File

    init {
        val external = context.getExternalFilesDir(null)?.takeIf {
            Environment.getExternalStorageState(it) == Environment.MEDIA_MOUNTED && (it.isDirectory || it.mkdirs())
        }
        root = external ?: context.filesDir
        usesExternalStorage = external != null
        activitiesFile = File(root, "activities.json")
        dashboardsFile = File(root, "dashboards.json")
        databaseFile = File(root, "databases/next.db").also { it.parentFile?.mkdirs() }

        // Version précédente de l'app : activities.json vivait dans filesDir → on le reprend une fois.
        if (usesExternalStorage) LegacyFiles.migrate(File(context.filesDir, "activities.json"), activitiesFile)
    }
}

/** Reprise des fichiers d'anciennes versions (testable en JVM). */
object LegacyFiles {
    /**
     * Copie [old] vers [new] si [old] existe et que [new] n'existe pas encore, puis renomme [old] en
     * `*.migrated` (copie de sécurité conservée). Renvoie vrai si une migration a eu lieu.
     */
    fun migrate(old: File, new: File): Boolean {
        if (!old.exists() || new.exists()) return false
        new.parentFile?.mkdirs()
        old.copyTo(new)
        old.renameTo(File(old.parentFile, old.name + ".migrated"))
        return true
    }
}
