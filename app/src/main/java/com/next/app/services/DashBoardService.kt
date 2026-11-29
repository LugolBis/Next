package com.next.app.services

import com.next.app.core.bi.DashboardEvaluator
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.storage.DashboardRepository
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `dashboard` : évalue un DashBoard enregistré (via l'API BI) et renvoie son **résumé texte**
 * en output (ex. « Temps de réaction: Mesures 12, Moyenne 842 ms, … »), réutilisable par exemple par un
 * service `speaker` (`$SUMMARY`). L'affichage graphique est l'écran « Previous » de l'application.
 */
@Singleton
class DashBoardService @Inject constructor(
    private val dashboards: DashboardRepository,
    private val evaluator: DashboardEvaluator,
) : NextService {
    override val id = "dashboard"
    override val displayName = "DashBoard"
    override val description = "Évalue un DashBoard et renvoie son résumé texte (à stocker dans une variable)."
    override val parameters = listOf(
        ParamSpec("dashboard", ParamType.STRING, description = "Nom (ou identifiant) du DashBoard à évaluer"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val query = params.string("dashboard")
        val dashboard = dashboards.findByIdOrName(query)
            ?: throw InvalidParameterException("dashboard", "aucun DashBoard nommé « $query »")
        return ServiceResult.Success(output = evaluator.evaluate(dashboard).summaryText)
    }
}
