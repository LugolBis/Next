package com.next.app.storage

import com.next.app.core.model.Activity
import com.next.app.core.model.SampleActivities
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class JsonActivityRepositoryTest {
    @get:Rule val tmp = TemporaryFolder()

    private fun file() = File(tmp.root, "activities.json")

    private val sample = Activity(
        id = "a1",
        name = "Test",
        variables = listOf(Variable("WORD", "hello")),
        steps = listOf(ServiceCall(id = "s1", serviceId = "speaker", params = mapOf("text" to "\$WORD"), outputVariable = "OUT")),
    )

    @Test fun `sauvegarde puis relecture depuis un nouveau depot`() = runTest {
        JsonActivityRepository(file()).save(sample)

        val reloaded = JsonActivityRepository(file())
        assertEquals(sample, reloaded.get("a1"))
        assertTrue(file().readText().contains("\"version\": 1"))
    }

    @Test fun `save remplace selon l'id et delete supprime`() = runTest {
        val repo = JsonActivityRepository(file())
        repo.save(sample)
        repo.save(sample.copy(name = "Renomme"))
        assertEquals(listOf("Renomme"), repo.activities.first().map { it.name })

        repo.delete("a1")
        assertNull(repo.get("a1"))
        assertTrue(repo.activities.first().isEmpty())
    }

    @Test fun `fichier corrompu est mis de cote et le depot repart vide`() = runTest {
        file().writeText("{ ceci n'est pas du json")

        assertTrue(JsonActivityRepository(file()).activities.first().isEmpty())
        assertTrue(File(tmp.root, "activities.json.corrupt").exists())
    }

    @Test fun `fichier d'une version future est refuse sans perte`() = runTest {
        file().writeText("""{"version": 999, "activities": []}""")

        assertTrue(JsonActivityRepository(file()).activities.first().isEmpty())
        assertTrue(File(tmp.root, "activities.json.corrupt").exists())
    }

    @Test fun `sans fichier la demo est proposee`() = runTest {
        val repo = JsonActivityRepository(file(), seed = SampleActivities.demo())
        assertEquals("demo-activity", repo.activities.first().single().id)
    }
}
