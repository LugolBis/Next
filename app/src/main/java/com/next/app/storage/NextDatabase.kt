package com.next.app.storage

import androidx.room.Database
import androidx.room.RoomDatabase
import androidx.room.migration.Migration

/**
 * Base SQLite locale (Room).
 *
 * ⚠️ RÈGLE ABSOLUE (persistance) : toute modification du schéma = incrémenter `version` **et** ajouter
 * une [Migration] explicite dans [Migrations]. `fallbackToDestructiveMigration*` est interdit
 * (un garde-fou dans la CI fait échouer le build s'il apparaît).
 */
@Database(entities = [RunEntity::class], version = NextDatabase.VERSION, exportSchema = true)
abstract class NextDatabase : RoomDatabase() {
    abstract fun runDao(): RunDao

    companion object {
        /**
         * Version courante du schéma. Un test (`MigrationsTest`) échoue si cette valeur augmente sans
         * qu'une migration contiguë correspondante soit enregistrée dans [Migrations].
         */
        const val VERSION = 1
    }
}

/**
 * Registre des migrations de [NextDatabase]. Version 1 = schéma initial : rien à migrer pour l'instant.
 *
 * Exemple à copier quand le schéma évolue (ici : ajout d'une colonne `note`, passage 1 → 2) :
 * ```
 * val MIGRATION_1_2 = object : Migration(1, 2) {
 *     override fun migrate(db: SupportSQLiteDatabase) {
 *         db.execSQL("ALTER TABLE runs ADD COLUMN note TEXT NOT NULL DEFAULT ''")
 *     }
 * }
 * val ALL = arrayOf(MIGRATION_1_2)
 * ```
 * puis committer le fichier `app/schemas/.../2.json` généré par Room.
 */
object Migrations {
    val ALL: Array<Migration> = emptyArray()
}
