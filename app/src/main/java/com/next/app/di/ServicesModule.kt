package com.next.app.di

import com.next.app.core.service.NextService
import com.next.app.services.ListenerService
import com.next.app.services.SpeakerService
import com.next.app.services.WaitService
import dagger.Binds
import dagger.Module
import dagger.hilt.InstallIn
import dagger.hilt.components.SingletonComponent
import dagger.multibindings.IntoSet

/**
 * ★ LE fichier à modifier pour ajouter un service : une ligne `@Binds @IntoSet` par service.
 * Le `ServiceRegistry` reçoit automatiquement l'ensemble (multibinding Hilt).
 */
@Module
@InstallIn(SingletonComponent::class)
abstract class ServicesModule {
    @Binds @IntoSet abstract fun listener(impl: ListenerService): NextService
    @Binds @IntoSet abstract fun speaker(impl: SpeakerService): NextService
    @Binds @IntoSet abstract fun wait(impl: WaitService): NextService
}
