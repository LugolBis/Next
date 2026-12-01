package com.next.app.run

enum class StepStatus { PENDING, RUNNING, DONE, FAILED }

enum class RowKind {
    /** Une étape. */
    STEP,
    /** En-tête d'un emplacement de bloc (« Répéter », « Arrêter quand »). */
    SLOT,
}

/**
 * Ligne de l'écran d'exécution. Les étapes d'un bloc sont **aplaties** avec leur [depth] (indentation) :
 * un bloc est suivi de ses en-têtes d'emplacements et de leurs étapes.
 */
data class StepState(
    val id: String,
    val label: String,
    val params: String = "",
    val depth: Int = 0,
    val kind: RowKind = RowKind.STEP,
    /** Numéro hiérarchique (`2`, `2.1`…). */
    val number: String = "",
    val status: StepStatus = StepStatus.PENDING,
    val detail: String? = null,
    /** Pour un bloc répétitif : itération en cours (1, 2, …). */
    val iteration: Int? = null,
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
    /** Texte court pour la notification persistante : la chaîne d'étapes en cours, ex. « Loop #3 › Listener ». */
    fun progressText(): String {
        val active = steps.filter { it.kind == RowKind.STEP && it.status == StepStatus.RUNNING }
        return when {
            active.isNotEmpty() -> active.joinToString(" › ") { it.label + (it.iteration?.let { n -> " #$n" } ?: "") }
            running -> "En cours…"
            else -> message ?: "Terminé"
        }
    }
}