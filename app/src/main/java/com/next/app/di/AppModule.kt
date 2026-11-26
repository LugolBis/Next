package com.next.app.di

import android.content.Context
import com.next.app.core.model.SampleActivities
import com.next.app.core.permission.PermissionChecker
import com.next.app.platform.AndroidPermissionChecker
import com.next.app.storage.ActivityRepository
import com.next.app.storage.JsonActivityRepository
import dagger.Binds
import dagger.Module
import dagger.Provides
import dagger.hilt.InstallIn
import dagger.hilt.android.qualifiers.ApplicationContext
import dagger.hilt.components.SingletonComponent
import java.io.File
import javax.inject.Singleton

@Module
@InstallIn(SingletonComponent::class)
abstract class BindingsModule {
    @Binds abstract fun permissionChecker(impl: AndroidPermissionChecker): PermissionChecker
}

@Module
@InstallIn(SingletonComponent::class)
object StorageModule {
    @Provides
    @Singleton
    fun activityRepository(@ApplicationContext context: Context): ActivityRepository =
        JsonActivityRepository(
            file = File(context.filesDir, "activities.json"),
            seed = SampleActivities.demo(),
        )
}
