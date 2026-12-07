package com.next.app.ui.common

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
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
 *
 * Dans un [HorizontalBlockScroll], la ligne garde une largeur d'au moins [MinBlockCardWidth] pour son contenu, quelle
 * que soit la profondeur : l'écran défile horizontalement au lieu de comprimer les cartes. Ailleurs, elle occupe toute
 * la largeur disponible (le contenu rétrécit alors avec l'imbrication).
 */
@Composable
fun BlockRails(depth: Int, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val palette = listOf(scheme.primary, scheme.tertiary, scheme.secondary)
    val available = LocalBlockViewport.current?.availableWidth
    val rowWidth = if (available == null) Modifier.fillMaxWidth() else Modifier.width(blockRowWidth(depth, available))
    Box(
        modifier
            .then(rowWidth)
            .drawBehind {
                for (level in 0 until depth) {
                    drawRoundRect(
                        color = palette[level % palette.size].copy(alpha = 0.55f),
                        topLeft = Offset(level * BlockRailWidth.toPx() + 5.dp.toPx(), 0f),
                        size = Size(3.dp.toPx(), size.height),
                        cornerRadius = CornerRadius(1.5.dp.toPx()),
                    )
                }
            }
            .padding(start = BlockRailWidth * depth, top = 4.dp, bottom = 4.dp),
    ) { content() }
}
