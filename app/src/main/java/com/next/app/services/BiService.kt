package com.next.app.services

import com.next.app.core.bi.BiNames
import com.next.app.core.bi.BiRepository
import com.next.app.core.engine.VariableNameList
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.UnresolvedVariableException
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `bi` : persiste dans SQLite (table `runs`) les variables choisies pour le run courant.
 *
 * Le paramètre `variables_a_stocker` contient des **noms** de variables (`["$T0", "$T_DETECT"]` ou
 * `T0, T_DETECT`) : l'engine ne les substitue pas (`variableList = true`) ; le service lit leurs valeurs
 * dans le contexte d'exécution. La clé du run est `(id de l'activity, instant de démarrage du run)` ;
 * plusieurs étapes `bi` dans une même exécution fusionnent leurs variables dans la même ligne.
 *
 * Sortie : l'instant de démarrage du run (epoch millis), clé de la ligne enregistrée.
 */
@Singleton
class BiService @Inject constructor(private val bi: BiRepository) : NextService {
    override val id = BiNames.SERVICE_ID
    override val displayName = "BI"
    override val description = "Enregistre dans la base locale les variables choisies pour ce run (statistiques : DashBoards)."
    override val parameters = listOf(
        ParamSpec(
            PARAM, ParamType.STRING, variableList = true,
            description = "Noms des variables à stocker : [\"\$T0\", \"\$T_DETECT\"] ou T0, T_DETECT",
        ),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val names = VariableNameList.parse(params.string(PARAM))
        if (names.isEmpty()) throw InvalidParameterException(PARAM, "indiquez au moins un nom de variable")
        val values = names.associateWith { name ->
            context.variables[name] ?: throw UnresolvedVariableException(name)
        }
        bi.recordRun(context.activityId, context.runStartedAtMillis, values)
        return ServiceResult.Success(output = context.runStartedAtMillis.toString())
    }

    companion object {
        const val PARAM = BiNames.PARAM_VARIABLES
    }
}
