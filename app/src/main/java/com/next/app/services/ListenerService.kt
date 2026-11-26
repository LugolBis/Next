package com.next.app.services

import android.Manifest
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import com.next.app.core.service.ExecutionContext
import com.next.app.core.service.InvalidParameterException
import com.next.app.core.service.NextService
import com.next.app.core.service.ParamSpec
import com.next.app.core.service.ParamType
import com.next.app.core.service.PermissionDeniedException
import com.next.app.core.service.ServiceParams
import com.next.app.core.service.ServiceResult
import com.next.app.core.service.ServiceTimeoutException
import com.next.app.core.service.ServiceUnavailableException
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withTimeoutOrNull
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.time.Duration.Companion.seconds

/**
 * Service `listener` : écoute le micro jusqu'à entendre un mot-clé (par défaut « next »).
 *
 * Deux façons de l'utiliser :
 *  - dans une activity : [execute] suspend jusqu'à la détection (ou le timeout) ;
 *  - en code Kotlin : [detections] expose un `Flow` qui émet à **chaque** détection.
 *
 * Implémentation : `SpeechRecognizer` relancé en boucle (reconnaissance « continue » simulée),
 * avec résultats partiels pour réagir dès que le mot est prononcé.
 * Limite connue : certains appareils jouent un bip à chaque redémarrage du recognizer.
 */
@Singleton
class ListenerService @Inject constructor(
    @ApplicationContext private val appContext: Context,
) : NextService {

    override val id = "listener"
    override val displayName = "Listener"
    override val description = "Écoute le micro jusqu'à entendre un mot-clé (par défaut « next »)."
    override val requiredPermissions = listOf(Manifest.permission.RECORD_AUDIO)
    override val parameters = listOf(
        ParamSpec("keyword", ParamType.STRING, required = false, defaultValue = "next", description = "Mot à détecter"),
        ParamSpec("language", ParamType.STRING, required = false, defaultValue = "en-US", description = "Langue de reconnaissance (ex. en-US, fr-FR)"),
        ParamSpec("timeoutSeconds", ParamType.INT, required = false, defaultValue = "0", description = "Abandon après N secondes (0 = attendre indéfiniment)"),
        ParamSpec("preferOffline", ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Préférer la reconnaissance hors-ligne si disponible"),
    )

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val keyword = params.string("keyword").trim()
        if (keyword.isEmpty()) throw InvalidParameterException("keyword", "ne peut pas être vide")
        val timeout = params.int("timeoutSeconds")

        val detection = detections(keyword, params.string("language"), params.boolean("preferOffline"))
        val heard = if (timeout > 0) {
            withTimeoutOrNull(timeout.seconds) { detection.first() }
        } else {
            detection.first()
        }
        return ServiceResult.Success(
            output = heard ?: throw ServiceTimeoutException("Mot « $keyword » non détecté en $timeout s"),
        )
    }

    /**
     * Flux de détections : émet la phrase reconnue qui contient [keyword]. Le micro n'est actif que
     * tant que le flux est collecté ; l'annulation du collecteur détruit le `SpeechRecognizer`.
     */
    fun detections(
        keyword: String,
        language: String = "en-US",
        preferOffline: Boolean = false,
    ): Flow<String> = callbackFlow {
        if (!SpeechRecognizer.isRecognitionAvailable(appContext)) {
            throw ServiceUnavailableException("Reconnaissance vocale indisponible sur cet appareil (services Google manquants ?).")
        }
        val matcher = Regex("\\b${Regex.escape(keyword)}\\b", RegexOption.IGNORE_CASE)
        val recognizer = SpeechRecognizer.createSpeechRecognizer(appContext)
        val handler = Handler(Looper.getMainLooper())
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, preferOffline)
            putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, appContext.packageName)
        }

        var hitInSession = false // évite d'émettre deux fois pour la même phrase (partiel puis final)

        /** (Re)démarre l'écoute, éventuellement après un court délai. */
        fun listen(delayMs: Long = 0) {
            handler.removeCallbacksAndMessages(null)
            handler.postDelayed({
                hitInSession = false
                if (isActive) recognizer.startListening(intent)
            }, delayMs)
        }

        /** Émet si [bundle] contient le mot-clé ; renvoie vrai si une détection vient d'être émise. */
        fun inspect(bundle: Bundle?): Boolean {
            if (hitInSession) return false
            val hit = bundle?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                ?.firstOrNull { matcher.containsMatchIn(it) }
                ?: return false
            hitInSession = true
            trySend(hit)
            return true
        }

        recognizer.setRecognitionListener(object : RecognitionListener {
            override fun onPartialResults(partialResults: Bundle?) {
                if (inspect(partialResults)) {
                    recognizer.cancel()
                    listen(300)
                }
            }

            override fun onResults(results: Bundle?) {
                inspect(results)
                listen()
            }

            override fun onError(error: Int) {
                when (error) {
                    // Silence ou phrase non comprise : situation normale, on réécoute.
                    SpeechRecognizer.ERROR_NO_MATCH,
                    SpeechRecognizer.ERROR_SPEECH_TIMEOUT -> listen()
                    SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> {
                        recognizer.cancel()
                        listen(500)
                    }
                    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS ->
                        close(PermissionDeniedException(Manifest.permission.RECORD_AUDIO))
                    else -> close(
                        ServiceUnavailableException("Erreur de reconnaissance vocale (code $error). Vérifiez la connexion ou installez le pack de langue hors-ligne."),
                    )
                }
            }

            override fun onReadyForSpeech(params: Bundle?) = Unit
            override fun onBeginningOfSpeech() = Unit
            override fun onRmsChanged(rmsdB: Float) = Unit
            override fun onBufferReceived(buffer: ByteArray?) = Unit
            override fun onEndOfSpeech() = Unit
            override fun onEvent(eventType: Int, params: Bundle?) = Unit
        })

        listen()
        awaitClose {
            handler.removeCallbacksAndMessages(null)
            recognizer.destroy()
        }
    }.flowOn(Dispatchers.Main.immediate) // SpeechRecognizer exige le thread principal
}
