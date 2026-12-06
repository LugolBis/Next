package com.next.app.services

import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceFailureException
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `exception` : échoue volontairement avec le message fourni.
 *
 * Utile pour tester la gestion d'erreurs d'une activity (reprise, `retry`, `try`, journalisation…).
 * Le paramètre `text` est un [ParamType.STRING] ordinaire : l'engine substitue les `$VARIABLE`
 * avant l'appel, exactement comme pour les autres services. Rien à faire ici.
 */
@Singleton
class ExceptionService @Inject constructor() : NextService {
    override val id = "exception"
    override val displayName = "Exception"
    override val description = "Échoue volontairement avec le message fourni."
    override val parameters = listOf(
        ParamSpec("text", ParamType.STRING, description = "Message d'erreur ; peut contenir \$VARIABLE"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val text = params.string("text").trim()
        if (text.isEmpty()) throw InvalidParameterException("text", "le message ne peut pas être vide")
        throw ServiceFailureException(id, RuntimeException(text))
    }
}