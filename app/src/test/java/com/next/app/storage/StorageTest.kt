package com.next.app.storage

import com.next.app.core.bi.Run
import com.next.app.core.model.Activity
import com.next.app.core.model.Dashboard
import com.next.app.testutil.InMemoryActivityRepository
import com.next.app.testutil.InMemoryBiRepository
import com.next.app.testutil.InMemoryDashboardRepository
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

class StorageTest {
    @get:Rule val tmp = TemporaryFolder()

    // ---- dashboards.json ----
    @Test fun `CRUD des dashboards persiste en JSON et survit a un nouveau depot`() = runTest {
        val file = File(tmp.root, "dashboards.json")
        val d = Dashboard(id = "d1", name = "Réaction", activityId = "a1")
        JsonDashboardRepository(file).save(d)

        val reloaded = JsonDashboardRepository(file)
        assertEquals(d, reloaded.get("d1"))
        reloaded.save(d.copy(name = "Renommé"))
        assertEquals(listOf("Renommé"), reloaded.dashboards.first().map { it.name })
        assertEquals("d1", reloaded.findByIdOrName("renommé")?.id)
        reloaded.delete("d1")
        assertTrue(JsonDashboardRepository(file).dashboards.first().isEmpty())
        assertTrue(file.readText().contains("\"version\": 1"))
    }

    @Test fun `un dashboards json corrompu est mis de cote`() = runTest {
        val file = File(tmp.root, "dashboards.json").apply { writeText("pas du json") }
        assertTrue(JsonDashboardRepository(file).dashboards.first().isEmpty())
        assertTrue(File(tmp.root, "dashboards.json.corrupt").exists())
    }

    // ---- reprise des fichiers de l'ancienne version ----
    @Test fun `le fichier de l'ancien emplacement est repris une seule fois et conserve en copie`() {
        val old = File(tmp.newFolder("internal"), "activities.json").apply { writeText("{\"version\":1,\"activities\":[]}") }
        val new = File(tmp.root, "external/activities.json")

        assertTrue(LegacyFiles.migrate(old, new))
        assertEquals(old.parentFile.resolve("activities.json.migrated").readText(), new.readText())
        assertFalse(old.exists())
        assertFalse(LegacyFiles.migrate(old, new)) // rien à refaire
    }

    @Test fun `la migration n'ecrase jamais un fichier deja present`() {
        val old = File(tmp.newFolder("i"), "activities.json").apply { writeText("ancien") }
        val new = File(tmp.root, "activities.json").apply { writeText("nouveau") }
        assertFalse(LegacyFiles.migrate(old, new))
        assertEquals("nouveau", new.readText())
        assertTrue(old.exists())
    }

    // ---- sauvegarde export / import ----
    private val clock = Clock.fixed(Instant.parse("2026-11-28T13:00:00Z"), ZoneOffset.UTC)
    private val activity = Activity(id = "a1", name = "Act")
    private val dashboard = Dashboard(id = "d1", name = "Dash", activityId = "a1")
    private val run = Run("a1", 1_000L, mapOf("T0" to "x"))

    private suspend fun fullBackup(): String {
        val bi = InMemoryBiRepository().apply { importAll(listOf(run)) }
        return BackupManager(InMemoryActivityRepository(listOf(activity)), InMemoryDashboardRepository(listOf(dashboard)), bi, clock).export()
    }

    @Test fun `export puis import dans une installation vide restaure tout`() = runTest {
        val json = fullBackup()
        val activities = InMemoryActivityRepository()
        val dashboards = InMemoryDashboardRepository()
        val bi = InMemoryBiRepository()

        val report = BackupManager(activities, dashboards, bi, clock).import(json)

        assertEquals(ImportReport(activities = 1, dashboards = 1, runs = 1), report)
        assertEquals(activity, activities.get("a1"))
        assertEquals(dashboard, dashboards.get("d1"))
        assertEquals(listOf(run), bi.exportAll())
    }

    @Test fun `l'import fusionne sans rien supprimer`() = runTest {
        val json = fullBackup()
        val activities = InMemoryActivityRepository(listOf(Activity(id = "autre", name = "Déjà là")))
        BackupManager(activities, InMemoryDashboardRepository(), InMemoryBiRepository(), clock).import(json)
        assertEquals(setOf("a1", "autre"), activities.activities.first().map { it.id }.toSet())
    }

    @Test fun `un fichier qui n'est pas une sauvegarde Next est refuse sans effet de bord`() = runTest {
        val activities = InMemoryActivityRepository()
        val manager = BackupManager(activities, InMemoryDashboardRepository(), InMemoryBiRepository(), clock)
        assertThrows(IllegalArgumentException::class.java) { kotlinx.coroutines.runBlocking { manager.import("n'importe quoi") } }
        assertThrows(IllegalArgumentException::class.java) { kotlinx.coroutines.runBlocking { manager.import("{\"format\":\"autre\"}") } }
        assertThrows(IllegalArgumentException::class.java) { kotlinx.coroutines.runBlocking { manager.import("{\"format\":\"next-backup\",\"version\":99}") } }
        assertTrue(activities.activities.first().isEmpty())
    }
}
