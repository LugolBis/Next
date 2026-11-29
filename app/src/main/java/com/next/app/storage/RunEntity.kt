package com.next.app.storage

import androidx.room.ColumnInfo
import androidx.room.Entity

/**
 * Table `runs` : une ligne par exécution d'activity enregistrée par le service BI.
 * Clé primaire composite `(id_activity, timestamp)`.
 */
@Entity(tableName = "runs", primaryKeys = ["id_activity", "timestamp"])
data class RunEntity(
    @ColumnInfo(name = "id_activity") val idActivity: String,
    /** Instant de démarrage du run, epoch millis UTC. */
    @ColumnInfo(name = "timestamp") val timestamp: Long,
    /** Mapping `nom → valeur` des variables stockées, en JSON compact : `{"T0":"…","T_DETECT":"…"}`. */
    @ColumnInfo(name = "variables_json") val variablesJson: String,
)

/** Ligne de résultat de l'agrégat SQL de [RunDao.summary]. */
data class RunSummaryRow(
    val count: Int,
    val firstTimestamp: Long?,
    val lastTimestamp: Long?,
)
