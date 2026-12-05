package com.next.app.ui.editor

import androidx.lifecycle.SavedStateHandle
import com.next.app.core.model.ServiceCall
import com.next.app.core.registry.ServiceRegistry
import com.next.app.core.service.DownloadOutcome
import com.next.app.core.service.DownloadableResource
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.NextService
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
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

/** Un service qui propose les ressources calculées par [offers] (appelée pour chaque étape). */
private class OfferingService(
    private val offers: (ServiceCall, Map<String, String>) -> List<DownloadableResource>,
) : NextService {
    override val id = "offering"
    override val displayName = "Offering"
    override val description = ""
    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult = ServiceResult.Success()
    override suspend fun optionalDownloads(call: ServiceCall, globals: Map<String, String>) = offers(call, globals)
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

    private suspend fun ActivityEditorViewModel.isPersisted() = repository.get(state.value.draft.id) != null

    @Test fun `un service qui n'implemente pas optionalDownloads n'en propose aucune`() = runTest {
        assertTrue(PlainService().optionalDownloads(ServiceCall(serviceId = "plain"), emptyMap()).isEmpty())
    }

    @Test fun `sans ressource manquante Enregistrer enregistre directement`() = runTest {
        val viewModel = editor(PlainService(), steps = listOf("plain"))
        viewModel.save()

        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
        assertFalse(viewModel.state.value.checkingDownloads)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `une ressource manquante ouvre la pop-up et n'enregistre pas encore`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack()) }, steps = listOf("offering"))
        viewModel.save()

        val prompt = viewModel.state.value.downloadPrompt
        assertNotNull(prompt)
        assertEquals(listOf("pack:fr"), prompt!!.items.map { it.key })
        assertFalse(viewModel.state.value.saved)
        assertFalse(viewModel.state.value.checkingDownloads)
        assertFalse(viewModel.isPersisted())
        assertEquals(0, downloads)
    }

    @Test fun `la meme ressource reclamee par deux etapes n'est proposee qu'une fois`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack()) }, steps = listOf("offering", "offering"))
        viewModel.save()

        assertEquals(1, viewModel.state.value.downloadPrompt!!.items.size)
    }

    @Test fun `le service recoit les variables globales de l'activity`() = runTest {
        var received: Map<String, String>? = null
        val viewModel = editor(OfferingService { _, globals -> received = globals; emptyList() }, steps = listOf("offering"))
        viewModel.addVariable()
        viewModel.updateVariable(0, "LANG", "fr-FR")
        viewModel.save()

        assertEquals(mapOf("LANG" to "fr-FR"), received)
    }

    @Test fun `un telechargement reussi enregistre et ferme la pop-up`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack()) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.startDownloads()

        assertEquals(1, downloads)
        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `Plus tard enregistre sans rien telecharger`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack()) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.saveAnyway()

        assertEquals(0, downloads)
        assertTrue(viewModel.state.value.saved)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `un echec garde la pop-up ouverte puis Reessayer aboutit`() = runTest {
        var fail = true
        val flaky = pack { if (fail) throw ServiceUnavailableException("Réseau indisponible") else DownloadOutcome.COMPLETED }
        val viewModel = editor(OfferingService { _, _ -> listOf(flaky) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.startDownloads()

        val prompt = viewModel.state.value.downloadPrompt!!
        assertEquals(DownloadStatus.Failed("Réseau indisponible"), prompt.items.single().status)
        assertFalse(prompt.running)
        assertFalse(viewModel.state.value.saved)

        fail = false
        viewModel.startDownloads()

        assertEquals(2, downloads)
        assertTrue(viewModel.state.value.saved)
    }

    @Test fun `apres un echec Enregistrer quand meme enregistre`() = runTest {
        val broken = pack { throw ServiceUnavailableException("Réseau indisponible") }
        val viewModel = editor(OfferingService { _, _ -> listOf(broken) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.startDownloads()
        viewModel.saveAnyway()

        assertTrue(viewModel.state.value.saved)
        assertTrue(viewModel.isPersisted())
    }

    @Test fun `un telechargement planifie laisse la pop-up ouverte jusqu'a Enregistrer`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack { DownloadOutcome.SCHEDULED }) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.startDownloads()

        assertEquals(DownloadStatus.Scheduled, viewModel.state.value.downloadPrompt!!.items.single().status)
        assertFalse(viewModel.state.value.saved)

        viewModel.saveAnyway()
        assertTrue(viewModel.state.value.saved)
    }

    @Test fun `fermer la pop-up n'enregistre rien et un nouveau clic la rouvre`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> listOf(pack()) }, steps = listOf("offering"))
        viewModel.save()
        viewModel.dismissDownloadPrompt()

        assertNull(viewModel.state.value.downloadPrompt)
        assertFalse(viewModel.state.value.saved)
        assertFalse(viewModel.isPersisted())

        viewModel.save()
        assertNotNull(viewModel.state.value.downloadPrompt)
    }

    @Test fun `un controle qui plante n'empeche pas d'enregistrer`() = runTest {
        val viewModel = editor(OfferingService { _, _ -> error("boum") }, steps = listOf("offering"))
        viewModel.save()

        assertTrue(viewModel.state.value.saved)
        assertNull(viewModel.state.value.downloadPrompt)
    }
}
