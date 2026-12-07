package com.next.app.core

import com.next.app.core.bi.BiNames
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.engine.ScopeWalker
import com.next.app.core.model.Activity
import com.next.app.core.model.SampleActivities
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.Variable
import com.next.app.core.registry.ServiceRegistry
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.conditionStep
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock

/** Portée statique des variables et validation des blocs (ce que l'éditeur affiche avant même d'exécuter). */
class ScopeValidationTest {
    private val registry = ServiceRegistry(
        setOf(
            LoopService(), ConditionService(Clock.systemUTC()),
            ScriptedService("probe"), ScriptedService("counter"),
            ScriptedService("speaker", listOf(com.next.app.core.service.ParamSpec("text"))),
            ScriptedService("wait", listOf(com.next.app.core.service.ParamSpec("seconds"))),
        ),
    )

    private fun issues(activity: Activity) = ActivityValidator.validate(activity, registry)

    private val valid = Activity(
        name = "a",
        variables = listOf(Variable("LIMIT", "3")),
        steps = listOf(
            step("probe", out = "T0"),
            loopStep(
                index = "I",
                body = listOf(step("counter", out = "N"), step("probe", params = mapOf("p" to "\$I \$T0 \$N"))),
                stop = listOf(conditionStep("\$N >= \$LIMIT && \$I > 0")),
            ),
        ),
    )

    @Test fun `portee correcte index, sortie du corps vue par l'arret, globales`() =
        assertTrue(issues(valid).isEmpty())

    @Test fun `l'index de boucle n'est pas visible apres la boucle`() {
        val bad = valid.copy(steps = valid.steps + step("probe", params = mapOf("p" to "\$I")))
        assertTrue(issues(bad).any { it.message.contains("\$I") })
    }

    @Test fun `la sortie definie dans la boucle est visible apres`() {
        val ok = valid.copy(steps = valid.steps + step("probe", params = mapOf("p" to "\$N")))
        assertTrue(issues(ok).isEmpty())
    }

    @Test fun `syntaxe d'expression invalide signalee`() =
        assertTrue(issues(Activity(name = "a", steps = listOf(conditionStep("1 +")))).any { it.message.contains("Expression invalide") })

    @Test fun `variable d'expression non definie signalee sur la bonne etape`() {
        val activity = Activity(name = "a", steps = listOf(conditionStep("\$ABSENT > 1")))
        val issue = issues(activity).single()
        assertTrue(issue.message.contains("ABSENT"))
        assertEquals(activity.steps[0].id, issue.stepId)
    }

    @Test fun `un dollar dans un litteral texte n'est pas une variable`() =
        assertTrue(issues(Activity(name = "a", steps = listOf(conditionStep("contains(\"cost \$X\", \"a\")")))).isEmpty())

    @Test fun `boucle vide ou sans arret avertissements non bloquants`() {
        val found = issues(Activity(name = "a", steps = listOf(loopStep())))
        assertEquals(2, found.count { it.warning })
        assertTrue(found.none { !it.warning })
    }

    @Test fun `nom d'index invalide est une erreur`() {
        val found = issues(Activity(name = "a", steps = listOf(loopStep(times = "1", index = "1x", body = listOf(step("probe"))))))
        assertTrue(found.any { !it.warning && it.message.contains("index") })
    }

    /** L'imbrication n'est plus plafonnée : l'UI défile horizontalement, la validation ne refuse plus rien. */
    @Test fun `imbrication profonde sans limitee`() {
        var deep: ServiceCall = loopStep(times = "1", body = listOf(step("probe")))
        repeat(200) { deep = loopStep(times = "1", body = listOf(deep)) }
        assertEquals(emptyList<Any>(), issues(Activity(name = "a", steps = listOf(deep))))
    }

    @Test fun `variables visibles avant chaque etape`() {
        val visible = ScopeWalker.visibleBefore(valid, registry)
        val stopCondition = valid.steps[1].slots["stopWhen"]!![0]
        assertTrue(visible[stopCondition.id]!!.containsAll(listOf("LIMIT", "T0", "I", "N")))
        assertEquals(listOf("LIMIT"), visible[valid.steps[0].id])
    }

    @Test fun `BiNames cherche les variables enregistrees dans les blocs`() =
        assertTrue(BiNames.recordedVariables(valid).containsAll(listOf("LIMIT", "T0", "N")))

    @Test fun `la demo boucles et conditions est valide`() =
        assertEquals(emptyList<Any>(), issues(SampleActivities.loopDemo().single()))
}
