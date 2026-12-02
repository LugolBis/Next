package com.next.app.core

import com.next.app.core.engine.ActivityEngine
import com.next.app.core.engine.ActivityValidator
import com.next.app.core.engine.ExecutionEvent
import com.next.app.core.model.Activity
import com.next.app.core.model.SampleActivities
import com.next.app.core.model.ServiceCall
import com.next.app.core.model.StepTree
import com.next.app.core.model.Variable
import com.next.app.core.permission.PermissionChecker
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.core.service.UnresolvedVariableException
import com.next.app.services.CaseService
import com.next.app.services.ConditionService
import com.next.app.services.LoopService
import com.next.app.services.MatchService
import com.next.app.services.SetService
import com.next.app.testutil.ScriptedService
import com.next.app.testutil.caseStep
import com.next.app.testutil.loopStep
import com.next.app.testutil.matchStep
import com.next.app.testutil.setStep
import com.next.app.testutil.step
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.time.Clock
import java.time.Instant
import java.time.ZoneOffset

/** `match` / `case` : le vrai engine, le vrai validateur, des services de test pour observer ce qui s'exécute. */
class MatchServiceTest {
    private val clock = Clock.fixed(Instant.parse("2026-11-28T13:00:00Z"), ZoneOffset.UTC)

    /** Tout ce qui s'est exécuté, dans l'ordre. */
    private val trace = mutableListOf<String>()
    private val say = ScriptedService("say") { _, p -> trace += p.string("p"); null }
    private val peek = ScriptedService("peek") { ctx, _ -> trace += "MATCH=${ctx.variables["MATCH"]}"; null }
    private val boom = ScriptedService("boom") { _, _ -> throw InvalidParameterException("x", "kaboom") }
    private val spoken = mutableListOf<String>()
    private val speaker = ScriptedService("speaker", listOf(ParamSpec("text"))) { _, p -> spoken += p.string("text"); null }

    private val registry = ServiceRegistry(
        setOf(MatchService(clock), CaseService(clock), SetService(clock), LoopService(), ConditionService(clock), say, peek, boom, speaker),
    )
    private val engine = ActivityEngine(registry, PermissionChecker { true }, clock)

    private fun say(text: String) = step("say", params = mapOf("p" to text))
    private fun peek() = step("peek")

    /** Un case dont le bloc dit [text]. */
    private fun branch(operator: String?, operands: String?, text: String, breakAfter: Boolean? = null, negate: Boolean = false) =
        caseStep(operator, operands, listOf(say(text)), breakAfter, negate)

    private suspend fun run(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        engine.run(Activity(name = "t", variables = variables, steps = steps.toList())).toList()

    /** Exécute `match($V)` avec V = [value] et renvoie ce qui s'est exécuté. */
    private suspend fun traceFor(value: String, cases: List<ServiceCall>, default: List<ServiceCall> = emptyList()): List<String> {
        trace.clear()
        run(matchStep("\$V", cases, default), variables = listOf(Variable("V", value)))
        return trace.toList()
    }

    private fun List<ExecutionEvent>.ok() = last() == ExecutionEvent.Finished(true)
    private fun List<ExecutionEvent>.failure() = filterIsInstance<ExecutionEvent.StepFailed>().first { !it.nested }.error
    private fun List<ExecutionEvent>.outputOf(step: ServiceCall) =
        filterIsInstance<ExecutionEvent.StepSucceeded>().single { it.stepId == step.id }.output

    private fun issues(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        ActivityValidator.validate(Activity(name = "t", variables = variables, steps = steps.toList()), registry)

    private fun errors(vararg steps: ServiceCall, variables: List<Variable> = emptyList()) =
        issues(*steps, variables = variables).filter { !it.warning }.map { it.message }

    // ------------------------------------------------------------------ comparaisons
    @Test fun `le premier case qui correspond s'execute puis on s'arrete`() = runTest {
        assertEquals(
            listOf("two"),
            traceFor("2", listOf(branch("==", "1", "one"), branch("==", "2", "two"), branch("==", "2", "two-bis"))),
        )
    }

    @Test fun `operateur par defaut - egal`() = runTest {
        assertEquals(listOf("hit"), traceFor("a", listOf(branch(null, "\"a\"", "hit"))))
    }

    @Test fun `egalite tolerante - 5 nombre ou texte`() = runTest {
        assertEquals(listOf("n"), traceFor("5", listOf(branch("==", "5", "n"))))
        assertEquals(listOf("t"), traceFor("5", listOf(branch("==", "\"5\"", "t"))))
        assertEquals(listOf("n"), traceFor("5.0", listOf(branch("==", "5", "n"))))
        assertEquals(emptyList<String>(), traceFor("abc", listOf(branch("==", "\"ABC\"", "case-sensitive"))))
    }

    @Test fun `different de`() = runTest {
        assertEquals(listOf("x"), traceFor("a", listOf(branch("!=", "\"b\"", "x"))))
        assertEquals(emptyList<String>(), traceFor("a", listOf(branch("!=", "\"a\"", "x"))))
    }

    @Test fun `if else if else avec des seuils`() = runTest {
        val chain = listOf(branch(">=", "90", "A"), branch(">=", "50", "B"))
        val otherwise = listOf(say("C"))
        assertEquals(listOf("A"), traceFor("95", chain, otherwise))
        assertEquals(listOf("A"), traceFor("90", chain, otherwise))
        assertEquals(listOf("B"), traceFor("60", chain, otherwise))
        assertEquals(listOf("C"), traceFor("10", chain, otherwise))
    }

    @Test fun `inferieur et superieur strict`() = runTest {
        assertEquals(listOf("lt"), traceFor("3", listOf(branch("<", "5", "lt"))))
        assertEquals(emptyList<String>(), traceFor("5", listOf(branch("<", "5", "lt"))))
        assertEquals(listOf("le"), traceFor("5", listOf(branch("<=", "5", "le"))))
        assertEquals(emptyList<String>(), traceFor("5", listOf(branch(">", "5", "gt"))))
    }

    @Test fun `between inclut ses bornes`() = runTest {
        val case = listOf(branch("between", "1, 3", "in"))
        assertEquals(emptyList<String>(), traceFor("0", case))
        assertEquals(listOf("in"), traceFor("1", case))
        assertEquals(listOf("in"), traceFor("2", case))
        assertEquals(listOf("in"), traceFor("3", case))
        assertEquals(emptyList<String>(), traceFor("4", case))
        assertEquals(listOf("in"), traceFor("b", listOf(branch("between", "\"a\", \"c\"", "in")))) // ordre alphabétique
    }

    @Test fun `in - l'une des valeurs, et negate pour aucune d'elles`() = runTest {
        val oneOf = listOf(branch("in", "\"a\", \"b\"", "hit"))
        val none = listOf(branch("in", "\"a\", \"b\"", "other", negate = true))
        assertEquals(listOf("hit"), traceFor("b", oneOf))
        assertEquals(emptyList<String>(), traceFor("z", oneOf))
        assertEquals(listOf("other"), traceFor("z", none))
        assertEquals(emptyList<String>(), traceFor("a", none))
    }

    @Test fun `operandes - variable, calcul et valeur d'une autre variable`() = runTest {
        trace.clear()
        run(
            matchStep("\$V", listOf(branch("==", "\$LIMIT * 2", "double"))),
            variables = listOf(Variable("V", "20"), Variable("LIMIT", "10")),
        )
        assertEquals(listOf("double"), trace)
        trace.clear()
        run(matchStep("\$V", listOf(branch("==", "\$OTHER", "same"))), variables = listOf(Variable("V", "x"), Variable("OTHER", "x")))
        assertEquals(listOf("same"), trace)
    }

    @Test fun `le sujet peut etre une expression`() = runTest {
        trace.clear()
        run(matchStep("lower(\$V)", listOf(branch("==", "\"stop\"", "stopped"))), variables = listOf(Variable("V", "STOP")))
        assertEquals(listOf("stopped"), trace)
        trace.clear()
        run(matchStep("\$A + \$B", listOf(branch("==", "7", "seven"))), variables = listOf(Variable("A", "3"), Variable("B", "4")))
        assertEquals(listOf("seven"), trace)
    }

    @Test fun `operateurs texte - contains startsWith endsWith matches`() = runTest {
        val v = "hello world"
        assertEquals(listOf("y"), traceFor(v, listOf(branch("contains", "\"lo wo\"", "y"))))
        assertEquals(emptyList<String>(), traceFor(v, listOf(branch("contains", "\"xyz\"", "y"))))
        assertEquals(listOf("y"), traceFor(v, listOf(branch("startsWith", "\"hello\"", "y"))))
        assertEquals(emptyList<String>(), traceFor(v, listOf(branch("startsWith", "\"world\"", "y"))))
        assertEquals(listOf("y"), traceFor(v, listOf(branch("endsWith", "\"world\"", "y"))))
        assertEquals(listOf("y"), traceFor(v, listOf(branch("matches", "\"h.*d\"", "y"))))
        assertEquals(emptyList<String>(), traceFor(v, listOf(branch("matches", "\"hello\"", "y")))) // tout le texte
        assertEquals(listOf("y"), traceFor("ref-42", listOf(branch("matches", "\"ref-[0-9]+\"", "y"))))
    }

    @Test fun `isEmpty - vide ou espaces, et son inverse`() = runTest {
        assertEquals(listOf("empty"), traceFor("", listOf(branch("isEmpty", null, "empty"))))
        assertEquals(listOf("empty"), traceFor("   ", listOf(branch("isEmpty", null, "empty"))))
        assertEquals(emptyList<String>(), traceFor("x", listOf(branch("isEmpty", null, "empty"))))
        assertEquals(listOf("filled"), traceFor("x", listOf(branch("isEmpty", null, "filled", negate = true))))
    }

    @Test fun `expression libre - if else if sans valeur comparee`() = runTest {
        suspend fun go(a: String, b: String): List<String> {
            trace.clear()
            run(
                matchStep(
                    cases = listOf(branch("expression", "\$A > 3 && \$B < 2", "both"), branch("expression", "\$A > 3", "a-only")),
                    default = listOf(say("neither")),
                ),
                variables = listOf(Variable("A", a), Variable("B", b)),
            )
            return trace.toList()
        }
        assertEquals(listOf("both"), go("5", "1"))
        assertEquals(listOf("a-only"), go("5", "9"))
        assertEquals(listOf("neither"), go("1", "9"))
    }

    // ------------------------------------------------------------------ break / continuer
    @Test fun `break false - les cases suivants sont evalues aussi`() = runTest {
        val cases = listOf(
            branch("==", "5", "a", breakAfter = false),
            branch(">=", "1", "b"), // break par défaut : coupe ici
            branch(">", "0", "c"),
        )
        assertEquals(listOf("a", "b"), traceFor("5", cases))
    }

    @Test fun `break true explicite et par defaut sont equivalents`() = runTest {
        assertEquals(listOf("a"), traceFor("1", listOf(branch("==", "1", "a", breakAfter = true), branch("==", "1", "b"))))
        assertEquals(listOf("a"), traceFor("1", listOf(branch("==", "1", "a"), branch("==", "1", "b"))))
    }

    @Test fun `un case qui ne correspond pas ne coupe jamais la suite`() = runTest {
        assertEquals(listOf("b"), traceFor("2", listOf(branch("==", "1", "a", breakAfter = true), branch("==", "2", "b"))))
    }

    @Test fun `tous les cases en continuer - tous ceux qui correspondent s'executent`() = runTest {
        val cases = listOf(
            branch(">", "0", "positive", breakAfter = false),
            branch("expression", "\$MATCH % 2 == 0", "even", breakAfter = false),
            branch(">", "100", "huge", breakAfter = false),
        )
        assertEquals(listOf("positive", "even"), traceFor("4", cases))
    }

    @Test fun `les cases suivants voient les variables modifiees par les blocs precedents`() = runTest {
        trace.clear()
        run(
            matchStep(
                "\$V",
                listOf(
                    caseStep("==", "1", listOf(setStep("FLAG", "1")), breakAfter = false),
                    branch("expression", "\$FLAG == 1", "flag seen"),
                ),
            ),
            variables = listOf(Variable("V", "1")),
        )
        assertEquals(listOf("flag seen"), trace)
    }

    @Test fun `la valeur comparee est figee - un bloc qui modifie la variable d'origine ne change pas les tests suivants`() = runTest {
        trace.clear()
        run(
            matchStep(
                "\$V",
                listOf(
                    caseStep("==", "1", listOf(setStep("V", "2"), say("first")), breakAfter = false),
                    branch("==", "1", "second"),
                ),
            ),
            variables = listOf(Variable("V", "1")),
        )
        assertEquals(listOf("first", "second"), trace)
    }

    // ------------------------------------------------------------------ Sinon
    @Test fun `Sinon s'execute si aucun case ne correspond`() = runTest {
        assertEquals(listOf("else"), traceFor("9", listOf(branch("==", "1", "a")), listOf(say("else"))))
    }

    @Test fun `Sinon ne s'execute pas si un case a correspondu, meme en continuer`() = runTest {
        assertEquals(listOf("a"), traceFor("1", listOf(branch("==", "1", "a", breakAfter = false)), listOf(say("else"))))
        assertEquals(listOf("a"), traceFor("1", listOf(branch("==", "1", "a")), listOf(say("else"))))
    }

    @Test fun `un case qui correspond avec un bloc vide compte comme correspondant`() = runTest {
        assertEquals(emptyList<String>(), traceFor("1", listOf(caseStep("==", "1")), listOf(say("else"))))
    }

    @Test fun `match sans cases execute Sinon`() = runTest {
        assertEquals(listOf("else"), traceFor("1", emptyList(), listOf(say("else"))))
    }

    // ------------------------------------------------------------------ sortie et événements
    @Test fun `sortie - numeros des cases executes, default ou none`() = runTest {
        val one = matchStep("\$V", listOf(branch("==", "1", "a"), branch("==", "2", "b")))
        assertEquals("2", run(one, variables = listOf(Variable("V", "2"))).outputOf(one))
        val several = matchStep("\$V", listOf(branch(">", "0", "a", breakAfter = false), branch("==", "9", "b"), branch(">", "5", "c")))
        assertEquals("1,3", run(several, variables = listOf(Variable("V", "7"))).outputOf(several))
        val withDefault = matchStep("\$V", listOf(branch("==", "1", "a")), listOf(say("d")))
        assertEquals("default", run(withDefault, variables = listOf(Variable("V", "7"))).outputOf(withDefault))
        val nothing = matchStep("\$V", listOf(branch("==", "1", "a")))
        assertEquals("none", run(nothing, variables = listOf(Variable("V", "7"))).outputOf(nothing))
    }

    @Test fun `apres un break les cases restants ne sont meme pas evalues`() = runTest {
        val m = matchStep("\$V", listOf(branch("==", "1", "a"), branch("==", "1", "b"), branch("==", "1", "c")))
        val events = run(m, variables = listOf(Variable("V", "1")))
        assertEquals(1, events.filterIsInstance<ExecutionEvent.StepStarted>().count { it.serviceId == "case" })
        assertEquals(listOf("break"), events.filterIsInstance<ExecutionEvent.StepSucceeded>().filter { it.stepId in m.slots["cases"]!!.map { c -> c.id } }.map { it.output })
    }

    @Test fun `chaque case evalue annonce skipped, matched ou break`() = runTest {
        val cases = listOf(branch("==", "9", "a"), branch(">", "0", "b", breakAfter = false), branch(">", "1", "c"))
        val events = run(matchStep("\$V", cases), variables = listOf(Variable("V", "5")))
        val byCase = events.filterIsInstance<ExecutionEvent.StepSucceeded>().filter { it.stepId in cases.map { c -> c.id } }
        assertEquals(listOf("skipped", "matched", "break"), byCase.map { it.output })
    }

    @Test fun `Started compte les cases et leurs blocs`() = runTest {
        val events = run(matchStep("\$V", listOf(branch("==", "1", "a"), branch("==", "2", "b")), listOf(say("d"))), variables = listOf(Variable("V", "1")))
        assertEquals(ExecutionEvent.Started(1 + 2 + 2 + 1), events.first()) // match + 2 cases + 2 say + 1 say (Sinon)
    }

    // ------------------------------------------------------------------ $MATCH
    @Test fun `MATCH vaut la valeur comparee dans les blocs et dans Sinon, puis disparait`() = runTest {
        trace.clear()
        run(
            matchStep("\$V", listOf(caseStep("==", "1", listOf(peek()), breakAfter = false), caseStep("==", "2", listOf(peek()))), listOf(peek())),
            peek(),
            variables = listOf(Variable("V", "1")),
        )
        assertEquals(listOf("MATCH=1", "MATCH=null"), trace)
        trace.clear()
        run(matchStep("\$V", listOf(caseStep("==", "1", listOf(peek()))), listOf(peek())), variables = listOf(Variable("V", "7")))
        assertEquals(listOf("MATCH=7"), trace) // Sinon voit aussi la valeur comparée
    }

    @Test fun `MATCH masque puis restaure une globale homonyme`() = runTest {
        trace.clear()
        run(
            matchStep("\$V", listOf(caseStep("==", "1", listOf(peek())))), peek(),
            variables = listOf(Variable("V", "1"), Variable("MATCH", "orig")),
        )
        assertEquals(listOf("MATCH=1", "MATCH=orig"), trace)
    }

    @Test fun `deux match imbriques - chacun voit sa propre valeur`() = runTest {
        trace.clear()
        val inner = matchStep("\"inner\"", listOf(caseStep("==", "\"inner\"", listOf(peek()))))
        run(
            matchStep(
                "\"outer\"",
                listOf(
                    caseStep("==", "\"outer\"", listOf(peek(), inner, peek()), breakAfter = false),
                    caseStep("==", "\"outer\"", listOf(peek())),
                ),
            ),
        )
        assertEquals(listOf("MATCH=outer", "MATCH=inner", "MATCH=outer", "MATCH=outer"), trace)
    }

    @Test fun `un match dans une boucle est reevalue a chaque tour`() = runTest {
        trace.clear()
        run(
            loopStep(
                times = "4", index = "I",
                body = listOf(matchStep("\$I", listOf(branch("==", "1", "one"), branch("in", "2, 3", "mid")), listOf(say("other")))),
            ),
        )
        assertEquals(listOf("one", "mid", "mid", "other"), trace)
    }

    // ------------------------------------------------------------------ erreurs d'exécution
    @Test fun `l'echec d'un bloc remonte en cascade case puis match`() = runTest {
        val events = run(matchStep("\$V", listOf(caseStep("==", "1", listOf(step("boom"))))), say("after"), variables = listOf(Variable("V", "1")))
        val failed = events.filterIsInstance<ExecutionEvent.StepFailed>()
        assertEquals(listOf(false, true, true), failed.map { it.nested }) // feuille, case, match
        assertEquals(ExecutionEvent.Finished(false), events.last())
        assertTrue(trace.isEmpty()) // « after » n'a pas tourné
    }

    @Test fun `operateur inconnu`() = runTest {
        val error = run(matchStep("\$V", listOf(branch("~=", "1", "x"))), variables = listOf(Variable("V", "1"))).failure()
        assertTrue(error is InvalidParameterException)
        assertTrue(error.message!!.contains("valeur autorisée"))
    }

    @Test fun `nombre d'operandes incorrect`() = runTest {
        val error = run(matchStep("\$V", listOf(branch("between", "1", "x"))), variables = listOf(Variable("V", "1"))).failure()
        assertTrue(error.message!!.contains("attend 2"))
        assertTrue(run(matchStep("\$V", listOf(branch("isEmpty", "1", "x"))), variables = listOf(Variable("V", "1"))).failure().message!!.contains("aucune valeur"))
    }

    @Test fun `operande sans comparaison avec expression`() = runTest {
        val error = run(matchStep(cases = listOf(branch("expression", "1 + 2", "x")))).failure()
        assertTrue(error is InvalidParameterException)
        assertTrue(error.message!!.contains("vrai ou faux"))
    }

    @Test fun `syntaxe invalide dans les operandes ou le sujet`() = runTest {
        assertTrue(run(matchStep("\$V", listOf(branch("==", "1 +", "x"))), variables = listOf(Variable("V", "1"))).failure() is InvalidParameterException)
        assertTrue(run(matchStep("1 +", listOf(branch("==", "1", "x")))).failure() is InvalidParameterException)
    }

    @Test fun `variable non definie dans le sujet ou un operande`() = runTest {
        assertTrue(run(matchStep("\$ABSENT", listOf(branch("==", "1", "x")))).failure() is UnresolvedVariableException)
        assertTrue(run(matchStep("\$V", listOf(branch("==", "\$ABSENT", "x"))), variables = listOf(Variable("V", "1"))).failure() is UnresolvedVariableException)
    }

    @Test fun `un case hors d'un match echoue clairement`() = runTest {
        val error = run(branch("==", "1", "x")).failure()
        assertTrue(error is ServiceUnavailableException)
        assertTrue(error.message!!.contains("doit être placé"))
    }

    @Test fun `un autre service dans Cases echoue (contourne la validation)`() = runTest {
        val error = run(matchStep("\$V", listOf(say("intrus"))), variables = listOf(Variable("V", "1"))).failure()
        assertTrue(error is InvalidParameterException)
        assertTrue(error.message!!.contains("Case"))
    }

    // ------------------------------------------------------------------ validation statique
    @Test fun `un match valide ne produit aucun probleme`() {
        val m = matchStep("\$V", listOf(branch("==", "1", "a"), branch("between", "2, 5", "b"), branch("in", "\"x\", \"y\"", "c")), listOf(say("d")))
        assertEquals(emptyList<String>(), issues(m, variables = listOf(Variable("V", "1"))).map { it.message })
    }

    @Test fun `MATCH est visible dans les cases, leurs blocs et Sinon, pas apres`() {
        val usesMatch = step("say", params = mapOf("p" to "\$MATCH"))
        val inside = matchStep(
            "\$V",
            listOf(caseStep("expression", "\$MATCH > 3", listOf(usesMatch)), caseStep("==", "\$MATCH + 1", listOf(usesMatch))),
            listOf(usesMatch),
        )
        assertEquals(emptyList<String>(), errors(inside, variables = listOf(Variable("V", "1"))))
        assertTrue(errors(inside, usesMatch, variables = listOf(Variable("V", "1"))).any { it.contains("\$MATCH") })
    }

    @Test fun `match sans case est un avertissement non bloquant`() {
        val found = issues(matchStep("\$V", default = listOf(say("d"))), variables = listOf(Variable("V", "1")))
        assertTrue(found.any { it.warning && it.message.contains("aucun case") })
        assertTrue(found.none { !it.warning })
    }

    @Test fun `valeur comparee obligatoire sauf avec l'operateur expression`() {
        assertTrue(errors(matchStep(cases = listOf(branch("==", "1", "a")))).any { it.contains("subject") })
        assertTrue(errors(matchStep(cases = listOf(branch(null, "1", "a")))).any { it.contains("subject") }) // opérateur par défaut ==
        assertEquals(emptyList<String>(), errors(matchStep(cases = listOf(branch("expression", "1 < 2", "a")))))
    }

    @Test fun `seuls des Case sont admis dans Cases`() {
        assertTrue(errors(matchStep("1", listOf(say("intrus")))).any { it.contains("ne peut contenir que des steps") })
    }

    @Test fun `operandes - arite, syntaxe, variables, regex, operateur`() {
        val v = listOf(Variable("V", "1"))
        fun errs(case: ServiceCall) = errors(matchStep("\$V", listOf(case)), variables = v)
        assertTrue(errs(branch("between", "1", "x")).any { it.contains("attend 2") })
        assertTrue(errs(branch("==", null, "x")).any { it.contains("attend 1") })
        assertTrue(errs(branch("==", "1, 2", "x")).any { it.contains("attend 1") })
        assertTrue(errs(branch("isEmpty", "1", "x")).any { it.contains("aucune valeur") })
        assertTrue(errs(branch("in", "1, ", "x")).any { it.contains("Expression invalide") })
        assertTrue(errs(branch("==", "\$ABSENT", "x")).any { it.contains("ABSENT") })
        assertTrue(errs(branch("matches", "\"[\"", "x")).any { it.contains("Expression régulière invalide") })
        assertTrue(errs(branch("~=", "1", "x")).any { it.contains("Valeur invalide pour operator") })
        assertEquals(emptyList<String>(), errs(branch("in", "1, 2, \$V", "x")))
        assertEquals(emptyList<String>(), errs(branch("matches", "\"[0-9]+\"", "x")))
    }

    // ------------------------------------------------------------------ éditeur : où le Case a le droit d'aller
    @Test fun `case est un service enfant, match un service autonome`() {
        assertFalse(CaseService(clock).standalone)
        assertTrue(MatchService(clock).standalone)
        assertEquals(setOf("case"), MatchService(clock).slots.first { it.name == "cases" }.accepts)
    }

    @Test fun `deplacer un service - Cases n'accepte que des Case, et Case n'a pas le droit d'aller ailleurs`() {
        val caseA = branch("==", "1", "a")
        val caseB = branch("==", "2", "b")
        val plain = say("plain")
        val m1 = matchStep("\$V", listOf(caseA), listOf(say("d1")))
        val m2 = matchStep("\$V", listOf(caseB), listOf(say("d2")))
        val tree = listOf(plain, m1, m2)
        val slotsOf = { id: String -> registry.find(id)?.slots.orEmpty() }
        val standalone = { id: String -> registry.find(id)?.standalone != false }

        fun targets(moved: ServiceCall) = StepTree.moveTargets(tree, moved.id, slotsOf, standalone) { it }.map { it.parentId to it.slot }

        val forPlain = targets(plain)
        assertTrue(null to null !in forPlain)                       // déjà à la racine
        assertTrue(m1.id to "default" in forPlain && m2.id to "default" in forPlain)
        assertTrue(forPlain.none { it.second == "cases" })          // jamais dans « Cases »

        val forCase = targets(caseA)
        assertTrue(forCase.none { it.first == null })               // jamais à la racine
        assertEquals(listOf(m2.id to "cases"), forCase.filter { it.second == "cases" }) // seulement un autre match
        assertTrue(forCase.none { it.second == "default" })
    }

    // ------------------------------------------------------------------ démo livrée avec l'application
    @Test fun `la demo set et match est valide et se deroule comme annonce`() = runTest {
        val demo = SampleActivities.matchDemo().single()
        assertEquals(emptyList<Any>(), ActivityValidator.validate(demo, registry))
        val events = engine.run(demo).toList()
        assertTrue(events.ok())
        assertEquals(
            listOf("First", "Two or three", "Two or three", "Even number", "Something else: 5", "Total is 15"),
            spoken,
        )
    }
}
