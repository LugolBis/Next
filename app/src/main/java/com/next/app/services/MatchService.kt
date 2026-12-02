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
 * Service `match` : le `case … esac` de Next, utilisable à la place d'un `if / else if / else`.
 *
 * Le bloc évalue **une fois** son `subject` (une variable ou une expression : `$ETAT`, `lower($REPONSE)`, `$A + $B`),
 * puis parcourt **dans l'ordre** les étapes `case` de l'emplacement « Cases ». Chaque [CaseService] teste la valeur avec
 * l'opérateur de son choix (voir [MatchOperator] : `==`, `between`, `in`, `contains`, `matches`, expression libre…) et, si
 * le test réussit, exécute son propre bloc « Alors ».
 *
 * **Break ou suite — par case.** Le paramètre `breakAfter` du `case` décide de ce qui suit l'exécution de son bloc :
 *  - `true` (défaut) : on **s'arrête** (c'est le `;;` de Bash, le « else if ») ;
 *  - `false` : on **continue d'évaluer** les `case` suivants, qui s'exécutent s'ils correspondent aussi (le `;;&` de Bash).
 * Un `case` dont le test échoue n'exécute rien et ne coupe jamais la suite.
 *
 * **Sinon.** L'emplacement « Sinon » est exécuté si **aucun** case n'a correspondu (le « else »).
 *
 * Variable locale : `$MATCH` contient la valeur comparée, visible dans tous les emplacements (cases, corps, sinon) ;
 * elle masque puis restaure une variable globale homonyme, comme l'index d'une boucle (les `match` s'imbriquent donc).
 *
 * Sortie : les numéros (à partir de 1) des cases exécutés, séparés par des virgules (`2`, `1,3`), `default` si « Sinon »
 * a été exécuté, `none` si rien ne s'est exécuté.
 */
@Singleton
class MatchService @Inject constructor(clock: Clock) : NextService {
    private val evaluator = ExpressionEvaluator(clock)

    override val id = ID
    override val displayName = "Match"
    override val description = "Compare une valeur à une suite de cases (égal, intervalle, liste, texte, regex, expression…) : if / else if / else."

    override val parameters = listOf(
        ParamSpec(
            SUBJECT, ParamType.STRING, required = false, expression = true,
            description = "Valeur à comparer, évaluée une fois (variable ou expression). Ex. \$ETAT  ·  lower(\$REPONSE). Inutile si les cases utilisent « expression ». Disponible ensuite dans \$$SUBJECT_VARIABLE.",
        ),
    )

    override val slots = listOf(
        SlotSpec(
            CASES, "Cases",
            "Évalués dans l'ordre. « break » (défaut) arrête au premier qui correspond ; sinon la suite est évaluée aussi.",
            accepts = setOf(CaseService.ID),
        ),
        SlotSpec(DEFAULT, "Sinon", "Exécuté si aucun case ne correspond."),
    )

    override fun scopedVariables(call: ServiceCall): Set<String> = setOf(SUBJECT_VARIABLE)

    override fun validate(call: ServiceCall): List<StepCheck> {
        val checks = mutableListOf<StepCheck>()
        val cases = call.slots[CASES].orEmpty()
        if (cases.isEmpty()) checks += StepCheck("Le match ne contient aucun case.", warning = true)

        cases.forEachIndexed { index, child ->
            if (child.serviceId != CaseService.ID) {
                checks += StepCheck("« Cases » ne peut contenir que des steps « Case » (n°${index + 1} : « ${child.serviceId} »).")
            }
        }

        val needsSubject = cases.any { it.serviceId == CaseService.ID && CaseService.operatorOf(it)?.usesSubject != false }
        if (needsSubject && call.params[SUBJECT].isNullOrBlank()) {
            checks += StepCheck("Aucune valeur à comparer : renseignez « $SUBJECT » (ou utilisez l'opérateur « ${MatchOperator.EXPRESSION.id} » dans les cases).")
        }
        return checks
    }

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val block = context.block ?: throw ServiceUnavailableException("« match » doit être exécuté comme un bloc.")

        val subject = params.stringOrNull(SUBJECT)?.takeIf { it.isNotBlank() }?.let { text ->
            val expr = try {
                ExpressionParser.parse(text)
            } catch (e: ExpressionSyntaxException) {
                throw InvalidParameterException(SUBJECT, e.message ?: "syntaxe invalide")
            }
            evaluator.evaluate(expr, context.variables).display()
        }.orEmpty()

        val previous = block.variable(SUBJECT_VARIABLE) // masquée pendant le match, restaurée ensuite
        block.setVariable(SUBJECT_VARIABLE, subject)
        val executed = mutableListOf<Int>()
        var ranDefault = false
        try {
            for (index in 0 until block.stepCount(CASES)) {
                when (val outcome = block.runStep(CASES, index)) {
                    CaseService.SKIPPED -> Unit
                    CaseService.MATCHED -> executed += index + 1
                    CaseService.BREAK -> {
                        executed += index + 1
                        break
                    }
                    else -> throw InvalidParameterException(
                        CASES,
                        "ne peut contenir que des steps « Case » (l'étape n°${index + 1} a renvoyé ${outcome?.let { "« $it »" } ?: "rien"})",
                    )
                }
            }
            if (executed.isEmpty() && block.hasSteps(DEFAULT)) {
                block.runSlot(DEFAULT)
                ranDefault = true
            }
        } finally {
            block.setVariable(SUBJECT_VARIABLE, previous)
        }
        return ServiceResult.Success(
            output = when {
                executed.isNotEmpty() -> executed.joinToString(",")
                ranDefault -> "default"
                else -> "none"
            },
        )
    }

    companion object {
        const val ID = "match"
        const val SUBJECT = "subject"
        const val CASES = "cases"
        const val DEFAULT = "default"

        /** Variable locale qui porte la valeur comparée (lue par les [CaseService] et par leurs corps). */
        const val SUBJECT_VARIABLE = "MATCH"
    }
}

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
