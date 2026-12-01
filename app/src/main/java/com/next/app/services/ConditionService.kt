package com.next.app.services

import com.next.app.core.expr.ExpressionEvaluator
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.expr.Value
import com.next.app.core.service.ConditionNotMetException
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import java.time.Clock
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `condition` : évalue une expression booléenne et renvoie `true` ou `false` en sortie.
 * Typiquement placé dans l'emplacement « Arrêter quand » d'un `loop`, mais utilisable partout
 * (sortie nommée → `$OK`, `failIfFalse` pour interrompre l'activity).
 *
 * L'expression n'est **jamais substituée textuellement** : les `$NOM` sont liés aux variables au moment de
 * l'évaluation, avec leur type (nombre, booléen, texte). Casts, arithmétique, comparaisons, fonctions : voir
 * `core/expr/ExpressionHelp.kt`. Exemples : `$I >= 5`, `time($T1) - time($T0) < 1000`, `now() - time($T0) > seconds(10)`.
 */
@Singleton
class ConditionService @Inject constructor(clock: Clock) : NextService {
    private val evaluator = ExpressionEvaluator(clock)

    override val id = ID
    override val displayName = "Condition"
    override val description = "Évalue une expression (comparaisons, calculs, casts) et renvoie true ou false."
    override val parameters = listOf(
        ParamSpec(
            EXPRESSION, ParamType.STRING, expression = true,
            description = "Expression booléenne. Ex. \$I >= 5  ·  \$NOM == \"Alice\"  ·  time(\$T1) - time(\$T0) < 1000",
        ),
        ParamSpec("failIfFalse", ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Interrompre l'activity si la condition est fausse"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val text = params.string(EXPRESSION)
        val expr = try {
            ExpressionParser.parse(text)
        } catch (e: ExpressionSyntaxException) {
            throw InvalidParameterException(EXPRESSION, e.message ?: "syntaxe invalide")
        }
        val value = evaluator.evaluate(expr, context.variables)
        val result = (value as? Value.Bool)?.value
            ?: throw InvalidParameterException(
                EXPRESSION,
                "doit produire vrai ou faux, pas ${value.typeName} (« ${value.display()} ») — ajoutez une comparaison",
            )
        if (!result && params.boolean("failIfFalse")) throw ConditionNotMetException(text)
        return ServiceResult.Success(output = result.toString())
    }

    companion object {
        const val ID = "condition"
        const val EXPRESSION = "expression"
    }
}
