package com.next.app.services

import com.next.app.core.engine.VariableResolver
import com.next.app.core.model.ServiceCall
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.BlockRunner
import com.next.app.core.service.NextService
import com.next.app.core.service.NextException
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.core.service.SlotSpec
import com.next.app.core.service.StepCheck
import kotlinx.coroutines.delay
import javax.inject.Inject
import javax.inject.Singleton

/**
 * Service `retry` : répète les étapes de l'emplacement **« Étapes à réessayer »** tant qu'elles échouent
 * et qu'il reste des tentatives.
 *
 * Sémantique :
 *  - `times` : **nombre maximal de tentatives**, l'exécution initiale comprise (min 1, défaut 3).
 *    Exemple : `times = 3` → au plus 3 exécutions du body (1 essai + 2 ré-essais) ;
 *    `times = 1` → une seule exécution, aucun ré-essai.
 *  - Le body est relancé **depuis le début** à chaque tentative ; les variables qu'il a définies lors d'une
 *    tentative échouée conservent leur valeur (comme pour un `loop` interrompu).
 *  - En cas de succès (aucune exception), on sort immédiatement.
 *  - Si la dernière tentative échoue, l'erreur d'origine est relancée telle quelle (l'engine/écran d'exécution
 *    l'affiche comme pour n'importe quel service).
 *
 * Variables : tout ce qui est visible avant l'étape l'est dedans ; ce que le body définit reste visible après.
 * Seule exception, `attemptVariable` : n° de tentative (1, 2, …) **local au service**, qui masque puis restaure
 * une variable de même nom.
 *
 * Sortie : le nombre de tentatives réellement effectuées (utile pour logguer ou vérifier qu'un retry a eu lieu).
 *
 * Reprise manuelle : seule l'erreur de la **dernière** tentative est proposée à la reprise (voir
 * [BlockRunner.setHandlesChildErrors]). Si l'utilisateur relance l'étape et qu'elle réussit, le body se poursuit
 * normalement dans cette même tentative ; une nouvelle erreur reste définitive (il n'y a plus de tentative).
 *
 * Une pause (au moins 1 ms) sépare les tentatives, pour les mêmes raisons que dans `loop` : éviter de figer le
 * thread principal et laisser la coroutine céder / être annulée.
 */
@Singleton
class RetryService @Inject constructor() : NextService {
    override val id = ID
    override val displayName = "Retry"
    override val description = "Exécute des étapes et les réessaie jusqu'à N tentatives en cas d'erreur."

    override val slots = listOf(
        SlotSpec(
            BODY,
            "Étapes à réessayer",
            "Étapes exécutées à chaque tentative ; la première erreur déclenche une nouvelle tentative tant qu'il en reste.",
        ),
    )

    override val parameters = listOf(
        ParamSpec(
            "times",
            ParamType.INT,
            required = true,
            defaultValue = "3",
            description = "Nombre maximal de tentatives (l'exécution initiale comprise), au moins 1.",
        ),
        ParamSpec(
            "attemptVariable",
            ParamType.STRING,
            required = false,
            description = "Variable recevant le n° de tentative (1, 2…), locale au service. Ex. ESSAI",
        ),
        ParamSpec(
            "delayMillis",
            ParamType.INT,
            required = false,
            defaultValue = "0",
            description = "Délai entre deux tentatives (ms). 0 = pause minimale (1 ms) juste pour céder au scheduler.",
        ),
    )

    override fun validate(call: ServiceCall): List<StepCheck> {
        val checks = mutableListOf<StepCheck>()
        val attemptVar = call.params["attemptVariable"]?.trim().orEmpty()
        if (attemptVar.isNotEmpty() && !VariableResolver.NAME_REGEX.matches(attemptVar)) {
            checks += StepCheck("Nom de variable de tentative invalide : « $attemptVar ».")
        }
        if (call.slots[BODY].orEmpty().isEmpty()) {
            checks += StepCheck("Aucune étape à réessayer.", warning = true)
        }
        val times = call.params["times"]?.trim()?.toIntOrNull()
        if (times != null && times < 1) {
            checks += StepCheck("« times » doit être au moins 1.")
        }
        val delayMs = call.params["delayMillis"]?.trim()?.toIntOrNull()
        if (delayMs != null && delayMs < 0) {
            checks += StepCheck("« delayMillis » ne peut pas être négatif.")
        }
        return checks
    }

    override fun scopedVariables(call: ServiceCall): Set<String> =
        setOfNotNull(call.params["attemptVariable"]?.trim()?.takeIf { it.isNotEmpty() })

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val block = context.block
            ?: throw ServiceUnavailableException("« retry » doit être exécuté comme un bloc.")

        val times = params.intOrNull("times")
            ?: throw InvalidParameterException("times", "valeur manquante")
        if (times < 1) throw InvalidParameterException("times", "doit être au moins 1")

        val delayMillis = (params.intOrNull("delayMillis") ?: 0).coerceAtLeast(0)
        val pauseMs = maxOf(delayMillis.toLong(), RETRY_MIN_PAUSE_MS)

        val attemptVariable = params.stringOrNull("attemptVariable")?.trim()?.takeIf { it.isNotEmpty() }
        val previousAttempt = attemptVariable?.let { block.variable(it) } // masquée pendant l'exécution, restaurée ensuite

        var attempt = 0
        try {
            while (true) {
                attempt++
                attemptVariable?.let { block.setVariable(it, attempt.toString()) }
                block.markIteration(attempt)
                // Tant qu'il reste une tentative, c'est ce service qui traite l'erreur : on ne la propose pas à la reprise.
                // À la dernière tentative l'erreur est définitive, l'utilisateur peut relancer l'étape en échec.
                block.setHandlesChildErrors(attempt < times)

                try {
                    block.runSlot(BODY)
                    return ServiceResult.Success(output = attempt.toString())
                } catch (e: NextException) {
                    // Échec : on retente tant qu'il reste une tentative disponible.
                    if (attempt >= times) throw e
                    delay(pauseMs)
                }
            }
        } finally {
            attemptVariable?.let { block.setVariable(it, previousAttempt) }
        }
    }

    companion object {
        const val ID = "retry"
        const val BODY = "body"
        private const val RETRY_MIN_PAUSE_MS = 1L
    }
}