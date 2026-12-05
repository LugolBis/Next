package com.next.app.services

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class ListenerEngineTest {
    @Test fun `absent ou vide donne auto`() {
        assertEquals(ListenerEngine.AUTO, ListenerEngine.parse(null))
        assertEquals(ListenerEngine.AUTO, ListenerEngine.parse(""))
        assertEquals(ListenerEngine.AUTO, ListenerEngine.parse("   "))
    }

    @Test fun `les trois valeurs sont reconnues sans tenir compte de la casse ni des espaces`() {
        assertEquals(ListenerEngine.AUTO, ListenerEngine.parse("auto"))
        assertEquals(ListenerEngine.ON_DEVICE, ListenerEngine.parse("on_device"))
        assertEquals(ListenerEngine.ON_DEVICE, ListenerEngine.parse("  ON_DEVICE "))
        assertEquals(ListenerEngine.SYSTEM, ListenerEngine.parse("System"))
    }

    @Test fun `une valeur inconnue est refusee plutot que remplacee`() {
        assertNull(ListenerEngine.parse("cloud"))
        assertNull(ListenerEngine.parse("on-device"))
    }

    @Test fun `la valeur par defaut declaree pour le parametre est analysable`() {
        assertEquals(ListenerEngine.AUTO, ListenerEngine.parse(ListenerEngine.AUTO.value))
        ListenerEngine.entries.forEach { assertEquals(it, ListenerEngine.parse(it.value)) }
    }
}
