package com.next.app.services

import android.content.Context
import android.media.AudioAttributes
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceUnavailableException
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withTimeout
import java.util.Locale
import java.util.UUID
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException

/**
 * Service `speaker` : lit un texte **en anglais** avec le moteur `TextToSpeech` d'Android
 * (voix de synthèse « Google Traduction »). Suspend jusqu'à la fin de la lecture.
 *
 * Le moteur TTS est créé paresseusement au premier appel (initialisation asynchrone attendue
 * proprement → plus d'erreur « TTS non initialisé ») puis libéré via [release].
 */
@Singleton
class SpeakerService @Inject constructor(
    @ApplicationContext private val appContext: Context,
) : NextService {

    override val id = "speaker"
    override val displayName = "Speaker"
    override val description = "Lit un texte à voix haute (synthèse vocale anglaise)."
    override val parameters = listOf(
        ParamSpec("text", ParamType.STRING, description = "Texte à lire ; peut contenir \$VARIABLE"),
        ParamSpec("speechRate", ParamType.DECIMAL, required = false, defaultValue = "1.0", description = "Vitesse de lecture (1.0 = normale)"),
    )

    private val initMutex = Mutex()
    private val speakMutex = Mutex()

    @Volatile
    private var tts: TextToSpeech? = null

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val text = params.string("text").trim()
        if (text.isEmpty()) throw InvalidParameterException("text", "le texte à lire est vide")
        val max = TextToSpeech.getMaxSpeechInputLength()
        if (text.length > max) throw InvalidParameterException("text", "texte trop long ($max caractères maximum)")
        val rate = params.double("speechRate").coerceIn(0.25, 4.0)

        val engine = engine()
        speakMutex.withLock { // un seul énoncé à la fois (un seul UtteranceProgressListener par moteur)
            engine.setSpeechRate(rate.toFloat())
            speakAndWait(engine, text)
        }
        return ServiceResult.Success()
    }

    override fun release() {
        tts?.stop()
        tts?.shutdown()
        tts = null // sera recréé au prochain appel
    }

    private suspend fun engine(): TextToSpeech =
        tts ?: initMutex.withLock { tts ?: createEngine().also { tts = it } }

    private suspend fun createEngine(): TextToSpeech {
        val status = CompletableDeferred<Int>()
        // Le callback ne reçoit que le statut : on garde l'instance ici pour éviter toute course
        // entre le retour du constructeur et l'appel du listener.
        val engine = TextToSpeech(appContext) { s -> status.complete(s) }

        val initStatus = try {
            withTimeout(INIT_TIMEOUT_MS) { status.await() }
        } catch (e: TimeoutCancellationException) {
            engine.shutdown()
            throw ServiceUnavailableException("Le moteur de synthèse vocale ne répond pas (initialisation > ${INIT_TIMEOUT_MS / 1000} s).", e)
        } catch (e: CancellationException) {
            engine.shutdown()
            throw e
        }

        if (initStatus != TextToSpeech.SUCCESS) {
            engine.shutdown()
            throw ServiceUnavailableException("Synthèse vocale indisponible (code $initStatus).")
        }
        when (engine.setLanguage(Locale.US)) {
            TextToSpeech.LANG_MISSING_DATA, TextToSpeech.LANG_NOT_SUPPORTED -> {
                engine.shutdown()
                throw ServiceUnavailableException("Voix anglaise non installée : Paramètres Android → Synthèse vocale.")
            }
            else -> Unit
        }
        engine.setAudioAttributes(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_SPEECH)
                .build(),
        )
        return engine
    }

    /** Lance la lecture et suspend jusqu'à `onDone` ; l'annulation de la coroutine arrête la voix. */
    private suspend fun speakAndWait(engine: TextToSpeech, text: String) =
        suspendCancellableCoroutine<Unit> { cont ->
            val expectedId = UUID.randomUUID().toString()

            engine.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
                override fun onStart(utteranceId: String?) = Unit

                override fun onDone(utteranceId: String?) {
                    if (utteranceId == expectedId && cont.isActive) cont.resume(Unit)
                }

                @Deprecated("Deprecated in Java")
                override fun onError(utteranceId: String?) = fail(utteranceId, -1)

                override fun onError(utteranceId: String?, errorCode: Int) = fail(utteranceId, errorCode)

                private fun fail(utteranceId: String?, code: Int) {
                    if (utteranceId == expectedId && cont.isActive) {
                        cont.resumeWithException(ServiceUnavailableException("Erreur de synthèse vocale (code $code)."))
                    }
                }
            })
            cont.invokeOnCancellation { engine.stop() }

            val code = engine.speak(text, TextToSpeech.QUEUE_FLUSH, null, expectedId)
            if (code != TextToSpeech.SUCCESS && cont.isActive) {
                cont.resumeWithException(ServiceUnavailableException("Impossible de lancer la lecture (code $code)."))
            }
        }

    private companion object {
        const val INIT_TIMEOUT_MS = 8_000L
    }
}
