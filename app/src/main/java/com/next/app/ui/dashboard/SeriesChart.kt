package com.next.app.ui.dashboard

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.next.app.core.bi.ChartData
import com.next.app.core.model.ChartKind

/**
 * Trace une série. **Aucun calcul statistique** : bornes (min/max) et libellés d'axe viennent de la BI ;
 * ici on ne fait que convertir des valeurs en pixels.
 */
@Composable
fun SeriesChart(chart: ChartData, modifier: Modifier = Modifier) {
    val lineColor = MaterialTheme.colorScheme.primary
    val gridColor = MaterialTheme.colorScheme.outlineVariant
    Column(modifier, verticalArrangement = Arrangement.spacedBy(2.dp)) {
        Text(chart.maxLabel, style = MaterialTheme.typography.labelSmall)
        Canvas(Modifier.fillMaxWidth().height(140.dp)) {
            val n = chart.points.size
            if (n == 0) return@Canvas
            val range = if (chart.max > chart.min) chart.max - chart.min else 1.0
            fun yOf(value: Double): Float = size.height - (((value - chart.min) / range) * size.height).toFloat()

            drawLine(gridColor, Offset(0f, 0f), Offset(size.width, 0f))
            drawLine(gridColor, Offset(0f, size.height), Offset(size.width, size.height))

            when (chart.kind) {
                ChartKind.LINE -> {
                    val stepX = if (n > 1) size.width / (n - 1) else 0f
                    val path = Path()
                    chart.points.forEachIndexed { i, p ->
                        val x = i * stepX
                        if (i == 0) path.moveTo(x, yOf(p.value)) else path.lineTo(x, yOf(p.value))
                    }
                    drawPath(path, lineColor, style = Stroke(width = 3.dp.toPx(), cap = StrokeCap.Round))
                    chart.points.forEachIndexed { i, p -> drawCircle(lineColor, radius = 4.dp.toPx(), center = Offset(i * stepX, yOf(p.value))) }
                }
                ChartKind.BARS -> {
                    val slot = size.width / n
                    val barWidth = slot * 0.7f
                    val minBar = 4.dp.toPx() // la plus petite barre reste visible
                    chart.points.forEachIndexed { i, p ->
                        val top = minOf(yOf(p.value), size.height - minBar)
                        val x = i * slot + (slot - barWidth) / 2
                        drawRect(lineColor, topLeft = Offset(x, top), size = Size(barWidth, size.height - top))
                    }
                }
                ChartKind.NONE -> Unit
            }
        }
        Text(chart.minLabel, style = MaterialTheme.typography.labelSmall)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(chart.firstLabel, style = MaterialTheme.typography.labelSmall)
            Text(chart.lastLabel, style = MaterialTheme.typography.labelSmall)
        }
    }
}
