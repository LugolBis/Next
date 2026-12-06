package com.next.app.di

import com.next.app.core.service.NextService
import com.next.app.services.BiService
import com.next.app.services.CaseService
import com.next.app.services.ClockService
import com.next.app.services.ConditionService
import com.next.app.services.DashBoardService
import com.next.app.services.ExceptionService
import com.next.app.services.ListenerService
import com.next.app.services.LoopService
import com.next.app.services.MatchService
import com.next.app.services.SetService
import com.next.app.services.SpeakerService
import com.next.app.services.WaitService
import com.next.app.services.VibrateService
import com.next.app.services.RetryService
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
    @Binds @IntoSet abstract fun clock(impl: ClockService): NextService
    @Binds @IntoSet abstract fun bi(impl: BiService): NextService
    @Binds @IntoSet abstract fun dashboard(impl: DashBoardService): NextService
    @Binds @IntoSet abstract fun vibrate(impl: VibrateService): NextService
    @Binds @IntoSet abstract fun loop(impl: LoopService): NextService
    @Binds @IntoSet abstract fun condition(impl: ConditionService): NextService
    @Binds @IntoSet abstract fun setService(impl: SetService): NextService
    @Binds @IntoSet abstract fun matchService(impl: MatchService): NextService
    @Binds @IntoSet abstract fun caseService(impl: CaseService): NextService
    @Binds @IntoSet abstract fun retryService(impl: RetryService): NextService
    @Binds @IntoSet abstract fun exceptionService(impl: ExceptionService): NextService
}
