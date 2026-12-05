package com.next.app.core.engine

import com.next.app.core.model.ServiceCall
import com.next.app.core.service.NextException

/** Une étape vient d'échouer et rien ne va l'absorber : [step] a levé [error]. */
data class StepFailure(val step: ServiceCall, val error: NextException)

/** Ce que l'appelant décide après un échec définitif. */
enum class FailureDecision {
    /** Relancer le service de l'étape en échec, au même endroit, puis poursuivre l'activity. */
    RESUME,

    /** Renoncer : l'échec remonte comme d'habitude (blocs parents en échec, l'activity s'arrête). */
    STOP,
}

/**
 * Appelé par [ActivityEngine.run] **au moment même** d'un échec définitif, avant que l'erreur ne remonte dans les blocs.
 *
 * C'est ce qui rend la reprise fiable en toutes circonstances : une boucle, un `retry` ou un `match` en cours gardent
 * leur état (n° d'itération, tentative, variables locales…) puisque leur coroutine est simplement suspendue pendant
 * que [onFailure] attend. Reprendre = relancer le service de l'étape, sans rien reconstruire.
 *
 * L'implémentation peut suspendre aussi longtemps qu'il faut (typiquement jusqu'au clic de l'utilisateur) ; elle doit
 * rester annulable. Sans gestionnaire, le moteur s'arrête à la première erreur, comme avant.
 */
fun interface FailureHandler {
    suspend fun onFailure(failure: StepFailure): FailureDecision
}
