package com.next.app.core.engine

import com.next.app.core.service.NextException

/** Événements émis par [ActivityEngine.run] : l'UI n'a qu'à les observer. */
sealed interface ExecutionEvent {
    data class Started(val totalSteps: Int) : ExecutionEvent
    data class StepStarted(val index: Int, val serviceId: String) : ExecutionEvent
    data class StepSucceeded(val index: Int, val output: String?) : ExecutionEvent
    data class StepFailed(val index: Int, val error: NextException) : ExecutionEvent
    data class Finished(val success: Boolean) : ExecutionEvent
}
