package com.next.app.services

import android.Manifest
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.ModelDownloadListener
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import androidx.annotation.RequiresApi
import androidx.core.content.ContextCompat
import com.next.app.core.engine.VariableResolver
import com.next.app.core.model.ServiceCall
import com.next.app.core.service.DownloadCheck
import com.next.app.core.service.DownloadCheckError
import com.next.app.core.service.DownloadOutcome
import com.next.app.core.service.DownloadableResource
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
import com.next.app.core.service.StepCheck
import com.next.app.core.service.UnresolvedVariableException
import com.next.app.core.time.Timestamps
import dagger.hilt.android.qualifiers.ApplicationContext
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.awaitClose
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.callbackFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.flowOn
import kotlinx.coroutines.isActive
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import java.time.Clock
import java.time.Instant
import java.util.Locale
import javax.inject.Inject
import javax.inject.Singleton
import kotlin.coroutines.resume
import kotlin.coroutines.resumeWithException
import kotlin.time.Duration.Companion.seconds

/** Mot-clé détecté : [phrase] reconnue et [at], l'instant exact de la détection. */
data class Detection(val phrase: String, val at: Instant)

/**
 * Moteur de reconnaissance vocale du Listener (paramètre `engine`).
 *
 * Le choix compte pour les packs de langue : seul le recognizer **sur l'appareil** accepte qu'une application liste
 * (`checkRecognitionSupport`) et télécharge (`triggerModelDownload`) ses packs. Le service par défaut du téléphone
 * (souvent l'app Google) répond `ERROR_CANNOT_CHECK_SUPPORT` : il gère ses packs dans ses propres réglages.
 */
enum class ListenerEngine(val value: String) {
    /** `on_device` si `preferOffline` est vrai et que l'appareil en a un, sinon `system`. */
    AUTO("auto"),
    /** Recognizer sur l'appareil (`createOnDeviceSpeechRecognizer`, Android 12+) : toujours hors-ligne, packs gérables par Next. */
    ON_DEVICE("on_device"),
    /** Service de reconnaissance par défaut du système (`createSpeechRecognizer`) : packs gérés par ses propres réglages. */
    SYSTEM("system"),
    ;

    companion object {
        /** Moteur désigné par [raw] (insensible à la casse) ; vide ou `null` → [AUTO] ; valeur inconnue → `null`. */
        fun parse(raw: String?): ListenerEngine? {
            val text = raw?.trim().orEmpty()
            if (text.isEmpty()) return AUTO
            return entries.firstOrNull { it.value.equals(text, ignoreCase = true) }
        }
    }
}

/** Résultat du contrôle du pack de reconnaissance vocale hors-ligne d'une langue sur cet appareil. */
sealed interface LanguagePackStatus {
    /** Installé : la reconnaissance hors-ligne est possible. */
    data object Installed : LanguagePackStatus

    /** Pris en charge hors-ligne mais pas encore installé : [ListenerService.downloadLanguagePack] sait l'obtenir. */
    data object Downloadable : LanguagePackStatus

    /** Langue reconnue (en ligne, ou par une variante régionale) mais sans pack hors-ligne à installer. */
    data object NothingToDownload : LanguagePackStatus

    /** Contrôle sans objet ou non concluant (Android < 13, service qui répond sans aucune liste) : rien à dire. */
    data object Unknown : LanguagePackStatus

    /** Le contrôle a détecté un problème, avec le détail à montrer à l'utilisateur. */
    class Failed(val error: DownloadCheckError) : LanguagePackStatus
}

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
 * **Moteur et pack de langue** : le paramètre `engine` ([ListenerEngine]) choisit le recognizer. Avec `on_device`
 * (ou `auto` quand `preferOffline` est vrai et que l'appareil en a un), la reconnaissance est hors-ligne et exige le
 * pack de la langue : à l'enregistrement d'une activity, ce service propose de le télécharger s'il manque
 * ([optionalDownloads] → pop-up de l'éditeur), via [downloadLanguagePack] (Android 14+). Avec `system`, le service par
 * défaut du téléphone gère ses packs lui-même : rien n'est contrôlé.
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
        ParamSpec("language", ParamType.STRING, required = false, defaultValue = DEFAULT_LANGUAGE, description = "Langue de reconnaissance (ex. en-US, fr-FR)"),
        ParamSpec("timeoutSeconds", ParamType.INT, required = false, defaultValue = "0", description = "Abandon après N secondes (0 = attendre indéfiniment)"),
        ParamSpec("preferOffline", ParamType.BOOLEAN, required = false, defaultValue = "false", description = "Préférer la reconnaissance hors-ligne si disponible"),
        ParamSpec("engine", ParamType.STRING, required = false, defaultValue = ListenerEngine.AUTO.value, description = "Moteur : auto, on_device (hors-ligne, packs de langue gérés par Next) ou system (service par défaut du téléphone)"),
    ) + Timestamps.OUTPUT_PARAMS

    override fun validate(call: ServiceCall): List<StepCheck> {
        val raw = call.params["engine"]?.trim().orEmpty()
        // Une valeur contenant `$` est une variable : inconnue à l'édition, vérifiée à l'exécution.
        return if (raw.isNotEmpty() && '$' !in raw && ListenerEngine.parse(raw) == null) {
            listOf(StepCheck("Paramètre « engine » invalide : « $raw » (valeurs possibles : auto, on_device, system)."))
        } else {
            emptyList()
        }
    }

    override suspend fun execute(context: ExecutionContext, params: ServiceParams): ServiceResult {
        val keyword = params.string("keyword").trim()
        if (keyword.isEmpty()) throw InvalidParameterException("keyword", "ne peut pas être vide")
        val timeout = params.int("timeoutSeconds")
        // Validés avant d'écouter : une erreur de format ne doit pas se découvrir après l'attente.
        val format = Timestamps.parseFormat(params.string("format"))
        val zone = Timestamps.parseZone(params.string("zone"))

        val engine = ListenerEngine.parse(params.string("engine"))
            ?: throw InvalidParameterException("engine", "valeurs possibles : auto, on_device, system")

        val detection = detections(keyword, params.string("language"), params.boolean("preferOffline"), engine)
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
        language: String = DEFAULT_LANGUAGE,
        preferOffline: Boolean = false,
        engine: ListenerEngine = ListenerEngine.AUTO,
    ): Flow<Detection> = callbackFlow {
        val active = effectiveEngine(engine, preferOffline) // jamais AUTO : le même pour l'écoute, le contrôle et le téléchargement
        if (active == ListenerEngine.ON_DEVICE) {
            if (!onDeviceAvailable) {
                throw ServiceUnavailableException(
                    "Aucun recognizer sur l'appareil (Android 12+ et services Google requis). " +
                        "Réglez le paramètre « engine » sur « system » ou « auto ».",
                )
            }
        } else if (!SpeechRecognizer.isRecognitionAvailable(appContext)) {
            throw ServiceUnavailableException("Reconnaissance vocale indisponible sur cet appareil (services Google manquants ?).")
        }
        val matcher = Regex("\\b${Regex.escape(keyword)}\\b", RegexOption.IGNORE_CASE)
        var recognizer = createRecognizer(active)
        lateinit var listener: RecognitionListener // affecté plus bas ; lu par createFreshRecognizer()
        val handler = Handler(Looper.getMainLooper())
        val intent = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
            putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            putExtra(RecognizerIntent.EXTRA_LANGUAGE, language)
            putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, preferOffline || active == ListenerEngine.ON_DEVICE)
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

        /** Remplace le recognizer (après une erreur client/serveur) par une instance neuve, branchée sur le même listener. */
        fun createFreshRecognizer() {
            recognizer.destroy()
            recognizer = createRecognizer(active).also { it.setRecognitionListener(listener) }
        }

        listener = object : RecognitionListener {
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
                            if (active == ListenerEngine.ON_DEVICE) {
                                "Le pack de langue hors ligne est manquant. " +
                                    "Ouvrez l'activity dans l'éditeur et enregistrez-la : Next proposera de le télécharger."
                            } else {
                                "Le pack de langue hors ligne est manquant. " +
                                    "Veuillez le télécharger dans les paramètres de reconnaissance vocale."
                            },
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
        }
        recognizer.setRecognitionListener(listener)

        listen()
        awaitClose {
            handler.removeCallbacksAndMessages(null)
            recognizer.destroy()
        }
    }.flowOn(Dispatchers.Main.immediate) // SpeechRecognizer exige le thread principal

    // --- Moteur de reconnaissance ----------------------------------------------------------------------------------

    /** Moteur réellement utilisé pour [requested] et [preferOffline] : jamais [ListenerEngine.AUTO]. */
    fun effectiveEngine(requested: ListenerEngine, preferOffline: Boolean): ListenerEngine = when (requested) {
        ListenerEngine.AUTO -> if (preferOffline && onDeviceAvailable) ListenerEngine.ON_DEVICE else ListenerEngine.SYSTEM
        else -> requested
    }

    /** Un recognizer sur l'appareil existe (Android 12+ et service de reconnaissance sur l'appareil installé). */
    private val onDeviceAvailable: Boolean
        get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S && SpeechRecognizer.isOnDeviceRecognitionAvailable(appContext)

    /** Crée le recognizer de [engine] (déjà résolu, donc ni `AUTO`). Thread principal obligatoire. */
    private fun createRecognizer(engine: ListenerEngine): SpeechRecognizer =
        if (engine == ListenerEngine.ON_DEVICE && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            SpeechRecognizer.createOnDeviceSpeechRecognizer(appContext)
        } else {
            SpeechRecognizer.createSpeechRecognizer(appContext)
        }

    // --- Pack de langue hors-ligne -------------------------------------------------------------------------------

    /**
     * Contrôle le pack de langue de l'étape [call] (voir [NextService.optionalDownloads]).
     *
     * Lit `language` (défaut `en-US`), `preferOffline` et `engine`, `$variable` globale résolue ; si l'un dépend de la
     * sortie d'une autre étape, il est inconnu à l'édition : rien n'est dit. Seul le recognizer **sur l'appareil** est
     * contrôlé (voir [ListenerEngine]) : avec `system`, ou `auto` sans `preferOffline`, il n'y a rien à vérifier.
     * Résultat :
     *  - pack absent et téléchargeable (Android 14+) → la ressource à proposer ;
     *  - problème → l'erreur, avec un `code` parmi les `ERR_*` de ce service (voir [checkLanguageSupport]) ;
     *  - sinon → [DownloadCheck.NONE].
     */
    override suspend fun optionalDownloads(call: ServiceCall, globals: Map<String, String>): DownloadCheck {
        val settings = try {
            packSettings(call, globals)
        } catch (e: UnresolvedVariableException) {
            null
        } ?: return DownloadCheck.NONE // variable inconnue à l'édition, ou `engine` invalide (validate() le signale déjà)

        if (effectiveEngine(settings.engine, settings.preferOffline) != ListenerEngine.ON_DEVICE) return DownloadCheck.NONE

        return when (val status = checkLanguageSupport(settings.tag)) {
            is LanguagePackStatus.Failed -> DownloadCheck.failed(status.error)
            // Sous Android 14 on ne propose pas ce qu'on ne sait pas obtenir (voir downloadLanguagePack).
            is LanguagePackStatus.Downloadable ->
                if (canDownloadLanguagePacks) DownloadCheck.of(languagePackResource(settings.tag)) else DownloadCheck.NONE
            else -> DownloadCheck.NONE
        }
    }

    private class PackSettings(val tag: String, val engine: ListenerEngine, val preferOffline: Boolean)

    /** Réglages utiles au contrôle ; `null` si `engine` est invalide. Lance [UnresolvedVariableException]. */
    private fun packSettings(call: ServiceCall, globals: Map<String, String>): PackSettings? {
        val engine = ListenerEngine.parse(resolvedParam(call, "engine", globals)) ?: return null
        return PackSettings(
            tag = resolvedParam(call, "language", globals) ?: DEFAULT_LANGUAGE,
            engine = engine,
            preferOffline = resolvedParam(call, "preferOffline", globals).equals("true", ignoreCase = true),
        )
    }

    /** Paramètre [name] de [call], `$variables` globales résolues ; `null` si absent ou vide. */
    private fun resolvedParam(call: ServiceCall, name: String, globals: Map<String, String>): String? =
        call.params[name]?.takeIf { it.isNotBlank() }
            ?.let { VariableResolver.resolve(it, globals).trim() }
            ?.takeIf { it.isNotEmpty() }

    private fun languagePackResource(tag: String): DownloadableResource {
        val name = Locale.forLanguageTag(tag.replace('_', '-')).getDisplayName(Locale.FRENCH).ifBlank { tag }
        return DownloadableResource(
            key = "listener:language:${normalizeTag(tag)}",
            title = "Reconnaissance vocale : $name",
            description = "Pack de langue hors-ligne ($tag) : permet d'écouter sans connexion.",
            download = { onProgress -> downloadLanguagePack(tag, onProgress) },
        )
    }

    /**
     * Contrôle le pack hors-ligne de [languageTag] (ex. `fr-FR`) auprès du recognizer **sur l'appareil**. Ne lance
     * jamais d'exception ; les problèmes sont rendus dans [LanguagePackStatus.Failed] avec un code stable :
     *  - `listener.language_invalid` ([DownloadCheckError.Kind.INVALID_PARAMETER], paramètre `language`) : code de langue illisible ;
     *  - `listener.language_unsupported` ([DownloadCheckError.Kind.INVALID_PARAMETER], paramètre `language`) : aucun pack pour cette langue sur l'appareil ;
     *  - `listener.on_device_unavailable` ([DownloadCheckError.Kind.INVALID_PARAMETER], paramètre `engine`) : pas de recognizer sur l'appareil ;
     *  - `listener.check_unsupported` ([DownloadCheckError.Kind.INVALID_PARAMETER], paramètre `engine`) : ce recognizer ne sait pas lister ses packs ;
     *  - `listener.check_timeout` ([DownloadCheckError.Kind.CHECK_FAILED]) : le service n'a pas répondu dans [SUPPORT_CHECK_TIMEOUT] ;
     *  - `listener.check_failed` ([DownloadCheckError.Kind.CHECK_FAILED]) : le service a répondu par une erreur.
     * Peut être appelée depuis n'importe quel thread.
     */
    suspend fun checkLanguageSupport(languageTag: String): LanguagePackStatus {
        val wanted = normalizeTag(languageTag)
        if (wanted == "und") {
            return LanguagePackStatus.Failed(
                DownloadCheckError(
                    kind = DownloadCheckError.Kind.INVALID_PARAMETER,
                    message = "« $languageTag » n'est pas un code de langue valide (exemples : fr-FR, en-US).",
                    code = ERR_LANGUAGE_INVALID,
                    param = "language",
                ),
            )
        }
        if (!onDeviceAvailable) {
            return LanguagePackStatus.Failed(
                DownloadCheckError(
                    kind = DownloadCheckError.Kind.INVALID_PARAMETER,
                    message = "Aucun recognizer sur l'appareil (Android 12+ et services Google requis). " +
                        "Réglez le paramètre « engine » sur « system » ou « auto ».",
                    code = ERR_ON_DEVICE_UNAVAILABLE,
                    param = "engine",
                ),
            )
        }
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU) return LanguagePackStatus.Unknown // API de contrôle : Android 13+

        return when (val query = querySupport(languageTag)) {
            is SupportQuery.Timeout -> LanguagePackStatus.Failed(
                DownloadCheckError(
                    kind = DownloadCheckError.Kind.CHECK_FAILED,
                    message = "Le service de reconnaissance vocale n'a pas répondu en ${SUPPORT_CHECK_TIMEOUT.inWholeSeconds} s. " +
                        "Impossible de savoir si le pack de langue est installé.",
                    code = ERR_CHECK_TIMEOUT,
                ),
            )
            is SupportQuery.Error -> LanguagePackStatus.Failed(supportCheckError(query.code))
            is SupportQuery.Success -> classify(languageTag, wanted, query)
        }
    }

    private fun classify(languageTag: String, wanted: String, query: SupportQuery.Success): LanguagePackStatus {
        val everything = query.installed + query.supported + query.online
        return when {
            query.installed.any { normalizeTag(it) == wanted } -> LanguagePackStatus.Installed
            // Prise en charge mais « à télécharger avant usage » (doc de getSupportedOnDeviceLanguages) : le seul cas
            // où un téléchargement a un sens.
            query.supported.any { normalizeTag(it) == wanted } -> LanguagePackStatus.Downloadable
            // Le service n'a listé aucune langue : impossible de conclure, on ne l'accuse de rien.
            everything.isEmpty() -> LanguagePackStatus.Unknown
            everything.any { sameLanguage(it, wanted) } -> LanguagePackStatus.NothingToDownload
            else -> LanguagePackStatus.Failed(
                DownloadCheckError(
                    kind = DownloadCheckError.Kind.INVALID_PARAMETER,
                    message = "Aucun pack pour la langue « $languageTag » sur le recognizer de l'appareil. " +
                        "Choisissez une autre langue, ou réglez « engine » sur « system » pour la reconnaissance par défaut.",
                    code = ERR_LANGUAGE_UNSUPPORTED,
                    param = "language",
                ),
            )
        }
    }

    private fun supportCheckError(code: Int) = when (code) {
        // Le recognizer sur l'appareil lui-même refuse : seul l'utilisateur peut changer de moteur.
        SpeechRecognizer.ERROR_CANNOT_CHECK_SUPPORT -> DownloadCheckError(
            kind = DownloadCheckError.Kind.INVALID_PARAMETER,
            message = "Le recognizer sur l'appareil de ce téléphone ne permet pas de vérifier les packs de langue. " +
                "Réglez « engine » sur « system » pour utiliser le service de reconnaissance par défaut.",
            code = ERR_CHECK_UNSUPPORTED,
            param = "engine",
        )
        else -> DownloadCheckError(
            kind = DownloadCheckError.Kind.CHECK_FAILED,
            message = "Le service de reconnaissance vocale a échoué à vérifier les packs de langue (code $code).",
            code = ERR_CHECK_FAILED,
        )
    }

    /**
     * Télécharge le pack hors-ligne de [languageTag] pour le recognizer **sur l'appareil** et **suspend jusqu'à
     * l'issue** : [DownloadOutcome.COMPLETED] (installé) ou [DownloadOutcome.SCHEDULED] (planifié par le système, ex.
     * attente du Wi-Fi : il continue sans nous). [onProgress] reçoit le pourcentage (0..100) sur le thread principal.
     *
     * L'annulation de la coroutine interrompt la demande et détruit le `SpeechRecognizer`.
     *
     * Android 14+ uniquement : le suivi (`ModelDownloadListener`) n'existe pas avant. À l'API 33, seul
     * `triggerModelDownload(Intent)` existe, sans retour : détruire le recognizer juste après pourrait perdre la
     * demande, d'où ce refus explicite plutôt qu'un téléchargement dont on ne saurait rien.
     *
     * @throws ServiceUnavailableException si la version d'Android ou le service de reconnaissance ne le permettent
     *   pas, ou si le téléchargement échoue (message destiné à l'utilisateur).
     */
    suspend fun downloadLanguagePack(languageTag: String, onProgress: (Int) -> Unit = {}): DownloadOutcome {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            throw ServiceUnavailableException(
                "Le téléchargement d'un pack de langue nécessite Android 14 ou plus récent. " +
                    "Installez-le dans les paramètres de reconnaissance vocale de l'appareil.",
            )
        }
        if (!onDeviceAvailable) {
            throw ServiceUnavailableException("Aucun recognizer sur l'appareil (Android 12+ et services Google requis).")
        }
        // SpeechRecognizer exige le thread principal.
        return withContext(Dispatchers.Main.immediate) { triggerDownload(languageTag, report = onProgress) }
    }

    /** Crée le recognizer, lance le téléchargement et attend son issue ; le `finally` s'exécute aussi sur annulation. */
    @RequiresApi(Build.VERSION_CODES.UPSIDE_DOWN_CAKE)
    private suspend fun triggerDownload(languageTag: String, report: (Int) -> Unit): DownloadOutcome {
        val recognizer = createRecognizer(ListenerEngine.ON_DEVICE)
        try {
            return suspendCancellableCoroutine<DownloadOutcome> { continuation ->
                recognizer.triggerModelDownload(
                    languagePackIntent(languageTag),
                    ContextCompat.getMainExecutor(appContext),
                    object : ModelDownloadListener {
                        override fun onProgress(completedPercent: Int) = report(completedPercent.coerceIn(0, 100))

                        override fun onSuccess() {
                            if (continuation.isActive) continuation.resume(DownloadOutcome.COMPLETED)
                        }

                        // Planifié (ex. attente du Wi-Fi) : on n'attend pas, le système s'en charge.
                        override fun onScheduled() {
                            if (continuation.isActive) continuation.resume(DownloadOutcome.SCHEDULED)
                        }

                        override fun onError(error: Int) {
                            if (continuation.isActive) {
                                continuation.resumeWithException(ServiceUnavailableException(downloadErrorMessage(languageTag, error)))
                            }
                        }
                    },
                )
            }
        } finally {
            recognizer.destroy()
        }
    }

    /** `checkRecognitionSupport` (API 33) : listes de langues, erreur du service, ou délai [SUPPORT_CHECK_TIMEOUT] dépassé. */
    @RequiresApi(Build.VERSION_CODES.TIRAMISU)
    private suspend fun querySupport(languageTag: String): SupportQuery =
        withContext(Dispatchers.Main.immediate) {
            withTimeoutOrNull(SUPPORT_CHECK_TIMEOUT) {
                val recognizer = createRecognizer(ListenerEngine.ON_DEVICE)
                try {
                    suspendCancellableCoroutine<SupportQuery> { continuation ->
                        recognizer.checkRecognitionSupport(
                            languagePackIntent(languageTag),
                            ContextCompat.getMainExecutor(appContext),
                            object : RecognitionSupportCallback {
                                override fun onSupportResult(recognitionSupport: RecognitionSupport) {
                                    if (continuation.isActive) {
                                        continuation.resume(
                                            SupportQuery.Success(
                                                installed = recognitionSupport.installedOnDeviceLanguages,
                                                supported = recognitionSupport.supportedOnDeviceLanguages,
                                                online = recognitionSupport.onlineLanguages,
                                            ),
                                        )
                                    }
                                }

                                override fun onError(error: Int) {
                                    if (continuation.isActive) continuation.resume(SupportQuery.Error(error))
                                }
                            },
                        )
                    }
                } finally {
                    recognizer.destroy()
                }
            } ?: SupportQuery.Timeout
        }

    /** Même intent pour interroger et télécharger : le modèle visé doit être identique. */
    private fun languagePackIntent(languageTag: String) = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
        putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        putExtra(RecognizerIntent.EXTRA_LANGUAGE, languageTag)
        putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
        putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, appContext.packageName)
    }

    /** `fr_fr` / `FR-fr` / `fr-FR` désignent la même langue : comparaison sur la forme BCP 47 canonique. */
    private fun normalizeTag(tag: String): String = Locale.forLanguageTag(tag.trim().replace('_', '-')).toLanguageTag()

    /** Même langue, la région n'étant comparée que si [wanted] en précise une (`fr` correspond à `fr-FR` et `fr-CA`). */
    private fun sameLanguage(listed: String, wanted: String): Boolean {
        val a = Locale.forLanguageTag(listed.trim().replace('_', '-'))
        val b = Locale.forLanguageTag(wanted)
        return a.language == b.language && (b.country.isEmpty() || a.country == b.country)
    }

    private fun downloadErrorMessage(languageTag: String, error: Int): String = when (error) {
        SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT ->
            "Téléchargement impossible : connexion indisponible. Réessayez une fois connecté."
        SpeechRecognizer.ERROR_LANGUAGE_NOT_SUPPORTED, SpeechRecognizer.ERROR_LANGUAGE_UNAVAILABLE ->
            "Le pack hors-ligne de la langue « $languageTag » n'est pas disponible."
        SpeechRecognizer.ERROR_TOO_MANY_REQUESTS ->
            "Trop de demandes de téléchargement en cours. Réessayez dans un instant."
        SpeechRecognizer.ERROR_CANNOT_LISTEN_TO_DOWNLOAD_EVENTS ->
            "Le service de reconnaissance de cet appareil ne permet pas de suivre le téléchargement. " +
                "Installez le pack dans les paramètres de reconnaissance vocale."
        else -> "Échec du téléchargement du pack de langue (code $error)."
    }

    /** Même seuil que la garde de [downloadLanguagePack] : sous Android 14, on ne propose pas ce qu'on ne sait pas obtenir. */
    private val canDownloadLanguagePacks: Boolean
        get() = Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE

    private companion object {
        const val DEFAULT_LANGUAGE = "en-US"

        // Codes d'erreur stables du contrôle de pack de langue (voir checkLanguageSupport).
        const val ERR_LANGUAGE_INVALID = "listener.language_invalid"
        const val ERR_LANGUAGE_UNSUPPORTED = "listener.language_unsupported"
        const val ERR_ON_DEVICE_UNAVAILABLE = "listener.on_device_unavailable"
        const val ERR_CHECK_UNSUPPORTED = "listener.check_unsupported"
        const val ERR_CHECK_TIMEOUT = "listener.check_timeout"
        const val ERR_CHECK_FAILED = "listener.check_failed"

        /** Au-delà, le contrôle est abandonné (« échec passager ») : il ne doit jamais bloquer l'enregistrement. */
        val SUPPORT_CHECK_TIMEOUT = 4.seconds
    }
}

/** Réponse brute de `checkRecognitionSupport`, sans type d'API récente dans les signatures. */
private sealed interface SupportQuery {
    class Success(
        val installed: List<String>,
        val supported: List<String>,
        val online: List<String>,
    ) : SupportQuery

    /** Code d'erreur `SpeechRecognizer.ERROR_*`. */
    class Error(val code: Int) : SupportQuery

    data object Timeout : SupportQuery
}
