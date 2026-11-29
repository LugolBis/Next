package com.next.app.core

import com.next.app.core.engine.VariableNameList
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.time.TimestampFormat
import com.next.app.core.time.Timestamps
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Instant
import java.time.ZoneId

class TimestampsTest {
    private val winter = Instant.parse("2026-11-28T13:03:12.345678Z")
    private val summer = Instant.parse("2026-07-15T10:00:00Z")

    @Test fun `ISO Europe-Paris applique +01h00 l'hiver et +02h00 l'ete`() {
        assertEquals("2026-11-28T14:03:12.345+01:00", Timestamps.format(winter))
        assertEquals("2026-07-15T12:00:00.000+02:00", Timestamps.format(summer))
    }

    @Test fun `ISO en UTC se termine par Z`() =
        assertEquals("2026-11-28T13:03:12.345Z", Timestamps.format(winter, TimestampFormat.ISO, ZoneId.of("UTC")))

    @Test fun `EPOCH_MILLIS tronque a la milliseconde`() =
        assertEquals("1795870992345", Timestamps.format(winter, TimestampFormat.EPOCH_MILLIS))

    @Test fun `aller-retour ISO et epoch`() {
        val expected = Instant.parse("2026-11-28T13:03:12.345Z")
        assertEquals(expected, Timestamps.parse(Timestamps.format(winter)))
        assertEquals(expected, Timestamps.parse(Timestamps.format(winter, TimestampFormat.EPOCH_MILLIS)))
    }

    @Test fun `parse accepte Z, decalage et zone entre crochets`() {
        assertTrue(Timestamps.parse("2026-11-28T13:03:12Z") != null)
        assertTrue(Timestamps.parse("2026-11-28T14:03:12+01:00[Europe/Paris]") != null)
    }

    @Test fun `parse refuse ce qui n'est pas un timestamp`() =
        listOf("3", "12.5", "hello", "", "2026").forEach { assertNull(it, Timestamps.parse(it)) }

    @Test fun `zone ou format invalides levent InvalidParameterException`() {
        assertThrows(InvalidParameterException::class.java) { Timestamps.parseZone("Mars/Olympus") }
        assertThrows(InvalidParameterException::class.java) { Timestamps.parseFormat("xml") }
        assertEquals(TimestampFormat.EPOCH_MILLIS, Timestamps.parseFormat("epoch_millis"))
    }

    @Test fun `VariableNameList lit tableau JSON, accolades et doublons`() {
        assertEquals(listOf("T0", "T_DETECT"), VariableNameList.parse("[\"\$T0\", \"\$T_DETECT\"]"))
        assertEquals(listOf("T0", "T_DETECT", "X1"), VariableNameList.parse("T0, \${T_DETECT}; \$T0 X1"))
        assertTrue(VariableNameList.parse("  [ ] ").isEmpty())
    }
}
