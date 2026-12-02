package com.next.app.core.bi

/** Un run persisté : une exécution d'activity et les variables que `BI` a enregistrées pour elle. */
data class Run(
    val activityId: String,
    /** Instant de démarrage du run, epoch millis UTC (clé primaire avec [activityId]). */
    val timestamp: Long,
    /** Nom de variable (sans `$`) → valeur. */
    val variables: Map<String, String>,
)

/**
 * Filtres appliqués côté BI (SQL) avant tout calcul.
 * @property lastN ne garder que les N runs les plus récents (après application des bornes de temps).
 */
data class RunFilters(
    val fromMillis: Long? = null,
    val toMillis: Long? = null,
    val lastN: Int? = null,
)

/** Delta demandé entre deux variables-timestamps d'un même run : `to − from` (ex. T_DETECT − T0). */
data class DeltaSpec(val fromVariable: String, val toVariable: String) {
    val label: String get() = "$toVariable − $fromVariable"
}

/** Statistiques descriptives (valeurs en ms pour les durées). */
data class NumericStats(
    val count: Int,
    val min: Double,
    val max: Double,
    val avg: Double,
    val median: Double,
    val stdDev: Double,
)

/** Point d'une série : [runTimestamp] identifie le run auquel appartient [value]. */
data class SeriesPoint(val runTimestamp: Long, val value: Double)

/** Série de valeurs + résumé statistique (null si la série est vide). */
data class SeriesStats(val points: List<SeriesPoint>, val summary: NumericStats?)

data class DeltaStats(
    val spec: DeltaSpec,
    val series: SeriesStats,
    /** Runs ignorés car l'une des deux variables est absente ou n'est pas un timestamp. */
    val skippedRuns: Int,
)

enum class VariableKind { NUMBER, TIMESTAMP, TEXT }

data class VariableStats(
    val name: String,
    /** Nombre de runs où la variable est présente. */
    val occurrences: Int,
    val kind: VariableKind,
    val distinctValues: Int,
    /** Renseignés pour [VariableKind.TIMESTAMP] (epoch millis UTC). */
    val earliest: Long? = null,
    val latest: Long? = null,
    /**
     * Renseigné pour [VariableKind.NUMBER] : série ordonnée dans le temps (un point par run
     * dont la variable est un nombre valide, `runTimestamp` → valeur) + résumé statistique.
     */
    val series: SeriesStats? = null,
)

/** Résultat de `BiRepository.runStats`. */
data class Stats(
    val activityId: String,
    val runCount: Int,
    val firstRunAt: Long?,
    val lastRunAt: Long?,
    /** Écarts entre runs consécutifs (ms) : « à quelle cadence l'activity est-elle lancée ? ». */
    val intervals: SeriesStats,
    val deltas: List<DeltaStats>,
    val variables: List<VariableStats>,
)

/** Comptage rapide calculé directement en SQL. */
data class RunSummary(val count: Int, val firstRunAt: Long?, val lastRunAt: Long?)
