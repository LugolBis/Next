package com.next.app.ui.common

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Stable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** Décalage horizontal ajouté par niveau d'imbrication : la largeur d'un rail de [BlockRails]. */
internal val BlockRailWidth = 14.dp

/**
 * Largeur en dessous de laquelle une carte d'étape imbriquée ne rétrécit plus. Tant que l'indentation laisse au moins
 * cette largeur à la carte, rien ne change ; au-delà, la carte garde cette largeur et c'est l'écran qui défile.
 * C'est ce qui rend inutile toute limite de profondeur : une étape profonde reste aussi lisible qu'une étape racine.
 */
internal val MinBlockCardWidth = 320.dp

/**
 * Marge horizontale de la liste de blocs. À utiliser comme `contentPadding` horizontal de la `LazyColumn` placée dans
 * un [HorizontalBlockScroll] (le conteneur en tient compte pour calculer la largeur disponible).
 */
val BlockListHorizontalPadding = 16.dp

/**
 * Largeur d'une ligne de [depth] niveaux, sachant que [available] est la largeur libre à l'écran (marges déduites).
 * Une carte n'est jamais forcée au-delà de l'écran à la racine : le minimum est plafonné à [available].
 */
internal fun blockRowWidth(depth: Int, available: Dp): Dp =
    maxOf(available, BlockRailWidth * depth + minOf(MinBlockCardWidth, available))

/** Contexte fourni par [HorizontalBlockScroll] à son contenu. */
@Stable
internal class BlockViewport(val availableWidth: Dp, val scroll: ScrollState)

/** `null` hors d'un [HorizontalBlockScroll] : les lignes se comportent alors comme avant (pleine largeur, indentées). */
internal val LocalBlockViewport = compositionLocalOf<BlockViewport?> { null }

/**
 * Zone de blocs imbriqués **à défilement horizontal**, avec une barre de défilement fixée en bas de l'écran.
 *
 * Chaque niveau d'imbrication décale une ligne de [BlockRailWidth] vers la droite. Plutôt que de comprimer les cartes
 * (jusqu'à les rendre illisibles), elles gardent au moins [MinBlockCardWidth] et le contenu devient plus large que
 * l'écran : la barre apparaît alors, uniquement tant que c'est nécessaire.
 *
 * [content] est typiquement une `LazyColumn` en `fillMaxSize()` dont les lignes de blocs utilisent [BlockRails] ;
 * ses éléments hors blocs (champs, titres…) restent immobiles grâce à [pinnedItem] / [HorizontallyPinned].
 *
 * @param maxDepth profondeur de la ligne la plus imbriquée (sert à dimensionner la zone).
 */
@Composable
fun HorizontalBlockScroll(
    maxDepth: Int,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    val scroll = rememberScrollState()
    Column(modifier.fillMaxWidth()) {
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val available = (maxWidth - BlockListHorizontalPadding * 2).coerceAtLeast(0.dp)
            val contentWidth = BlockListHorizontalPadding * 2 + blockRowWidth(maxDepth, available)
            val viewport = remember(available, scroll) { BlockViewport(available, scroll) }
            CompositionLocalProvider(LocalBlockViewport provides viewport) {
                Box(Modifier.fillMaxSize().horizontalScroll(scroll)) {
                    Box(Modifier.width(contentWidth).fillMaxHeight()) { content() }
                }
            }
        }
        HorizontalScrollBar(scroll)
    }
}

/**
 * Élément de liste qui **reste à sa place** pendant le défilement horizontal, à la largeur de l'écran : champs de
 * l'en-tête, titres de section, messages… Seules les lignes de blocs défilent.
 */
@Composable
fun HorizontallyPinned(modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    val viewport = LocalBlockViewport.current
    if (viewport == null) {
        Box(modifier.fillMaxWidth()) { content() }
    } else {
        Box(
            modifier
                .width(viewport.availableWidth)
                // Le conteneur décale tout de -scroll : on compense, sans recomposition (lu à l'étape de dessin).
                .graphicsLayer { translationX = viewport.scroll.value.toFloat() },
        ) { content() }
    }
}

/** [LazyListScope.item] dont le contenu reste immobile pendant le défilement horizontal (voir [HorizontallyPinned]). */
fun LazyListScope.pinnedItem(content: @Composable () -> Unit) {
    item { HorizontallyPinned(content = content) }
}

private val BarHeight = 24.dp // zone tactile : le trait visible est plus fin, mais facile à saisir au doigt
private val ThumbThickness = 6.dp
private val ThumbInset = 12.dp
private val MinThumbLength = 32.dp

/**
 * Barre de défilement horizontale : un curseur proportionnel à la part visible du contenu, qui **se déplace au doigt**
 * (toucher la piste centre le curseur sous le doigt). Invisible quand tout tient à l'écran.
 *
 * Elle doit avoir la même largeur que la zone qu'elle pilote (c'est le cas dans [HorizontalBlockScroll]) : la largeur
 * visible est alors celle de la barre.
 */
@Composable
private fun HorizontalScrollBar(state: ScrollState, modifier: Modifier = Modifier) {
    // `maxValue` vaut Int.MAX_VALUE tant que la zone n'a pas été mesurée : on n'affiche rien avant.
    if (state.maxValue <= 0 || state.maxValue == Int.MAX_VALUE) return

    val colors = MaterialTheme.colorScheme
    var dragging by remember { mutableStateOf(false) }
    val trackColor = colors.onSurface.copy(alpha = 0.12f)
    val thumbColor = colors.primary.copy(alpha = if (dragging) 0.9f else 0.6f)

    Box(
        modifier
            .fillMaxWidth()
            .height(BarHeight)
            .semantics { contentDescription = "Défilement horizontal" }
            .pointerInput(state) {
                val inset = ThumbInset.toPx()
                val minLength = MinThumbLength.toPx()
                awaitEachGesture {
                    val down = awaitFirstDown()
                    val max = state.maxValue
                    if (max <= 0) return@awaitEachGesture

                    val width = size.width.toFloat()
                    val thumb = thumbFor(width, inset, minLength, state.value, max)
                    // Curseur saisi : il suit le doigt sans sauter. Piste touchée : il se centre sous le doigt.
                    val grabbed = down.position.x in thumb.start..(thumb.start + thumb.length)
                    val grabOffset = if (grabbed) down.position.x - (thumb.start + thumb.length / 2) else 0f
                    val travel = (width - 2 * inset - thumb.length).coerceAtLeast(1f)

                    fun scrollToFinger(x: Float) {
                        val fraction = ((x - grabOffset - inset - thumb.length / 2) / travel).coerceIn(0f, 1f)
                        state.dispatchRawDelta(fraction * max - state.value)
                    }

                    dragging = true
                    try {
                        scrollToFinger(down.position.x)
                        down.consume()
                        drag(down.id) { change ->
                            scrollToFinger(change.position.x)
                            change.consume()
                        }
                    } finally {
                        dragging = false
                    }
                }
            }
            .drawBehind {
                val max = state.maxValue
                if (max <= 0 || max == Int.MAX_VALUE) return@drawBehind
                val inset = ThumbInset.toPx()
                val thickness = ThumbThickness.toPx()
                val top = (size.height - thickness) / 2
                val corner = CornerRadius(thickness / 2)
                drawRoundRect(
                    color = trackColor,
                    topLeft = Offset(inset, top),
                    size = Size((size.width - 2 * inset).coerceAtLeast(0f), thickness),
                    cornerRadius = corner,
                )
                val thumb = thumbFor(size.width, inset, MinThumbLength.toPx(), state.value, max)
                drawRoundRect(
                    color = thumbColor,
                    topLeft = Offset(thumb.start, top),
                    size = Size(thumb.length, thickness),
                    cornerRadius = corner,
                )
            },
    )
}

private class Thumb(val start: Float, val length: Float)

/**
 * Position du curseur (en px) pour une barre de [width] px, [inset] de marge de chaque côté. Le contenu mesure
 * `width + max` : le curseur occupe la fraction `width / (width + max)` de la piste, au moins [minLength].
 */
private fun thumbFor(width: Float, inset: Float, minLength: Float, value: Int, max: Int): Thumb {
    val track = (width - 2 * inset).coerceAtLeast(1f)
    val length = (track * width / (width + max)).coerceIn(minOf(minLength, track), track)
    val start = inset + (track - length) * (value.toFloat() / max.coerceAtLeast(1))
    return Thumb(start, length)
}
