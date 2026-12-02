package com.next.app.services

import com.next.app.core.expr.Expr
import com.next.app.core.expr.ExpressionEvaluator
import com.next.app.core.expr.ExpressionParser
import com.next.app.core.expr.ExpressionSyntaxException
import com.next.app.core.expr.MatchOperator
import com.next.app.core.expr.Value
import com.next.app.core.model.ServiceCall
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.core.service.SlotSpec
import com.next.app.core.service.StepCheck
import java.time.Clock
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `case` : **une branche** d'un [MatchService]. Il n'existe que dans l'emplacement « Cases » d'un `match`
 * (l'éditeur ne le propose pas ailleurs) ; c'est une étape à part entière pour que chaque case ait ses propres
 * paramètres, son bloc, et puisse être réordonné, replié ou déplacé comme n'importe quelle étape.
 *
 * Paramètres :
 *  - `operator` : comment comparer la valeur du `match` (voir [MatchOperator]) ;
 *  - `operands` : valeur(s) de comparaison, **expressions** séparées par des virgules : `5` · `1, 10` · `"a", "b"` ·
 *    `$LIMITE` · `$LIMITE * 2` ; une seule pour `==`, deux pour `between`, autant qu'on veut pour `in`, aucune pour `isEmpty` ;
 *  - `negate` : inverse le résultat du test (ex. `in` + `negate` = « n'est aucune de ces valeurs ») ;
 *  - `breakAfter` : `true` (défaut) s'arrête après ce case, `false` continue d'évaluer les suivants.
 *
 * Sortie (lue par le `match`, affichée dans l'écran d'exécution) : [SKIPPED] (test faux, rien exécuté), [MATCHED]
 * (bloc exécuté, on continue) ou [BREAK] (bloc exécuté, on s'arrête).
 */
@Singleton
class CaseService @Inject constructor(clock: Clock) : NextService {
    private val evaluator = ExpressionEvaluator(clock)

    override val id = ID
    override val displayName = "Case"
    override val description = "Une branche d'un Match : un test sur la valeur comparée et le bloc à exécuter s'il réussit."
    override val standalone = false

    override val parameters = listOf(
        ParamSpec(
            OPERATOR, ParamType.STRING, required = false, defaultValue = MatchOperator.EQUALS.id,
            choices = MatchOperator.IDS,
            description = "== != < <= > >=  ·  between (a, b)  ·  in (a, b, c…)  ·  contains  ·  startsWith  ·  endsWith  ·  matches (regex)  ·  isEmpty  ·  expression (test libre)",
        ),
        ParamSpec(
            OPERANDS, ParamType.STRING, required = false, expressionList = true,
            description = "Valeur(s) de comparaison, séparées par des virgules. Ex. 5  ·  1, 10  ·  \"a\", \"b\"  ·  \$LIMITE  ·  \$A > 3 && \$B < 2 (avec « expression »)",
        ),
        ParamSpec(NEGATE, ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Inverser le test (NOT)"),
        ParamSpec(
            BREAK_AFTER, ParamType.BOOLEAN, required = false, defaultValue = "true",
            description = "true : s'arrêter après ce case (else if) · false : continuer d'évaluer les cases suivants",
        ),
    )

    override val slots = listOf(SlotSpec(BODY, "Alors", "Étapes exécutées si le test réussit."))

    override fun validate(call: ServiceCall): List<StepCheck> {
        val operator = operatorOf(call) ?: return emptyList() // opérateur inconnu : déjà signalé (liste de valeurs)
        val raw = call.params[OPERANDS]?.takeIf { it.isNotBlank() }
        val operands = try {
            raw?.let { ExpressionParser.parseList(it) }.orEmpty()
        } catch (e: ExpressionSyntaxException) {
            return emptyList() // erreur de syntaxe : déjà signalée avec sa position
        }

        val checks = mutableListOf<StepCheck>()
        operator.arityError(operands.size)?.let { checks += StepCheck(it) }

        // Regex littérale : on la compile dès maintenant plutôt qu'au milieu d'une exécution.
        val pattern = (operands.singleOrNull() as? Expr.Lit)?.value?.display()
        if (operator == MatchOperator.MATCHES && pattern != null) {
            try {
                Regex(pattern)
            } catch (e: IllegalArgumentException) {
                checks += StepCheck("Expression régulière invalide : « $pattern ».")
            }
        }
        return checks
    }

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val block = context.block ?: throw ServiceUnavailableException("« case » doit être exécuté comme un bloc.")
        if (MatchService.SUBJECT_VARIABLE !in context.variables) {
            throw ServiceUnavailableException("« case » doit être placé dans l'emplacement « Cases » d'un « match ».")
        }

        val operator = MatchOperator.fromId(params.string(OPERATOR))
            ?: throw InvalidParameterException(OPERATOR, "opérateur inconnu : « ${params.string(OPERATOR)} »")
        val operands = try {
            params.stringOrNull(OPERANDS)?.takeIf { it.isNotBlank() }?.let { ExpressionParser.parseList(it) }.orEmpty()
        } catch (e: ExpressionSyntaxException) {
            throw InvalidParameterException(OPERANDS, e.message ?: "syntaxe invalide")
        }
        operator.arityError(operands.size)?.let { throw InvalidParameterException(OPERANDS, it) }

        var test = operator.predicate(Expr.Var(MatchService.SUBJECT_VARIABLE), operands)
        if (params.boolean(NEGATE)) test = Expr.Unary("!", test)
        val result = evaluator.evaluate(test, context.variables)
        val matched = (result as? Value.Bool)?.value
            ?: throw InvalidParameterException(
                OPERANDS,
                "doit produire vrai ou faux, pas ${result.typeName} (« ${result.display()} ») — ajoutez une comparaison",
            )

        if (!matched) return ServiceResult.Success(output = SKIPPED)
        block.runSlot(BODY)
        return ServiceResult.Success(output = if (params.boolean(BREAK_AFTER)) BREAK else MATCHED)
    }

    companion object {
        const val ID = "case"
        const val OPERATOR = "operator"
        const val OPERANDS = "operands"
        const val NEGATE = "negate"
        const val BREAK_AFTER = "breakAfter"
        const val BODY = "body"

        /** Sorties possibles : le protocole entre un `case` et son `match`. */
        const val SKIPPED = "skipped"
        const val MATCHED = "matched"
        const val BREAK = "break"

        /** Opérateur déclaré par une étape `case` (le défaut `==` si vide), `null` s'il est inconnu. */
        fun operatorOf(call: ServiceCall): MatchOperator? =
            MatchOperator.fromId(call.params[OPERATOR]?.takeIf { it.isNotBlank() } ?: MatchOperator.EQUALS.id)
    }
}