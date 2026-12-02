package com.next.app.core.engine

import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.model.Activity
import com.next.app.core.registry.ServiceRegistry

/**
 * Problème détecté dans une activity. [stepId] identifie l'étape concernée (`null` = problème global).
 * Un [warning] n'empêche pas l'enregistrement ; une erreur, si.
 */
data class ValidationIssue(val stepId: String?, val message: String, val warning: Boolean = false)

/** Validation statique (avant sauvegarde / exécution), blocs imbriqués compris. Pure et testable. */
object ActivityValidator {
    /** Niveaux d'imbrication maximum (au-delà, l'éditeur devient illisible). */
    const val MAX_DEPTH = 20

    fun validate(activity: Activity, registry: ServiceRegistry): List<ValidationIssue> {
        val issues = mutableListOf<ValidationIssue>()

        if (activity.name.isBlank()) issues += ValidationIssue(null, "Le nom de l'activity est obligatoire.")

        val seen = mutableSetOf<String>()
        activity.variables.forEach { variable ->
            when {
                !VariableResolver.NAME_REGEX.matches(variable.name) ->
                    issues += ValidationIssue(null, "Nom de variable invalide : « ${variable.name} » (lettres, chiffres et _, sans commencer par un chiffre).")
                !seen.add(variable.name) ->
                    issues += ValidationIssue(null, "Variable en double : ${variable.name}")
            }
        }

        ScopeWalker.walk(activity, registry) { step, service, visible, depth ->
            fun error(message: String) { issues += ValidationIssue(step.id, message) }

            if (depth > MAX_DEPTH) error("Imbrication trop profonde (maximum $MAX_DEPTH niveaux de blocs).")
            if (service == null) {
                error("Service inconnu : « ${step.serviceId} ».")
                return@walk
            }

            service.parameters.forEach { spec ->
                val raw = step.params[spec.name]?.takeIf { it.isNotBlank() } ?: spec.defaultValue
                if (raw == null) {
                    if (spec.required) error("Paramètre obligatoire manquant : ${spec.name}.")
                    return@forEach
                }
                val referenced: Set<String> = when {
                    spec.expression -> try {
                        ExpressionParser.variables(ExpressionParser.parse(raw))
                    } catch (e: ExpressionSyntaxException) {
                        error("Expression invalide (${spec.name}) : ${e.message}")
                        emptySet()
                    }
                    spec.expressionList -> try {
                        ExpressionParser.parseList(raw).flatMapTo(LinkedHashSet()) { ExpressionParser.variables(it) }
                    } catch (e: ExpressionSyntaxException) {
                        error("Expression invalide (${spec.name}) : ${e.message}")
                        emptySet()
                    }
                    spec.variableList -> VariableNameList.parse(raw).toSet()
                    else -> VariableResolver.referencedVariables(raw)
                }
                referenced.filterNot { it in visible }.forEach { error("Variable non définie : \$$it (paramètre ${spec.name}).") }

                // Valeur parmi une liste : contrôlée ici seulement si elle est littérale (sans `$variable` à résoudre).
                if (spec.choices.isNotEmpty() && VariableResolver.referencedVariables(raw).isEmpty() && raw !in spec.choices) {
                    error("Valeur invalide pour ${spec.name} : « $raw » (attendu : ${spec.choices.joinToString(" · ")}).")
                }
            }

            step.outputVariable?.takeIf { it.isNotBlank() }?.let { output ->
                if (!VariableResolver.NAME_REGEX.matches(output)) error("Nom de variable de sortie invalide : « $output ».")
            }

            service.validate(step).forEach { issues += ValidationIssue(step.id, it.message, it.warning) }
        }
        return issues
    }
}