package com.next.app.di

import android.content.Context
import androidx.room.Room
import com.next.app.core.bi.BiRepository
import com.next.app.core.model.SampleActivities
import com.next.app.core.permission.PermissionChecker
import com.next.app.platform.AndroidPermissionChecker
import com.next.app.storage.ActivityRepository
import com.next.app.storage.AppStorage
import com.next.app.storage.DashboardRepository
import com.next.app.storage.JsonActivityRepository
import com.next.app.storage.JsonDashboardRepository
import com.next.app.storage.Migrations
import com.next.app.storage.NextDatabase
import com.next.app.storage.RoomBiRepository
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import androidx.room.RoomDatabase
import java.time.Clock
import javax.inject.Singleton

@Module
@InstallIn(SingletonComponent::class)
abstract class BindingsModule {
    @Binds abstract fun permissionChecker(impl: AndroidPermissionChecker): PermissionChecker
}

/** Horloge injectable : remplacée par une horloge fixe dans les tests. */
@Module
@InstallIn(SingletonComponent::class)
object TimeModule {
    @Provides @Singleton
    fun clock(): Clock = Clock.systemUTC()
}

/** Fichiers JSON (activities, dashboards) : emplacement fourni par [AppStorage]. */
@Module
@InstallIn(SingletonComponent::class)
object StorageModule {
    @Provides @Singleton
    fun activityRepository(storage: AppStorage): ActivityRepository =
        JsonActivityRepository(file = storage.activitiesFile, seed = SampleActivities.demo() + SampleActivities.loopDemo() + SampleActivities.matchDemo())

    @Provides @Singleton
    fun dashboardRepository(storage: AppStorage): DashboardRepository =
        JsonDashboardRepository(file = storage.dashboardsFile)
}

/** Base SQLite (Room) des runs : même dossier que les JSON, migrations explicites uniquement. */
@Module
@InstallIn(SingletonComponent::class)
object DatabaseModule {
    @Provides @Singleton
    fun database(@ApplicationContext context: Context, storage: AppStorage): NextDatabase =
        Room.databaseBuilder(context, NextDatabase::class.java, storage.databaseFile.absolutePath)
            // TRUNCATE (pas de WAL) : un seul fichier cohérent, plus sûr sur stockage externe et pour l'Auto Backup.
            .setJournalMode(RoomDatabase.JournalMode.TRUNCATE)
            .addMigrations(*Migrations.ALL)
            // ⚠️ JAMAIS de fallbackToDestructiveMigration() : ce serait perdre les runs à la moindre erreur de migration.
            .build()

    @Provides @Singleton
    fun biRepository(db: NextDatabase): BiRepository = RoomBiRepository(db)
}
