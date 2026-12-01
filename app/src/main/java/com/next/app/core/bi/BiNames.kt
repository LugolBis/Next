package com.next.app.core.bi

import com.next.app.core.engine.VariableNameList
import com.next.app.core.model.Activity
import com.next.app.core.model.StepTree

/** Noms du service `bi`, partagés avec l'éditeur de dashboards (sans dépendre du package `services`). */
object BiNames {
    const val SERVICE_ID = "bi"
    const val PARAM_VARIABLES = "variables_a_stocker"

    /**
     * Variables réellement enregistrées par [activity] (celles listées dans ses étapes `bi`). À défaut,
     * toutes les variables connues (globales + sorties d'étapes) : sert de suggestions dans l'éditeur.
     */
    fun recordedVariables(activity: Activity): List<String> {
        val all = StepTree.allSteps(activity.steps)
        val recorded = all
            .filter { it.serviceId == SERVICE_ID }
            .flatMap { VariableNameList.parse(it.params[PARAM_VARIABLES].orEmpty()) }
            .distinct()

        if (recorded.isNotEmpty()) return recorded
        return (activity.variables.map { it.name } + all.mapNotNull { it.outputVariable })
            .filter { it.isNotBlank() }.distinct()
    }
}
