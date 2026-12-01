package com.next.app.services

import com.next.app.core.engine.VariableResolver
import com.next.app.core.model.ServiceCall
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceTimeoutException
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.core.service.SlotSpec
import com.next.app.core.service.StepCheck
import kotlinx.coroutines.delay
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `loop` : répète les étapes de l'emplacement **« Répéter »**. Les boucles peuvent s'imbriquer.
 *
 * Arrêt de la boucle (le premier qui survient) :
 *  - `times` : nombre d'itérations ;
 *  - l'emplacement **« Arrêter quand »** : on y place une étape (typiquement `condition`) ; la **sortie de la dernière
 *    étape** doit valoir `true` pour arrêter. Évalué **après** chaque itération (do-while) ou **avant** (`checkFirst`) ;
 *  - `maxIterations` : garde-fou, **uniquement sans `times`** — atteint, la boucle échoue (elle ne s'arrête pas en silence).
 *
 * Variables : tout ce qui est visible avant la boucle l'est dedans ; ce que les étapes y définissent (leur variable de
 * sortie) reste visible **après**. Seule exception, `indexVariable` : numéro d'itération (1, 2, …) **local à la boucle**,
 * qui masque puis restaure une variable de même nom (des boucles imbriquées peuvent donc réutiliser `I` sans conflit).
 *
 * Sortie : le nombre d'itérations effectuées.
 *
 * Une pause de 1 ms sépare les itérations : l'exécution se fait sur le thread principal, une boucle sans aucune
 * attente (ex. une simple condition) le figerait.
 */
@Singleton
class LoopService @Inject constructor() : NextService {
    override val id = ID
    override val displayName = "Loop"
    override val description = "Répète des étapes N fois et/ou jusqu'à ce qu'une condition soit vraie."

    override val slots = listOf(
        SlotSpec(BODY, "Répéter", "Étapes exécutées à chaque itération."),
        SlotSpec(STOP_WHEN, "Arrêter quand", "Étapes évaluées pour décider d'arrêter ; la sortie de la dernière (ex. Condition) doit valoir true."),
    )

    override val parameters = listOf(
        ParamSpec("times", ParamType.INT, required = false, description = "Nombre d'itérations (vide : jusqu'à la condition d'arrêt)"),
        ParamSpec("indexVariable", ParamType.STRING, required = false, description = "Variable recevant le n° d'itération (1, 2…), locale à la boucle. Ex. I"),
        ParamSpec("checkFirst", ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Évaluer la condition d'arrêt avant chaque itération (while) au lieu d'après (do-while)"),
        ParamSpec("maxIterations", ParamType.INT, required = false, defaultValue = "1000", description = "Garde-fou sans « times » : au-delà, la boucle échoue"),
    )

    override fun validate(call: ServiceCall): List<StepCheck> {
        val checks = mutableListOf<StepCheck>()
        val index = call.params["indexVariable"]?.trim().orEmpty()
        if (index.isNotEmpty() && !VariableResolver.NAME_REGEX.matches(index)) {
            checks += StepCheck("Nom de variable d'index invalide : « $index ».")
        }
        if (call.slots[BODY].orEmpty().isEmpty()) {
            checks += StepCheck("La boucle ne contient aucune étape à répéter.", warning = true)
        }
        if (call.params["times"].isNullOrBlank() && call.slots[STOP_WHEN].orEmpty().isEmpty()) {
            checks += StepCheck(
                "Sans « times » ni condition d'arrêt, la boucle échouera après maxIterations itérations.",
                warning = true,
            )
        }
        return checks
    }

    override fun scopedVariables(call: ServiceCall): Set<String> =
        setOfNotNull(call.params["indexVariable"]?.trim()?.takeIf { it.isNotEmpty() })

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val block = context.block ?: throw ServiceUnavailableException("« loop » doit être exécuté comme un bloc.")
        val times = params.intOrNull("times")
        val maxIterations = params.int("maxIterations")
        val checkFirst = params.boolean("checkFirst")
        val indexVariable = params.stringOrNull("indexVariable")?.trim()?.takeIf { it.isNotEmpty() }
        if (times != null && times < 0) throw InvalidParameterException("times", "doit être positif ou nul")
        if (maxIterations <= 0) throw InvalidParameterException("maxIterations", "doit être strictement positif")

        val hasStopCondition = block.hasSteps(STOP_WHEN)
        val previousIndex = indexVariable?.let { block.variable(it) } // masquée pendant la boucle, restaurée ensuite
        var iterations = 0

        suspend fun shouldStop(): Boolean {
            val output = block.runSlot(STOP_WHEN)?.trim()
            return when {
                output.equals("true", ignoreCase = true) -> true
                output.equals("false", ignoreCase = true) -> false
                else -> throw InvalidParameterException(
                    STOP_WHEN,
                    "la dernière étape doit renvoyer true ou false (reçu : ${output?.let { "« $it »" } ?: "rien"}) — placez-y une Condition",
                )
            }
        }

        try {
            while (true) {
                if (times != null && iterations >= times) break
                if (times == null && iterations >= maxIterations) {
                    throw ServiceTimeoutException(
                        "La boucle a atteint maxIterations ($maxIterations) sans que la condition d'arrêt soit vraie.",
                    )
                }
                if (checkFirst && hasStopCondition) {
                    indexVariable?.let { block.setVariable(it, (iterations + 1).toString()) }
                    if (shouldStop()) break
                }

                iterations++
                indexVariable?.let { block.setVariable(it, iterations.toString()) }
                block.markIteration(iterations)
                block.runSlot(BODY)

                if (!checkFirst && hasStopCondition && shouldStop()) break
                delay(ITERATION_PAUSE_MS)
            }
        } finally {
            indexVariable?.let { block.setVariable(it, previousIndex) }
        }
        return ServiceResult.Success(output = iterations.toString())
    }

    companion object {
        const val ID = "loop"
        const val BODY = "body"
        const val STOP_WHEN = "stopWhen"
        private const val ITERATION_PAUSE_MS = 1L
    }
}
