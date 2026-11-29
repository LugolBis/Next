package com.next.app.core.bi

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.abs

/** Mise en forme texte des résultats (l'UI n'a qu'à afficher ces chaînes). */
object StatsFormatter {
    private val DISPLAY: DateTimeFormatter =
        DateTimeFormatter.ofPattern("dd/MM/uuuu HH:mm:ss", Locale.FRANCE).withZone(ZoneId.of("Europe/Paris"))

    fun instant(epochMillis: Long?): String =
        epochMillis?.let { DISPLAY.format(Instant.ofEpochMilli(it)) } ?: "—"

    /** `842 ms`, `1,24 s`, `2 min 03 s`, `1 h 05 min`. */
    fun duration(millis: Double): String {
        val sign = if (millis < 0) "−" else ""
        val ms = abs(millis)
        return sign + when {
            ms < 1_000 -> String.format(Locale.FRANCE, "%.0f ms", ms)
            ms < 60_000 -> String.format(Locale.FRANCE, "%.2f s", ms / 1_000)
            ms < 3_600_000 -> String.format(Locale.FRANCE, "%d min %02d s", (ms / 60_000).toLong(), ((ms % 60_000) / 1_000).toLong())
            else -> String.format(Locale.FRANCE, "%d h %02d min", (ms / 3_600_000).toLong(), ((ms % 3_600_000) / 60_000).toLong())
        }
    }

    fun number(value: Double): String = String.format(Locale.FRANCE, "%.2f", value)

    /** Résumé en une ligne, lisible à voix haute (sortie du service `DashBoard`). */
    fun oneLine(stats: Stats): String {
        val parts = mutableListOf("${stats.runCount} run(s)")
        stats.intervals.summary?.let { parts += "intervalle moyen ${duration(it.avg)}" }
        stats.deltas.forEach { d -> d.series.summary?.let { parts += "${d.spec.label} moyen ${duration(it.avg)}" } }
        return parts.joinToString(", ")
    }
}
