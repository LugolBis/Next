package com.next.app.services

import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.time.Timestamps
import java.time.Clock
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `clock` : renvoie l'instant courant en **output**. Nommez la variable de sortie de l'étape
 * (ex. `T0`) pour la réutiliser ensuite (`$T0`, service `bi`, dashboards…).
 *
 * Paramètres : `format` (`ISO` par défaut ou `EPOCH_MILLIS`) et `zone` (`Europe/Paris` par défaut, `UTC`…).
 */
@Singleton
class ClockService @Inject constructor(private val clock: Clock) : NextService {
    override val id = "clock"
    override val displayName = "Clock"
    override val description = "Renvoie l'heure courante (Europe/Paris par défaut) ; à stocker dans une variable de sortie, ex. T0."
    override val parameters: List<ParamSpec> = Timestamps.OUTPUT_PARAMS

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult =
        ServiceResult.Success(output = Timestamps.format(clock.instant(), params))
}
