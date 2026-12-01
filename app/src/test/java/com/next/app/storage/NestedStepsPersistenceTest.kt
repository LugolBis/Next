package com.next.app.storage

import com.next.app.core.model.Activity
import com.next.app.core.model.ServiceCall
import com.next.app.testutil.conditionStep
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** Les blocs imbriqués survivent à la sérialisation, et les fichiers d'avant les blocs restent lisibles. */
class NestedStepsPersistenceTest {
    @get:Rule val tmp = TemporaryFolder()

    private fun file() = File(tmp.root, "activities.json")

    @Test fun `des boucles imbriquees font l'aller-retour JSON sans perte`() = runTest {
        val activity = Activity(
            id = "a1",
            name = "Boucles",
            steps = listOf(
                loopStep(
                    times = "2", index = "I",
                    body = listOf(loopStep(times = "2", index = "J", body = listOf(step("speaker", params = mapOf("text" to "\$I-\$J"))))),
                    stop = listOf(conditionStep("\$I >= 2", out = "STOP")),
                ),
            ),
        )
        JsonActivityRepository(file()).save(activity)

        assertEquals(activity, JsonActivityRepository(file()).get("a1"))
        assertTrue("les emplacements sont écrits dans le JSON", file().readText().contains("\"stopWhen\""))
    }

    @Test fun `un fichier ecrit avant les blocs (sans champ slots) reste lisible`() = runTest {
        file().writeText(
            """{"version":1,"activities":[{"id":"a1","name":"Ancien","steps":[{"id":"s1","serviceId":"speaker","params":{"text":"hi"}}]}]}""",
        )

        val step = JsonActivityRepository(file()).get("a1")!!.steps.single()

        assertEquals("speaker", step.serviceId)
        assertEquals(emptyMap<String, List<ServiceCall>>(), step.slots)
    }
}
