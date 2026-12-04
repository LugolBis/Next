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
import com.next.app.core.time.Timestamps
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.withTimeoutOrNull
import java.time.Clock
import java.time.Instant
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.time.Duration.Companion.seconds

/** Mot-clé détecté : [phrase] reconnue et [at], l'instant exact de la détection. */
data class Detection(val phrase: String, val at: Instant)

/**
 * Service `listener` : écoute le micro jusqu'à entendre un mot-clé (par défaut « next ») et renvoie en
 * **output** le timestamp de la détection (heure Europe/Paris par défaut) : nommez la variable de sortie
 * (ex. `T_DETECT`) pour l'exploiter ensuite.
 *
 * **Arrière-plan** : ce service déclare `requiresForeground = true` ; toute activity qui le contient est
 * exécutée sous le Foreground Service `run/RunForegroundService` (type `microphone`, notification
 * persistante, wake lock partiel) et continue donc écran éteint/verrouillé.
 *
 * Précision : le timestamp est pris dans le callback de `SpeechRecognizer` au moment où le mot apparaît
 * dans les résultats (partiels ou finaux). Il suit la prononciation avec la latence du moteur de
 * reconnaissance (quelques centaines de ms), il ne marque pas le début acoustique du mot.
 *
 * Utilisable aussi en code Kotlin : [detections] émet à **chaque** détection.
 * Limite connue : certains appareils jouent un bip à chaque redémarrage du recognizer.
 */
@Singleton
class ListenerService @Inject constructor(
    @ApplicationContext private val appContext: Context,
    private val clock: Clock,
) : NextService {

    override val id = "listener"
    override val displayName = "Listener"
    override val description = "Écoute le micro jusqu'à entendre un mot-clé (« next ») et renvoie l'heure de détection (ex. T_DETECT)."
    override val requiredPermissions = listOf(Manifest.permission.RECORD_AUDIO)
    override val requiresForeground = true
    override val parameters = listOf(
        ParamSpec("keyword", ParamType.STRING, required = false, defaultValue = "next", description = "Mot à détecter"),
        ParamSpec("language", ParamType.STRING, required = false, defaultValue = "en-US", description = "Langue de reconnaissance (ex. en-US, fr-FR)"),
        ParamSpec("timeoutSeconds", ParamType.INT, required = false, defaultValue = "0", description = "Abandon après N secondes (0 = attendre indéfiniment)"),
        ParamSpec("preferOffline", ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Préférer la reconnaissance hors-ligne si disponible"),
    ) + Timestamps.OUTPUT_PARAMS

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val keyword = params.string("keyword").trim()
        if (keyword.isEmpty()) throw InvalidParameterException("keyword", "ne peut pas être vide")
        val timeout = params.int("timeoutSeconds")
        // Validés avant d'écouter : une erreur de format ne doit pas se découvrir après l'attente.
        val format = Timestamps.parseFormat(params.string("format"))
        val zone = Timestamps.parseZone(params.string("zone"))

        val detection = detections(keyword, params.string("language"), params.boolean("preferOffline"))
        val heard: Detection? =
            if (timeout > 0) withTimeoutOrNull(timeout.seconds) { detection.first() } else detection.first()
        if (heard == null) throw ServiceTimeoutException("Mot « $keyword » non détecté en $timeout s")

        return ServiceResult.Success(output = Timestamps.format(heard.at, format, zone))
    }

    /**
     * Flux de détections. Le micro n'est actif que tant que le flux est collecté ; l'annulation du
     * collecteur détruit le `SpeechRecognizer`.
     */
    fun detections(
        keyword: String,
        language: String = "en-US",
        preferOffline: Boolean = false,
    ): Flow<Detection> = callbackFlow {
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
            val phrase = bundle?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)
                ?.firstOrNull { matcher.containsMatchIn(it) }
                ?: return false
            val at = clock.instant() // instant exact de la détection (pris avant toute autre opération)
            hitInSession = true
            trySend(Detection(phrase, at))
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
                    
                    SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED,
                    SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE -> close(
                        ServiceUnavailableException(
                            "Le pack de langue hors ligne est manquant. " +
                            "Veuillez le télécharger dans les paramètres de reconnaissance vocale."
                        )
                    )

                    SpeechRecognizer.ERROR_CLIENT, SpeechRecognizer.ERROR_SERVER -> {
                        createFreshRecognizer()
                        listen()
                    }
                    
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

    private fun createFreshRecognizer(): SpeechRecognizer {
        recognizer?.destroy()
        return SpeechRecognizer.createSpeechRecognizer(appContext).also {
            it.setRecognitionListener(listener)
            recognizer = it
        }
    }
}
