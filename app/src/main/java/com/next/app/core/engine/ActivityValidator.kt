package com.next.app.core.engine

import com.next.app.core.model.Activity
import com.next.app.core.registry.ServiceRegistry

/** Problème détecté dans une activity ; [stepIndex] est `null` pour un problème global. */
data class ValidationIssue(val stepIndex: Int?, val message: String)

/** Validation statique (avant sauvegarde / exécution). Pure et testable. */
object ActivityValidator {

    fun validate(activity: Activity, registry: ServiceRegistry): List<ValidationIssue> {
        val issues = mutableListOf<ValidationIssue>()

        if (activity.name.isBlank()) issues += ValidationIssue(null, "Le nom de l'activity est obligatoire.")

        // Variables « disponibles » à l'étape courante : globales + sorties des étapes précédentes.
        val defined = mutableSetOf<String>()
        activity.variables.forEach { variable ->
            when {
                !VariableResolver.NAME_REGEX.matches(variable.name) ->
                    issues += ValidationIssue(null, "Nom de variable invalide : « ${variable.name} » (lettres, chiffres et _, sans commencer par un chiffre).")
                !defined.add(variable.name) ->
                    issues += ValidationIssue(null, "Variable en double : ${variable.name}")
            }
        }

        activity.steps.forEachIndexed { index, step ->
            val service = registry.find(step.serviceId)
            if (service == null) {
                issues += ValidationIssue(index, "Service inconnu : « ${step.serviceId} ».")
                return@forEachIndexed
            }
            service.parameters.forEach { spec ->
                val raw = step.params[spec.name]?.takeIf { it.isNotBlank() } ?: spec.defaultValue
                if (raw == null) {
                    if (spec.required) issues += ValidationIssue(index, "Paramètre obligatoire manquant : ${spec.name}.")
                } else {
                    val referenced =
                        if (spec.variableList) VariableNameList.parse(raw).toSet()
                        else VariableResolver.referencedVariables(raw)
                    referenced
                        .filterNot { it in defined }
                        .forEach { issues += ValidationIssue(index, "Variable non définie : \$$it (paramètre ${spec.name}).") }
                }
            }
            step.outputVariable?.takeIf { it.isNotBlank() }?.let { output ->
                if (VariableResolver.NAME_REGEX.matches(output)) defined += output
                else issues += ValidationIssue(index, "Nom de variable de sortie invalide : « $output ».")
            }
        }
        return issues
    }
}
