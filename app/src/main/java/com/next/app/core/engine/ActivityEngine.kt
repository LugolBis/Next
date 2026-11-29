package com.next.app.core.engine

import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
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
 *     les paramètres `variableList` sont transmis sans substitution) ;
 *  4. appelle `execute` puis, si demandé, stocke la sortie dans `outputVariable`.
 *
 * Arrêt à la première erreur. L'annulation de la coroutine collectrice (bouton « Arrêter »,
 * fermeture de l'écran) interrompt proprement le service en cours.
 */
class ActivityEngine @Inject constructor(
    private val registry: ServiceRegistry,
    private val permissions: PermissionChecker,
    private val clock: Clock = Clock.systemUTC(),
) {

    /** Permissions manquantes pour lancer [activity] (à demander à l'utilisateur avant `run`). */
    fun missingPermissions(activity: Activity): List<String> =
        activity.steps
            .mapNotNull { registry.find(it.serviceId) }
            .flatMap { it.requiredPermissions }
            .distinct()
            .filterNot(permissions::isGranted)

    fun run(activity: Activity): Flow<ExecutionEvent> = flow {
        // Variables d'exécution : initialisées avec les globales, enrichies par les sorties de services.
        val variables = activity.variables.associate { it.name to it.value }.toMutableMap()
        val startedAt = clock.millis() // identifie le run (clé de persistance du service BI)
        emit(ExecutionEvent.Started(activity.steps.size))

        for ((index, step) in activity.steps.withIndex()) {
            emit(ExecutionEvent.StepStarted(index, step.serviceId))
            when (val result = executeStep(activity, step, variables, startedAt)) {
                is ServiceResult.Success -> {
                    val target = step.outputVariable?.takeIf { it.isNotBlank() }
                    if (target != null && result.output != null) variables[target] = result.output
                    emit(ExecutionEvent.StepSucceeded(index, result.output))
                }
                is ServiceResult.Failure -> {
                    emit(ExecutionEvent.StepFailed(index, result.error))
                    emit(ExecutionEvent.Finished(success = false))
                    return@flow
                }
            }
        }
        emit(ExecutionEvent.Finished(success = true))
    }

    /** Ne lance jamais d'exception (sauf annulation) : toute erreur devient un [ServiceResult.Failure]. */
    private suspend fun executeStep(
        activity: Activity,
        step: ServiceCall,
        variables: Map<String, String>,
        startedAt: Long,
    ): ServiceResult = try {
        val service = registry.require(step.serviceId)
        checkPermissions(service)
        val params = ServiceParams(resolveParams(service, step, variables))
        service.execute(ExecutionContext(activity.id, activity.name, variables.toMap(), startedAt), params)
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

    private fun resolveParams(
        service: NextService,
        step: ServiceCall,
        variables: Map<String, String>,
    ): Map<String, String> {
        val resolved = LinkedHashMap<String, String>()
        for (spec in service.parameters) {
            val raw = step.params[spec.name]?.takeIf { it.isNotBlank() } ?: spec.defaultValue
            if (raw == null) {
                if (spec.required) throw InvalidParameterException(spec.name, "valeur obligatoire manquante")
                continue
            }
            // Liste de noms de variables : transmise telle quelle (le service lit le contexte).
            val value = if (spec.variableList) raw else VariableResolver.resolve(raw, variables)
            if (!spec.type.accepts(value)) {
                throw InvalidParameterException(spec.name, "« $value » n'est pas de type ${spec.type.label}")
            }
            resolved[spec.name] = value
        }
        return resolved
    }
}
