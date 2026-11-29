package com.next.app.run

enum class StepStatus { PENDING, RUNNING, DONE, FAILED }

data class StepState(
    val label: String,
    val params: String,
    val status: StepStatus = StepStatus.PENDING,
    val detail: String? = null,
)

/** État de l'exécution en cours (ou de la dernière). Observé par l'écran d'exécution et la notification. */
data class RunState(
    val activityId: String? = null,
    val activityName: String = "",
    val steps: List<StepState> = emptyList(),
    val running: Boolean = false,
    /** Vrai si l'exécution est protégée par le Foreground Service (écran éteint / app en arrière-plan). */
    val inBackground: Boolean = false,
    val message: String? = null,
) {
    /** Texte court pour la notification persistante. */
    fun progressText(): String {
        val index = steps.indexOfFirst { it.status == StepStatus.RUNNING }
        return when {
            index >= 0 -> "Étape ${index + 1}/${steps.size} · ${steps[index].label}"
            running -> "En cours…"
            else -> message ?: "Terminé"
        }
    }
}
