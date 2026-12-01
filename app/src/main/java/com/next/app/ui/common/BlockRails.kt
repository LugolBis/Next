package com.next.app.ui.common

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

/**
 * Habillage « bloc » d'une ligne imbriquée : un **rail vertical coloré par niveau** à gauche, décalage du contenu.
 * Les rails sont dessinés sur toute la hauteur de la ligne : empilées sans espacement, les lignes d'un même bloc forment
 * un trait continu — c'est ce qui rend l'imbrication lisible d'un coup d'oeil (comme les blocs de Scratch).
 */
@Composable
fun BlockRails(depth: Int, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val palette = listOf(scheme.primary, scheme.tertiary, scheme.secondary)
    val railWidth = 14.dp
    Box(
        modifier
            .fillMaxWidth()
            .drawBehind {
                for (level in 0 until depth) {
                    drawRoundRect(
                        color = palette[level % palette.size].copy(alpha = 0.55f),
                        topLeft = Offset(level * railWidth.toPx() + 5.dp.toPx(), 0f),
                        size = Size(3.dp.toPx(), size.height),
                        cornerRadius = CornerRadius(1.5.dp.toPx()),
                    )
                }
            }
            .padding(start = railWidth * depth, top = 4.dp, bottom = 4.dp),
    ) { content() }
}