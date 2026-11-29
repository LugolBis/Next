package com.next.app.storage

import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * Garde-fou « pas de migration destructive » : si quelqu'un incrémente [NextDatabase.VERSION] sans
 * enregistrer de migration contiguë dans [Migrations.ALL], ce test échoue (et la CI aussi).
 */
class MigrationsTest {
    @Test fun `les migrations forment une chaine contigue jusqu'a la version courante`() {
        val chain = Migrations.ALL.sortedBy { it.startVersion }
        var expectedStart = 1 // version initiale du schéma
        chain.forEach { m ->
            assertEquals("Migration non contiguë : attendu départ v$expectedStart", expectedStart, m.startVersion)
            assertEquals("Chaque migration doit monter d'une version", m.startVersion + 1, m.endVersion)
            expectedStart = m.endVersion
        }
        assertEquals(
            "NextDatabase.VERSION=${NextDatabase.VERSION} mais la chaîne de migrations s'arrête à v$expectedStart : " +
                "ajoutez la migration explicite dans Migrations.ALL (jamais de fallbackToDestructiveMigration).",
            NextDatabase.VERSION, expectedStart,
        )
    }
}
