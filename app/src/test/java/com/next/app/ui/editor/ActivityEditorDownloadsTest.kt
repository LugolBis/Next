package com.next.app.ui.editor

import androidx.lifecycle.SavedStateHandle
import com.next.app.core.model.ServiceCall
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.DownloadCheck
import com.next.app.core.service.DownloadCheckError
import com.next.app.core.service.DownloadCheckError.Kind
import com.next.app.core.service.DownloadOutcome
import com.next.app.core.service.DownloadableResource
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.PermissionDeniedException
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceTimeoutException
import com.next.app.core.service.ServiceUnavailableException
import com.next.app.testutil.InMemoryActivityRepository
import com.next.app.ui.navigation.NEW_ACTIVITY_ID
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.UnconfinedTestDispatcher
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test

/** Un service qui n'implémente PAS `optionalDownloads` : l'optionnel doit rester sans effet. */
private class PlainService : NextService {
    override val id = "plain"
    override val displayName = "Plain"
    override val description = ""
    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult = ServiceResult.Success()
}

/** Un service dont le contrôle est entièrement piloté par [check] (appelé pour chaque étape). */
private class OfferingService(
    private val check: (ServiceCall, Map<String, String>) -> DownloadCheck,
) : NextService {
    override val id = "offering"
    override val displayName = "Offering"
    override val description = ""
    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult = ServiceResult.Success()
    override suspend fun optionalDownloads(call: ServiceCall, globals: Map<String, String>) = check(call, globals)
}

@OptIn(ExperimentalCoroutinesApi::class)
class ActivityEditorDownloadsTest {
    private val repository = InMemoryActivityRepository()
    private var downloads = 0

    @Before fun setUp() = Dispatchers.setMain(UnconfinedTestDispatcher())

    @After fun tearDown() = Dispatchers.resetMain()

    private fun pack(key: String = "pack:fr", outcome: suspend () -> DownloadOutcome = { DownloadOutcome.COMPLETED }) =
        DownloadableResource(key = key, title = "Pack $key") { onProgress ->
            downloads++
            onProgress(50)
            outcome()
        }

    private fun problem(
        kind: Kind = Kind.INVALID_PARAMETER,
        message: String = "Langue invalide",
        code: String? = "listener.language_invalid",
        param: String? = "language",
    ) = DownloadCheckError(kind = kind, message = message, code = code, param = param)

    /** Éditeur avec une étape par identifiant de [steps] et le nom « Test » (donc enregistrable). */
    private fun editor(vararg services: NextService, steps: List<String>): ActivityEditorViewModel {
        val viewModel = ActivityEditorViewModel(
            SavedStateHandle(mapOf("id" to NEW_ACTIVITY_ID)),
            repository,
            ServiceRegistry(services.toSet()),
        )
        viewModel.setName("Test")
        steps.forEach { viewModel.addStep(null, null, it) }
        return viewModel
    }

    private fun offering(check: (ServiceCall, Map<String, String>) -> DownloadCheck) =
        editor(OfferingService(check), steps = listOf("offering"))

    private suspend fun ActivityEditorViewModel.isPersisted() = repository.get(state.value.draft.id) != null

    // --- Contrat par défaut ---------------------------------------------------------------------------------------

    @Test fun `un service qui n'implemente pas optionalDownloads ne signale rien`() = runTest {
        val check = PlainService().optionalDownloads(ServiceCall(serviceId = "plain"), emptyMap())
        assertTrue(check.resources.isEmpty())
        assertTrue(check.errors.isEmpty())
    }

    @Test fun `une exception de controle est convertie en erreur differenciee`() {
        val invalid = DownloadCheckError.from(InvalidParameterException("language", "vide"))
        assertEquals(Kind.INVALID_PARAMETER, invalid.kind)
        assertEquals("language", invalid.param)
        assertFalse(invalid.retryable)

        assertEquals(Kind.UNAVAILABLE, DownloadCheckError.from(ServiceUnavailableException("absent")).kind)
        assertEquals(Kind.UNAVAILABLE, DownloadCheckError.from(PermissionDeniedException("RECORD_AUDIO")).kind)
        assertFalse(DownloadCheckError.from(ServiceUnavailableException("absent")).retryable)

        val timeout = DownloadCheckError.from(ServiceTimeoutException("trop lent"))
        assertEquals(Kind.CHECK_FAILED, timeout.kind)
        assertTrue(timeout.retryable)

        val unexpected = DownloadCheckError.from(IllegalStateException("boum"))
        assertEquals(Kind.UNEXPECTED, unexpected.kind)
        assertTrue(unexpected.retryable)
        assertTrue(unexpected.message.contains("boum"))
    }

    // --- Ressources à télécharger ---------------------------------------------------------------------------------

    @Test fun `sans ressource manquante Enregistrer enregistre directement`() = runTest {
        val viewModel = editor(PlainService(), steps = listOf("plain"))
        viewModel.save()

        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
        assertFalse(viewModel.state.value.checkingDownloads)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `une ressource manquante ouvre la pop-up et n'enregistre pas encore`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.of(pack()) }
        viewModel.save()

        val prompt = viewModel.state.value.downloadPrompt
        assertNotNull(prompt)
        assertEquals(listOf("pack:fr"), prompt!!.items.map { it.key })
        assertTrue(prompt.issues.isEmpty())
        assertFalse(viewModel.state.value.saved)
        assertFalse(viewModel.state.value.checkingDownloads)
        assertFalse(viewModel.isPersisted())
        assertEquals(0, downloads)
    }

    @Test fun `la meme ressource reclamee par deux etapes n'est proposee qu'une fois`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> DownloadCheck.of(pack()) }, steps = listOf("offering", "offering"))
        viewModel.save()

        assertEquals(1, viewModel.state.value.downloadPrompt!!.items.size)
    }

    @Test fun `le service recoit les variables globales de l'activity`() = runTest {
        var received: Map<String, String>? = null
        val viewModel = offering { _, globals -> received = globals; DownloadCheck.NONE }
        viewModel.addVariable()
        viewModel.updateVariable(0, "LANG", "fr-FR")
        viewModel.save()

        assertEquals(mapOf("LANG" to "fr-FR"), received)
    }

    @Test fun `un telechargement reussi enregistre et ferme la pop-up`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.of(pack()) }
        viewModel.save()
        viewModel.startDownloads()

        assertEquals(1, downloads)
        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `Plus tard enregistre sans rien telecharger`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.of(pack()) }
        viewModel.save()
        viewModel.saveAnyway()

        assertEquals(0, downloads)
        assertTrue(viewModel.state.value.saved)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `un echec de telechargement garde la pop-up ouverte puis Reessayer aboutit`() = runTest {
        var fail = true
        val flaky = pack { if (fail) throw ServiceUnavailableException("Réseau indisponible") else DownloadOutcome.COMPLETED }
        val viewModel = offering { _, _ -> DownloadCheck.of(flaky) }
        viewModel.save()
        viewModel.startDownloads()

        val prompt = viewModel.state.value.downloadPrompt!!
        assertEquals(DownloadStatus.Failed("Réseau indisponible"), prompt.items.single().status)
        assertFalse(prompt.running)
        assertFalse(viewModel.state.value.saved)

        fail = false
        viewModel.retry() // des téléchargements ont échoué : Réessayer les relance

        assertEquals(2, downloads)
        assertTrue(viewModel.state.value.saved)
    }

    @Test fun `apres un echec Enregistrer quand meme enregistre`() = runTest {
        val broken = pack { throw ServiceUnavailableException("Réseau indisponible") }
        val viewModel = offering { _, _ -> DownloadCheck.of(broken) }
        viewModel.save()
        viewModel.startDownloads()
        viewModel.saveAnyway()

        assertTrue(viewModel.state.value.saved)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `un telechargement planifie laisse la pop-up ouverte jusqu'a Enregistrer`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.of(pack { DownloadOutcome.SCHEDULED }) }
        viewModel.save()
        viewModel.startDownloads()

        assertEquals(DownloadStatus.Scheduled, viewModel.state.value.downloadPrompt!!.items.single().status)
        assertFalse(viewModel.state.value.saved)

        viewModel.saveAnyway()
        assertTrue(viewModel.state.value.saved)
    }

    @Test fun `fermer la pop-up n'enregistre rien et un nouveau clic la rouvre`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.of(pack()) }
        viewModel.save()
        viewModel.dismissDownloadPrompt()

        assertNull(viewModel.state.value.downloadPrompt)
        assertFalse(viewModel.state.value.saved)
        assertFalse(viewModel.isPersisted())

        viewModel.save()
        assertNotNull(viewModel.state.value.downloadPrompt)
    }

    // --- Erreurs du contrôle --------------------------------------------------------------------------------------

    @Test fun `une erreur de controle ouvre la pop-up avec son detail et n'enregistre pas`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.failed(problem()) }
        viewModel.save()

        val prompt = viewModel.state.value.downloadPrompt
        assertNotNull(prompt)
        assertTrue(prompt!!.items.isEmpty())
        val issue = prompt.issues.single()
        assertEquals("Offering", issue.source) // nom du service
        assertEquals(Kind.INVALID_PARAMETER, issue.error.kind)
        assertEquals("listener.language_invalid", issue.error.code)
        assertEquals("language", issue.error.param)
        assertEquals("Langue invalide", issue.error.message)
        assertFalse(viewModel.state.value.saved)
        assertFalse(viewModel.isPersisted())
    }

    @Test fun `une erreur n'empeche jamais d'enregistrer`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.failed(problem()) }
        viewModel.save()
        viewModel.saveAnyway()

        assertTrue(viewModel.state.value.saved)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `Corriger ferme la pop-up sans enregistrer`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck.failed(problem()) }
        viewModel.save()
        viewModel.dismissDownloadPrompt()

        assertNull(viewModel.state.value.downloadPrompt)
        assertFalse(viewModel.state.value.saved)
    }

    @Test fun `une exception levee par le service est affichee comme erreur et non avalee`() = runTest {
        val viewModel = offering { _, _ -> error("boum") }
        viewModel.save()

        val issue = viewModel.state.value.downloadPrompt!!.issues.single()
        assertEquals(Kind.UNEXPECTED, issue.error.kind)
        assertTrue(issue.error.message.contains("boum"))
        assertFalse(viewModel.state.value.saved)

        viewModel.saveAnyway()
        assertTrue(viewModel.state.value.saved)
    }

    @Test fun `ressources et erreurs coexistent dans la meme pop-up`() = runTest {
        val viewModel = offering { _, _ -> DownloadCheck(listOf(pack()), listOf(problem(Kind.CHECK_FAILED, code = "x", param = null))) }
        viewModel.save()

        val prompt = viewModel.state.value.downloadPrompt!!
        assertEquals(1, prompt.items.size)
        assertEquals(1, prompt.issues.size)
    }

    @Test fun `des erreurs identiques sur plusieurs etapes ne sont affichees qu'une fois`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> DownloadCheck.failed(problem()) }, steps = listOf("offering", "offering"))
        viewModel.save()

        assertEquals(1, viewModel.state.value.downloadPrompt!!.issues.size)
    }

    @Test fun `Reessayer relance le controle et enregistre quand le probleme a disparu`() = runTest {
        var calls = 0
        val viewModel = offering { _, _ ->
            calls++
            if (calls == 1) DownloadCheck.failed(problem(Kind.CHECK_FAILED, "Pas de réponse", "listener.check_timeout", null))
            else DownloadCheck.NONE
        }
        viewModel.save()
        assertTrue(viewModel.state.value.downloadPrompt!!.issues.single().error.retryable)

        viewModel.retry()

        assertEquals(2, calls)
        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
    }

    @Test fun `Reessayer remet a jour la pop-up si le probleme persiste`() = runTest {
        var calls = 0
        val viewModel = offering { _, _ ->
            calls++
            DownloadCheck.failed(problem(Kind.CHECK_FAILED, "Essai $calls", "listener.check_timeout", null))
        }
        viewModel.save()
        viewModel.retry()

        val prompt = viewModel.state.value.downloadPrompt!!
        assertFalse(prompt.checking)
        assertEquals("Essai 2", prompt.issues.single().error.message)
        assertFalse(viewModel.state.value.saved)
    }

    @Test fun `telechargements termines mais erreur signalee n'enregistrent pas tout seuls`() = runTest {
        var fixed = false
        val viewModel = offering { _, _ ->
            if (fixed) DownloadCheck.NONE
            else DownloadCheck(listOf(pack()), listOf(problem(Kind.CHECK_FAILED, "Autre souci", "x", null)))
        }
        viewModel.save()
        viewModel.startDownloads()

        val prompt = viewModel.state.value.downloadPrompt!!
        assertEquals(DownloadStatus.Done, prompt.items.single().status)
        assertEquals(1, prompt.issues.size)
        assertFalse(viewModel.state.value.saved)

        fixed = true
        viewModel.retry() // plus d'échec de téléchargement : relance le contrôle
        assertTrue(viewModel.state.value.saved)
    }
}
