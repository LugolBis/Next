package com.next.app.services

import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import kotlinx.coroutines.delay
import javax.inject.Inject
import javax.inject.Singleton

/** Service `wait` : fait une pause. Sert aussi d'exemple minimal d'extension (voir README). */
@Singleton
class WaitService @Inject constructor() : NextService {
    override val id = "wait"
    override val displayName = "Wait"
    override val description = "Attend un nombre de secondes."
    override val parameters = listOf(
        ParamSpec("seconds", ParamType.DECIMAL, description = "Durée de la pause en secondes"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val seconds = params.double("seconds")
        if (seconds < 0) throw InvalidParameterException("seconds", "doit être positif ou nul")
        delay((seconds * 1000).toLong()) // `delay` est annulable : « Arrêter » fonctionne
        return ServiceResult.Success()
    }
}
