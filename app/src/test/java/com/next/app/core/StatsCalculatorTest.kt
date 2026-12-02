package com.next.app.core

import com.next.app.core.bi.DeltaSpec
import com.next.app.core.bi.Run
import com.next.app.core.bi.StatsCalculator
import com.next.app.core.bi.VariableKind
import com.next.app.core.time.TimestampFormat
import com.next.app.core.time.Timestamps
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Test
import java.time.Instant
import kotlin.math.sqrt

class StatsCalculatorTest {
    private val base = Instant.parse("2026-11-28T10:00:00Z")

    /** Un run par minute ; T_DETECT = T0 + [reactionMs] (en epoch pour mélanger les formats). */
    private fun run(i: Int, reactionMs: Long?, extra: Map<String, String> = emptyMap()): Run {
        val t0 = base.plusSeconds(i * 60L)
        val vars = mutableMapOf("T0" to Timestamps.format(t0))
        if (reactionMs != null) vars["T_DETECT"] = Timestamps.format(t0.plusMillis(reactionMs), TimestampFormat.EPOCH_MILLIS)
        return Run("act", t0.toEpochMilli(), vars + extra)
    }

    private val runs = listOf(
        run(0, 500, mapOf("SCORE" to "10", "WHO" to "a")),
        run(1, 700, mapOf("SCORE" to "20", "WHO" to "b")),
        run(2, 900, mapOf("SCORE" to "30", "WHO" to "a")),
        run(3, null),
    )

    @Test fun `compte et bornes de timestamps, quel que soit l'ordre d'entree`() {
        val stats = StatsCalculator.compute("act", runs.shuffled())
        assertEquals(4, stats.runCount)
        assertEquals(runs.first().timestamp, stats.firstRunAt)
        assertEquals(runs.last().timestamp, stats.lastRunAt)
    }

    @Test fun `delta entre variables min, max, moyenne, mediane, ecart-type et run incomplet ignore`() {
        val delta = StatsCalculator.compute("act", runs, listOf(DeltaSpec("T0", "T_DETECT"))).deltas.single()
        val s = delta.series.summary!!
        assertEquals(3, delta.series.points.size)
        assertEquals(1, delta.skippedRuns)
        assertEquals(500.0, s.min, 0.0)
        assertEquals(900.0, s.max, 0.0)
        assertEquals(700.0, s.avg, 0.0)
        assertEquals(700.0, s.median, 0.0)
        assertEquals(sqrt(80000.0 / 3), s.stdDev, 1e-9)
    }

    @Test fun `ecarts inter-runs`() {
        val intervals = StatsCalculator.compute("act", runs).intervals
        assertEquals(3, intervals.points.size)
        assertEquals(60_000.0, intervals.summary!!.avg, 0.0)
    }

    @Test fun `detection du type de chaque variable`() {
        val kinds = StatsCalculator.compute("act", runs).variables.associate { it.name to it.kind }
        assertEquals(
            mapOf("SCORE" to VariableKind.NUMBER, "T0" to VariableKind.TIMESTAMP, "T_DETECT" to VariableKind.TIMESTAMP, "WHO" to VariableKind.TEXT),
            kinds,
        )
        assertEquals(20.0, StatsCalculator.compute("act", runs).variables.first { it.name == "SCORE" }.series!!.summary!!.avg, 0.0)
    }

    @Test fun `mediane d'un nombre pair de valeurs`() =
        assertEquals(2.5, StatsCalculator.numericStats(listOf(1.0, 2.0, 3.0, 10.0))!!.median, 0.0)

    @Test fun `aucune donnee ne plante`() {
        val stats = StatsCalculator.compute("x", emptyList(), listOf(DeltaSpec("A", "B")))
        assertEquals(0, stats.runCount)
        assertNull(stats.firstRunAt)
        assertNull(stats.intervals.summary)
        assertNotNull(stats.deltas.single())
        assertNull(stats.deltas.single().series.summary)
    }
}
