package com.next.app.core.bi

import com.next.app.core.engine.VariableNameList
import com.next.app.core.model.Activity

/** Noms du service `bi`, partagés avec l'éditeur de dashboards (sans dépendre du package `services`). */
object BiNames {
    const val SERVICE_ID = "bi"
    const val PARAM_VARIABLES = "variables_a_stocker"

    /**
     * Variables réellement enregistrées par [activity] (celles listées dans ses étapes `bi`). À défaut,
     * toutes les variables connues (globales + sorties d'étapes) : sert de suggestions dans l'éditeur.
     */
    fun recordedVariables(activity: Activity): List<String> {
        val recorded = activity.steps
            .filter { it.serviceId == SERVICE_ID }
            .flatMap { VariableNameList.parse(it.params[PARAM_VARIABLES].orEmpty()) }
            .distinct()
        if (recorded.isNotEmpty()) return recorded
        return (activity.variables.map { it.name } + activity.steps.mapNotNull { it.outputVariable })
            .filter { it.isNotBlank() }.distinct()
    }
}
