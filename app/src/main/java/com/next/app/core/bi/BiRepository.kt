package com.next.app.core.bi

/**
 * API de la « Business Intelligence » : persistance des runs **et** calcul des statistiques.
 * L'UI (dashboards) et les services consomment uniquement cette interface : aucun calcul
 * statistique n'est fait ailleurs.
 */
interface BiRepository {
    /**
     * Enregistre (ou **fusionne** avec) le run `(activityId, timestamp)`. Si le run existe déjà
     * (deux appels `BI` dans la même exécution), les nouvelles variables complètent/écrasent les anciennes.
     */
    suspend fun recordRun(activityId: String, timestamp: Long, variables: Map<String, String>)

    /** Runs filtrés, du plus ancien au plus récent. */
    suspend fun listRuns(activityId: String, filters: RunFilters = RunFilters()): List<Run>

    /** Comptage/min/max des timestamps de run, calculé en SQL (sans charger les variables). */
    suspend fun runSummary(activityId: String, filters: RunFilters = RunFilters()): RunSummary

    /**
     * Statistiques complètes : nombre de runs, écarts inter-runs, [deltas] entre variables
     * (ex. `T_DETECT − T0`) et statistiques par variable.
     */
    suspend fun runStats(
        activityId: String,
        filters: RunFilters = RunFilters(),
        deltas: List<DeltaSpec> = emptyList(),
    ): Stats

    suspend fun deleteRun(activityId: String, timestamp: Long)
    suspend fun deleteRuns(activityId: String)

    /** Identifiants des activities qui ont au moins un run. */
    suspend fun activityIds(): List<String>

    /** Tous les runs (sauvegarde). */
    suspend fun exportAll(): List<Run>

    /** Insère/remplace les runs fournis (restauration) ; renvoie leur nombre. */
    suspend fun importAll(runs: List<Run>): Int
}
