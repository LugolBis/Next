package com.next.app.ui.common

import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Règle de largeur des lignes de blocs : pas de limite de profondeur, l'écran défile au lieu de comprimer les cartes. */
class BlockRowWidthTest {
    private fun width(depth: Int, available: Float) = blockRowWidth(depth, available.dp).value

    @Test fun `une ligne a la racine occupe la largeur disponible`() =
        assertEquals(328f, width(depth = 0, available = 328f), 0.001f)

    @Test fun `tant que la carte garde sa largeur minimale rien ne deborde`() {
        // 600 dp disponibles : jusqu'à 20 niveaux (280 dp) il reste 320 dp pour la carte.
        assertEquals(600f, width(depth = 10, available = 600f), 0.001f)
        assertEquals(600f, width(depth = 20, available = 600f), 0.001f)
    }

    @Test fun `au-dela la carte garde sa largeur minimale et la ligne deborde de l'ecran`() {
        // 328 dp disponibles, 5 niveaux = 70 dp d'indentation : 70 + 320 dp > 328 dp -> l'écran défile.
        assertEquals(390f, width(depth = 5, available = 328f), 0.001f)
    }

    @Test fun `sur un ecran etroit la carte n'est jamais plus large que l'ecran a la racine`() {
        assertEquals(288f, width(depth = 0, available = 288f), 0.001f)
        assertEquals(330f, width(depth = 3, available = 288f), 0.001f) // 42 dp d'indentation + 288 dp de carte
    }

    @Test fun `la largeur croit avec la profondeur sans plafond`() {
        val widths = (0..500).map { width(depth = it, available = 328f) }
        assertTrue(widths.zipWithNext().all { (a, b) -> b >= a })
        assertEquals(500 * 14f + 320f, widths.last(), 0.001f)
    }
}
