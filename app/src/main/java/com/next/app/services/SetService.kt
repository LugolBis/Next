package com.next.app.services

import com.next.app.core.engine.VariableResolver
import com.next.app.core.expr.ExpressionEvaluator
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.model.ServiceCall
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.StepCheck
import java.time.Clock
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `set` : calcule une **expression** et range le résultat dans une **variable globale** (créée si elle n'existe
 * pas, écrasée sinon). C'est le même langage que le service `condition` (voir `core/expr/ExpressionHelp.kt`), mais le
 * résultat n'est pas forcément un booléen : nombre, texte, vrai/faux ou date.
 *
 * Exemples (`variable` = `expression`) :
 *  - `N` = `$N + 1` (compteur) ; `TOTAL` = `$TOTAL + (time($T1) - time($T0))` (cumul de durées) ;
 *  - `NOM` = `upper(trim($NOM))` ; `ANSWER` = `$SCORE >= 10 && $TRIES < 3` (booléen) ;
 *  - `LIMITE` = `now() + seconds(30)` (date).
 *
 * L'expression n'est **jamais substituée textuellement** : les `$NOM` sont liés aux variables avec leur type (comme dans
 * `condition`). La variable n'est écrite que si l'évaluation réussit en entier : une erreur ne la modifie pas.
 *
 * Plusieurs opérations → plusieurs étapes `set`, exécutées dans l'ordre (la 2e voit le résultat de la 1re).
 *
 * Sortie : la valeur calculée (donc aussi utilisable via « Stocker la sortie dans la variable »).
 */
@Singleton
class SetService @Inject constructor(clock: Clock) : NextService {
    private val evaluator = ExpressionEvaluator(clock)

    override val id = ID
    override val displayName = "Set"
    override val description = "Calcule une expression (calculs, texte, casts, dates) et la stocke dans une variable globale."
    override val parameters = listOf(
        ParamSpec(
            VARIABLE, ParamType.STRING,
            description = "Nom de la variable à définir ou écraser, sans « \$ ». Ex. TOTAL",
        ),
        ParamSpec(
            EXPRESSION, ParamType.STRING, expression = true,
            description = "Valeur calculée. Ex. \$N + 1  ·  upper(\$NOM)  ·  time(\$T1) - time(\$T0)  ·  \"Bonjour \" + \$NOM",
        ),
    )

    override fun definedVariables(call: ServiceCall): Set<String> =
        setOfNotNull(call.params[VARIABLE]?.trim()?.takeIf { VariableResolver.NAME_REGEX.matches(it) })

    override fun validate(call: ServiceCall): List<StepCheck> {
        val name = call.params[VARIABLE]?.trim().orEmpty()
        return if (name.isNotEmpty() && !VariableResolver.NAME_REGEX.matches(name)) {
            listOf(StepCheck(nameError(name)))
        } else {
            emptyList()
        }
    }

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val name = params.string(VARIABLE).trim()
        if (!VariableResolver.NAME_REGEX.matches(name)) throw InvalidParameterException(VARIABLE, nameError(name))

        val text = params.string(EXPRESSION)
        val expr = try {
            ExpressionParser.parse(text)
        } catch (e: ExpressionSyntaxException) {
            throw InvalidParameterException(EXPRESSION, e.message ?: "syntaxe invalide")
        }
        val value = evaluator.evaluate(expr, context.variables).display()
        return ServiceResult.Success(output = value, variables = mapOf(name to value))
    }

    private fun nameError(name: String) = "Nom de variable invalide : « $name » (lettres, chiffres et _, sans commencer par un chiffre, sans « \$ »)."

    companion object {
        const val ID = "set"
        const val VARIABLE = "variable"
        const val EXPRESSION = "expression"
    }
}
