package com.next.app.core

import com.next.app.core.bi.DashboardEvaluator
import com.next.app.core.bi.DashboardValidator
import com.next.app.core.bi.Run
import com.next.app.core.model.ChartKind
import com.next.app.core.model.Dashboard
import com.next.app.core.model.DashboardFilters
import com.next.app.core.model.Widget
import com.next.app.core.model.WidgetType
import com.next.app.core.time.Timestamps
import com.next.app.testutil.InMemoryBiRepository
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

class DashboardEvaluatorTest {
    private val now = Instant.parse("2026-11-28T12:00:00Z")
    private val clock = Clock.fixed(now, ZoneOffset.UTC)

    private suspend fun repoWithRuns(vararg reactionMs: Long): InMemoryBiRepository {
        val repo = InMemoryBiRepository()
        reactionMs.forEachIndexed { i, ms ->
            val t0 = now.minusSeconds(3600L * (reactionMs.size - i))
            repo.recordRun("act", t0.toEpochMilli(), mapOf("T0" to Timestamps.format(t0), "T_DETECT" to Timestamps.format(t0.plusMillis(ms)), "SCORE" to (i * 10).toString()))
        }
        return repo
    }

    private val dashboard = Dashboard(
        name = "Réaction", activityId = "act",
        widgets = listOf(
            Widget(type = WidgetType.SUMMARY),
            Widget(type = WidgetType.INTERVALS, chart = ChartKind.LINE),
            Widget(type = WidgetType.DELTA, title = "Temps de réaction", fromVariable = "T0", toVariable = "T_DETECT", chart = ChartKind.BARS),
            Widget(type = WidgetType.VARIABLE, variable = "SCORE"),
            Widget(type = WidgetType.VARIABLE, variable = "ABSENT"),
            Widget(type = WidgetType.DELTA), // incomplet
        ),
    )

    @Test fun `chaque widget est calcule et mis en forme cote BI`() = runTest {
        val result = DashboardEvaluator(repoWithRuns(500, 700, 900), clock).evaluate(dashboard)

        assertEquals(3, result.runCount)
        assertEquals(6, result.widgets.size)
        val reaction = result.widgets[2]
        assertEquals("700 ms", reaction.metrics.first { it.label == "Moyenne" }.value)
        assertEquals(3, reaction.chart!!.points.size)
        assertEquals("500 ms", reaction.chart!!.minLabel)
        assertEquals("10,00", result.widgets[3].metrics.first { it.label == "Moyenne" }.value)
        assertTrue(result.widgets[4].note!!.contains("Aucune valeur"))
        assertTrue(result.widgets[5].note!!.contains("incomplet"))
    }

    @Test fun `les filtres N derniers runs et depuis N jours sont appliques`() = runTest {
        val repo = repoWithRuns(100, 200, 300, 400) // runs à -4h, -3h, -2h, -1h
        val last2 = DashboardEvaluator(repo, clock).evaluate(dashboard.copy(filters = DashboardFilters(lastRuns = 2)))
        assertEquals(2, last2.runCount)
        val within24h = DashboardEvaluator(repo, clock).evaluate(dashboard.copy(filters = DashboardFilters(sinceDays = 1)))
        assertEquals(4, within24h.runCount) // tous dans les dernières 24 h
        val old = Run("act", now.minusSeconds(10 * 86_400L).toEpochMilli(), mapOf("T0" to "x"))
        repo.recordRun(old.activityId, old.timestamp, old.variables)
        assertEquals(5, DashboardEvaluator(repo, clock).evaluate(dashboard).runCount)
        assertEquals(4, DashboardEvaluator(repo, clock).evaluate(dashboard.copy(filters = DashboardFilters(sinceDays = 1))).runCount)
    }

    @Test fun `sans run, le resume texte est vide de mesures et rien ne plante`() = runTest {
        val result = DashboardEvaluator(InMemoryBiRepository(), clock).evaluate(dashboard)
        assertEquals(0, result.runCount)
        assertNull(result.widgets[2].chart)
    }

    @Test fun `le resume texte est exploitable par un autre service`() = runTest {
        val result = DashboardEvaluator(repoWithRuns(500, 700, 900), clock).evaluate(dashboard)
        assertTrue(result.summaryText.contains("Temps de réaction: Mesures 3, Moyenne 700 ms"))
    }

    @Test fun `validation d'un dashboard`() {
        assertTrue(DashboardValidator.validate(dashboard.copy(widgets = dashboard.widgets.take(4)), setOf("act")).isEmpty())
        val issues = DashboardValidator.validate(
            Dashboard(name = "", activityId = "zzz", filters = DashboardFilters(lastRuns = 0), widgets = listOf(Widget(type = WidgetType.DELTA), Widget(type = WidgetType.VARIABLE))),
            setOf("act"),
        )
        assertEquals(5, issues.size)
    }
}
