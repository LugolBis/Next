package com.next.app.storage

import android.content.Context
import androidx.room.Room
import androidx.room.RoomDatabase
import androidx.test.core.app.ApplicationProvider
import com.next.app.core.bi.DeltaSpec
import com.next.app.core.bi.RunFilters
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** DAO + dépôt BI sur une vraie base SQLite (Robolectric, sans émulateur). */
@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34])
class RoomDatabaseTest {
    @get:Rule val tmp = TemporaryFolder()
    private val context: Context get() = ApplicationProvider.getApplicationContext()
    private lateinit var db: NextDatabase
    private lateinit var dao: RunDao

    @Before fun setUp() {
        db = Room.inMemoryDatabaseBuilder(context, NextDatabase::class.java).allowMainThreadQueries().build()
        dao = db.runDao()
    }

    @After fun tearDown() = db.close()

    private fun entity(activity: String, ts: Long, json: String = "{}") = RunEntity(activity, ts, json)

    // ---------------------------------------------------------------- DAO
    @Test fun `la cle primaire composite remplace le meme couple (activite, timestamp)`() = runBlocking {
        dao.upsert(entity("a", 1, "{\"v\":\"1\"}"))
        dao.upsert(entity("a", 1, "{\"v\":\"2\"}"))
        dao.upsert(entity("b", 1))
        assertEquals(2, dao.all().size) // (a,1) remplacée + (b,1)
        assertEquals("{\"v\":\"2\"}", dao.find("a", 1)!!.variablesJson)
    }

    @Test fun `runs filtre par bornes de temps et ne garde que les N plus recents, tries du plus ancien au plus recent`() = runBlocking {
        (1L..5L).forEach { dao.upsert(entity("a", it * 100)) }
        dao.upsert(entity("autre", 250))

        assertEquals(listOf(100L, 200L, 300L, 400L, 500L), dao.runs("a", Long.MIN_VALUE, Long.MAX_VALUE, -1).map { it.timestamp })
        assertEquals(listOf(200L, 300L, 400L), dao.runs("a", 200, 400, -1).map { it.timestamp })
        assertEquals(listOf(400L, 500L), dao.runs("a", Long.MIN_VALUE, Long.MAX_VALUE, 2).map { it.timestamp })
    }

    @Test fun `l'agregat SQL donne count, premier et dernier timestamp (avec limite)`() = runBlocking {
        (1L..5L).forEach { dao.upsert(entity("a", it * 100)) }
        val all = dao.summary("a", Long.MIN_VALUE, Long.MAX_VALUE, -1)
        assertEquals(RunSummaryRow(5, 100, 500), all)
        assertEquals(RunSummaryRow(2, 400, 500), dao.summary("a", Long.MIN_VALUE, Long.MAX_VALUE, 2))
        assertEquals(RunSummaryRow(0, null, null), dao.summary("vide", Long.MIN_VALUE, Long.MAX_VALUE, -1))
    }

    @Test fun `suppression d'un run, d'une activity, liste des activities`() = runBlocking {
        dao.upsert(entity("a", 1)); dao.upsert(entity("a", 2)); dao.upsert(entity("b", 1))
        assertEquals(listOf("a", "b"), dao.activityIds())
        dao.delete("a", 1)
        assertNull(dao.find("a", 1))
        assertEquals(1, dao.deleteForActivity("a"))
        assertEquals(listOf("b"), dao.activityIds())
    }

    // ---------------------------------------------------------------- dépôt BI
    @Test fun `recordRun fusionne les variables d'un run existant (transaction)`() = runBlocking {
        val bi = RoomBiRepository(db)
        bi.recordRun("a", 1_000, mapOf("T0" to "x"))
        bi.recordRun("a", 1_000, mapOf("T_DETECT" to "y", "T0" to "x2"))

        val run = bi.listRuns("a").single()
        assertEquals(mapOf("T0" to "x2", "T_DETECT" to "y"), run.variables)
    }

    @Test fun `runStats calcule delta et intervalles a partir de la base`() = runBlocking {
        val bi = RoomBiRepository(db)
        listOf(500L, 700L, 900L).forEachIndexed { i, ms ->
            val t0 = 1_800_000_000_000L + i * 60_000L
            bi.recordRun("a", t0, mapOf("T0" to t0.toString(), "T_DETECT" to (t0 + ms).toString()))
        }
        val stats = bi.runStats("a", RunFilters(), listOf(DeltaSpec("T0", "T_DETECT")))

        assertEquals(3, stats.runCount)
        assertEquals(700.0, stats.deltas.single().series.summary!!.avg, 0.0)
        assertEquals(60_000.0, stats.intervals.summary!!.avg, 0.0)
        assertEquals(2, bi.runStats("a", RunFilters(lastN = 2)).runCount)
        assertEquals(3, bi.runSummary("a").count)
    }

    @Test fun `exportAll puis importAll restaure les runs`() = runBlocking {
        val bi = RoomBiRepository(db)
        bi.recordRun("a", 1, mapOf("k" to "v"))
        val exported = bi.exportAll()
        bi.deleteRuns("a")
        assertTrue(bi.listRuns("a").isEmpty())
        assertEquals(1, bi.importAll(exported))
        assertEquals(exported, bi.exportAll())
    }

    // ---------------------------------------------------------------- persistance sur fichier
    @Test fun `la base placee via un chemin absolu (dossier externe) survit a la fermeture et reouverture`() = runBlocking {
        val file = File(tmp.root, "files/databases/next.db").also { it.parentFile!!.mkdirs() }
        fun open() = Room.databaseBuilder(context, NextDatabase::class.java, file.absolutePath)
            .setJournalMode(RoomDatabase.JournalMode.TRUNCATE)
            .addMigrations(*Migrations.ALL)
            .allowMainThreadQueries()
            .build()

        open().also { RoomBiRepository(it).recordRun("a", 42, mapOf("T0" to "x")); it.close() }

        assertTrue("le fichier .db doit exister à l'emplacement demandé", file.exists())
        val reopened = open()
        val run = RoomBiRepository(reopened).listRuns("a").single()
        assertNotNull(run)
        assertEquals(mapOf("T0" to "x"), run.variables)
        reopened.close()
    }
}
