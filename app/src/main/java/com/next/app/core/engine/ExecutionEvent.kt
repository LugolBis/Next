package com.next.app.core.engine

import com.next.app.core.service.NextException

/**
 * Événements émis par [ActivityEngine.run] : l'UI n'a qu'à les observer. Une étape est identifiée par son
 * `id` (et non son rang) : avec les blocs, une même étape peut s'exécuter plusieurs fois (boucle).
 */
sealed interface ExecutionEvent {
    /** @param totalSteps nombre d'étapes définies, blocs et étapes imbriquées compris. */
    data class Started(val totalSteps: Int) : ExecutionEvent
    data class StepStarted(val stepId: String, val serviceId: String) : ExecutionEvent
    data class StepSucceeded(val stepId: String, val output: String?) : ExecutionEvent

    /** @param nested vrai si l'échec vient d'une étape imbriquée (le bloc parent « échoue » en cascade). */
    data class StepFailed(val stepId: String, val error: NextException, val nested: Boolean = false) : ExecutionEvent

    /** Une itération [iteration] (1, 2, …) du bloc [stepId] commence : ses étapes imbriquées repartent « en attente ». */
    data class IterationStarted(val stepId: String, val iteration: Int) : ExecutionEvent
    data class Finished(val success: Boolean) : ExecutionEvent
}