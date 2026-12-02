package com.next.app.core.engine

import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.StepTree
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.BlockRunner
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextException
import com.next.app.core.service.NextService
import com.next.app.core.service.PermissionDeniedException
import com.next.app.core.service.ServiceFailureException
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.flow
import java.time.Clock
import javax.inject.Inject

/**
 * Exécute une activity : pour chaque étape, dans l'ordre :
 *  1. retrouve le service dans le [ServiceRegistry] ;
 *  2. vérifie les permissions ;
 *  3. résout les paramètres (valeurs par défaut → substitution des variables → validation du type ;
 *     les paramètres `variableList` et `expression` sont transmis sans substitution) ;
 *  4. appelle `execute` puis, si demandé, stocke la sortie dans `outputVariable`.
 *
 * **Blocs.** Un service qui déclare des `slots` (ex. `loop`) reçoit un [BlockRunner] pour exécuter ses étapes
 * imbriquées avec ce même moteur : les blocs peuvent donc s'imbriquer sans limite technique.
 *
 * **Portée des variables.** Une seule table de variables pour toute l'exécution : globales, puis sorties de chaque
 * étape *au fur et à mesure* (y compris dans les blocs). Les étapes d'un bloc voient donc tout ce qui précède, et ce qui
 * est défini dans un bloc reste visible après lui. Seules les variables locales d'un bloc (index de boucle) sont
 * sauvegardées/restaurées par le service qui les crée.
 *
 * Arrêt à la première erreur. L'annulation de la coroutine collectrice (bouton « Arrêter », fermeture de l'écran)
 * interrompt proprement le service en cours, bloc compris.
 */
class ActivityEngine @Inject constructor(
    private val registry: ServiceRegistry,
    private val permissions: PermissionChecker,
    private val clock: Clock = Clock.systemUTC(),
) {

    /** Permissions manquantes pour lancer [activity] (étapes imbriquées comprises). */
    fun missingPermissions(activity: Activity): List<String> =
        StepTree.allSteps(activity.steps)
            .mapNotNull { registry.find(it.serviceId) }
            .flatMap { it.requiredPermissions }
            .distinct()
            .filterNot(permissions::isGranted)

    fun run(activity: Activity): Flow<ExecutionEvent> = flow {
        val variables = activity.variables.associate { it.name to it.value }.toMutableMap()
        val startedAt = clock.millis() // identifie le run (clé de persistance du service BI)
        emit(ExecutionEvent.Started(StepTree.count(activity.steps)))

        val result = Execution(activity, variables, startedAt) { emit(it) }.runSteps(activity.steps)
        emit(ExecutionEvent.Finished(success = result is Outcome.Completed))
    }

    private sealed interface Outcome {
        data class Completed(val lastOutput: String?) : Outcome
        data class Failed(val error: NextException) : Outcome
    }

    /** État d'une exécution : variables vivantes + émission d'événements. Exécute récursivement les étapes. */
    private inner class Execution(
        private val activity: Activity,
        private val variables: MutableMap<String, String>,
        private val startedAt: Long,
        private val emit: suspend (ExecutionEvent) -> Unit,
    ) {
        suspend fun runSteps(steps: List<ServiceCall>): Outcome {
            var lastOutput: String? = null
            for (step in steps) {
                when (val outcome = runStep(step)) {
                    is Outcome.Completed -> lastOutput = outcome.lastOutput
                    is Outcome.Failed -> return outcome
                }
            }
            return Outcome.Completed(lastOutput)
        }

        private suspend fun runStep(step: ServiceCall): Outcome {
            emit(ExecutionEvent.StepStarted(step.id, step.serviceId))
            val block = BlockRunnerImpl(step)
            return when (val result = executeStep(step, block)) {
                is ServiceResult.Success -> {
                    variables.putAll(result.variables) // service `set` : appliqué seulement ici, donc jamais à moitié
                    val target = step.outputVariable?.takeIf { it.isNotBlank() }
                    if (target != null && result.output != null) variables[target] = result.output
                    emit(ExecutionEvent.StepSucceeded(step.id, result.output))
                    Outcome.Completed(result.output)
                }
                is ServiceResult.Failure -> {
                    // « nested » : la même instance d'erreur a été relancée depuis une étape imbriquée.
                    emit(ExecutionEvent.StepFailed(step.id, result.error, nested = result.error === block.childError))
                    Outcome.Failed(result.error)
                }
            }
        }

        /** Ne lance jamais d'exception (sauf annulation) : toute erreur devient un [ServiceResult.Failure]. */
        private suspend fun executeStep(step: ServiceCall, block: BlockRunnerImpl): ServiceResult = try {
            val service = registry.require(step.serviceId)
            checkPermissions(service)
            val params = ServiceParams(resolveParams(service, step))
            val context = ExecutionContext(
                activityId = activity.id,
                activityName = activity.name,
                variables = variables.toMap(),
                runStartedAtMillis = startedAt,
                block = if (service.slots.isNotEmpty()) block else null,
            )
            service.execute(context, params)
        } catch (e: CancellationException) {
            throw e // l'annulation doit toujours se propager
        } catch (e: NextException) {
            ServiceResult.Failure(e)
        } catch (e: Exception) {
            ServiceResult.Failure(ServiceFailureException(step.serviceId, e))
        }

        private fun checkPermissions(service: NextService) {
            service.requiredPermissions
                .firstOrNull { !permissions.isGranted(it) }
                ?.let { throw PermissionDeniedException(it) }
        }

        private fun resolveParams(service: NextService, step: ServiceCall): Map<String, String> {
            val resolved = LinkedHashMap<String, String>()
            for (spec in service.parameters) {
                val raw = step.params[spec.name]?.takeIf { it.isNotBlank() } ?: spec.defaultValue
                if (raw == null) {
                    if (spec.required) throw InvalidParameterException(spec.name, "valeur obligatoire manquante")
                    continue
                }
                // Listes de noms et (listes d')expressions : transmises telles quelles (le service lit le contexte).
                val value = if (spec.verbatim) raw else VariableResolver.resolve(raw, variables)
                if (!spec.type.accepts(value)) {
                    throw InvalidParameterException(spec.name, "« $value » n'est pas de type ${spec.type.label}")
                }
                if (spec.choices.isNotEmpty() && value !in spec.choices) {
                    throw InvalidParameterException(spec.name, "« $value » n'est pas une valeur autorisée (${spec.choices.joinToString(" · ")})")
                }
                resolved[spec.name] = value
            }
            return resolved
        }

        /** Passerelle donnée à un service « bloc » : exécute ses emplacements avec le même moteur et les mêmes variables. */
        private inner class BlockRunnerImpl(private val step: ServiceCall) : BlockRunner {
            /** Erreur relancée depuis une étape imbriquée (pour marquer l'échec « en cascade »). */
            var childError: NextException? = null

            override fun hasSteps(slot: String): Boolean = step.slots[slot].orEmpty().isNotEmpty()

            override suspend fun runSlot(slot: String): String? = unwrap(runSteps(step.slots[slot].orEmpty()))

            override fun stepCount(slot: String): Int = step.slots[slot].orEmpty().size

            override suspend fun runStep(slot: String, index: Int): String? {
                val child = step.slots[slot].orEmpty().getOrNull(index)
                    ?: throw IndexOutOfBoundsException("Pas d'étape n°$index dans l'emplacement « $slot ».")
                return unwrap(runSteps(listOf(child)))
            }

            /** Sortie d'une exécution imbriquée ; son erreur est relancée (la même instance, pour l'échec « en cascade »). */
            private fun unwrap(outcome: Outcome): String? = when (outcome) {
                is Outcome.Completed -> outcome.lastOutput
                is Outcome.Failed -> {
                    childError = outcome.error
                    throw outcome.error
                }
            }

            override fun variable(name: String): String? = variables[name]

            override fun setVariable(name: String, value: String?) {
                if (value == null) variables.remove(name) else variables[name] = value
            }

            override suspend fun markIteration(number: Int) = emit(ExecutionEvent.IterationStarted(step.id, number))
        }
    }
}