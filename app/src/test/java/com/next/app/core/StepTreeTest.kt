package com.next.app.core

import com.next.app.core.model.AddRow
import com.next.app.core.model.SlotRow
import com.next.app.core.model.StepRow
import com.next.app.core.model.StepTree
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.testutil.conditionStep
import com.next.app.testutil.loopStep
import com.next.app.testutil.step
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock

class StepTreeTest {
    private val a = step("probe")
    private val b = step("probe")
    private val c = step("probe")
    private val d = step("probe")
    private val inner = loopStep(times = "1", body = listOf(c, d))
    private val outer = loopStep(times = "1", body = listOf(b, inner))
    private val tree = listOf(a, outer) // a ; outer{ b ; inner{ c ; d } }

    private val loop = LoopService()
    private val slotsOf = { id: String -> if (id == "loop") loop.slots else emptyList() }

    @Test fun `parcours en profondeur dans l'ordre d'execution`() {
        assertEquals(listOf(a.id, outer.id, b.id, inner.id, c.id, d.id), StepTree.allSteps(tree).map { it.id })
        assertEquals(6, StepTree.count(tree))
        assertEquals(d, StepTree.find(tree, d.id))
        assertNull(StepTree.find(tree, "inconnu"))
    }

    @Test fun `update modifie une etape imbriquee`() {
        val updated = StepTree.update(tree, d.id) { it.copy(outputVariable = "Z") }
        assertEquals("Z", StepTree.find(updated, d.id)!!.outputVariable)
    }

    @Test fun `remove retire l'etape et tout son contenu`() {
        assertEquals(3, StepTree.count(StepTree.remove(tree, inner.id))) // a, outer, b
        assertNull(StepTree.find(StepTree.remove(tree, c.id), c.id))
    }

    @Test fun `append ajoute a la fin d'un emplacement ou de la racine`() {
        val withStop = StepTree.append(tree, outer.id, "stopWhen", conditionStep("true"))
        assertEquals(1, StepTree.find(withStop, outer.id)!!.slots["stopWhen"]!!.size)
        assertEquals(3, StepTree.append(tree, null, null, step("probe")).size)
    }

    @Test fun `moveWithin deplace parmi les voisines seulement`() {
        val moved = StepTree.moveWithin(tree, d.id, -1)
        assertEquals(listOf(d.id, c.id), StepTree.find(moved, inner.id)!!.slots["body"]!!.map { it.id })
        assertEquals("deja en premier : inchange", tree, StepTree.moveWithin(tree, c.id, -1))
    }

    @Test fun `moveTo deplace vers un autre bloc`() {
        val moved = StepTree.moveTo(tree, a.id, inner.id, "body")
        assertEquals(listOf(c.id, d.id, a.id), StepTree.find(moved, inner.id)!!.slots["body"]!!.map { it.id })
        assertEquals(1, moved.size)
    }

    @Test fun `moveTo refuse de placer une etape dans son propre contenu`() =
        assertEquals(tree, StepTree.moveTo(tree, outer.id, inner.id, "body"))

    @Test fun `flatten numerote hierarchiquement et ajoute en-tetes et boutons`() {
        val rows = StepTree.flatten(tree, slotsOf, withAddRows = true)
        assertEquals(listOf("1", "2", "2.1", "2.2", "2.2.1", "2.2.2"), rows.filterIsInstance<StepRow>().map { it.number })
        assertEquals(listOf(0, 0, 1, 1, 2, 2), rows.filterIsInstance<StepRow>().map { it.depth })
        assertEquals("2 blocs × 2 emplacements", 4, rows.filterIsInstance<SlotRow>().size)
        assertEquals("1 par emplacement + 1 pour la racine", 5, rows.filterIsInstance<AddRow>().size)
        assertTrue(rows.last() is AddRow)
        assertEquals("cles uniques (animations)", rows.size, rows.map { it.key }.distinct().size)
    }

    @Test fun `flatten sans boutons d'ajout`() =
        assertTrue(StepTree.flatten(tree, slotsOf).none { it is AddRow })

    @Test fun `destinations de deplacement`() {
        val targets = StepTree.moveTargets(tree, c.id, slotsOf) { it }
        assertTrue("pas la position actuelle", targets.none { it.parentId == inner.id && it.slot == "body" })
        assertTrue("la racine est proposee", targets.any { it.parentId == null })
        assertTrue(targets.any { it.parentId == outer.id && it.slot == "stopWhen" })
        val forOuter = StepTree.moveTargets(tree, outer.id, slotsOf) { it }
        assertTrue("jamais dans son propre contenu", forOuter.none { it.parentId == outer.id || it.parentId == inner.id })
    }

    @Test fun `un service inconnu n'a pas d'emplacements`() {
        val rows = StepTree.flatten(listOf(step("inconnu")), slotsOf)
        assertEquals(1, rows.size)
        assertTrue(!(rows[0] as StepRow).isBlock)
    }

    @Test fun `ConditionService n'est pas un bloc`() =
        assertTrue(ConditionService(Clock.systemUTC()).slots.isEmpty())
}
