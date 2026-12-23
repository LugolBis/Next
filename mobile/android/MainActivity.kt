// The whole Kotlin side of the Android build.
//
// `dx` writes this file as `dev/dioxus/main/MainActivity.kt` (see `[application] android_main_activity`
// in Dioxus.toml) and it is the only Kotlin file the project owns, so everything Android wants a class
// for lives here too: the foreground service that keeps the microphone alive with the screen off, the
// listener the speech engine reports to, the back button, the file browser, and the journal a crash is
// written into.
//
// Everything Rust calls is a `@JvmStatic` method. Four calls go the other way: `nativeStopRequested`, for
// "Arrêter" on the notification; `NextSpeech.nativeFinished`, once a text has been read;
// `MainActivity.nativeBackPressed`; and `NextFiles.nativeSettled`, once the user has picked a file.
//
// User-facing strings are in French, like the rest of the application.

package dev.dioxus.main

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.ContentValues
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.provider.Settings
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import java.lang.ref.WeakReference
import java.util.Locale

typealias BuildConfig = com.next.app.BuildConfig

/**
 * Installed before anything else in the process, so that a crash leaves a trace the user can reach.
 *
 * A phone shows "l'application s'est fermée" and keeps the reason to itself: reading it needs `adb`,
 * a cable and a computer set up for it. That is a lot to ask of someone who just wants to report a
 * bug, and without it a crash at startup is invisible from here.
 *
 * **Where the report goes matters as much as writing it.** The app's own directory under
 * `Android/data` is the natural place, and it is the wrong one: since Android 11 that tree is hidden
 * from MTP and from every file manager, so a phone plugged into a computer shows nothing there at
 * all. The report is therefore *also* published into **Download/Next**, through `MediaStore`, which
 * needs no permission from Android 10 onwards and which a cable does show.
 *
 * A line is written at every start, not only on a crash: it proves the journal itself works.
 *
 * Neither handler sees a **native** death. When the library calls `abort()`, the process is gone
 * before any code of ours can run, and the journal just stops at "Démarrage". Android does keep a
 * record of it, so the next start asks for it and writes it down: see [recordPreviousExits]. In
 * practice, after a crash that left nothing, opening the app once more is what fills the journal in.
 */
class NextApplication : android.app.Application() {
    override fun onCreate() {
        super.onCreate()
        // Proof of life, written before anything else can fail: see the note above on why an empty
        // Download/Next after a crash is itself an answer.
        try {
            record(this, "Démarrage", "Application.onCreate", "Le processus a démarré.")
        } catch (ignored: Throwable) {
        }
        try {
            recordPreviousExits(this)
        } catch (ignored: Throwable) {
        }
        val previous = Thread.getDefaultUncaughtExceptionHandler()
        Thread.setDefaultUncaughtExceptionHandler { thread, error ->
            // Never let the reporting itself replace the crash: whatever happens here, the process
            // must still die the way it was going to, through the handler that was already in place.
            try {
                record(this, "Java", thread.name, android.util.Log.getStackTraceString(error))
            } catch (ignored: Throwable) {
            }
            previous?.uncaughtException(thread, error)
        }
    }

    companion object {
        /** The name the log takes in Download/Next. Plain `.txt` so any phone will open it. */
        private const val LOG_NAME = "next-journal.txt"

        /** How much of Android's own crash record goes into the log: the file is kept under 256 KB. */
        private const val TRACE_LIMIT = 24 * 1024

        /**
         * Writes down the crashes Android recorded since the last start, each of them once.
         *
         * This is the only trace a native crash leaves. Android 11 gives the reason; Android 12 adds
         * the crash record itself, with the stack and the last lines of the system log.
         */
        private fun recordPreviousExits(context: Context) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
            val seen = context.getSharedPreferences("next-journal", Context.MODE_PRIVATE)
            val since = seen.getLong("last-exit", 0L)
            val manager = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
            val exits = manager.getHistoricalProcessExitReasons(context.packageName, 0, 5)
                .filter { it.timestamp > since }
                .sortedBy { it.timestamp }
            for (exit in exits) {
                val reason = when (exit.reason) {
                    ApplicationExitInfo.REASON_CRASH_NATIVE -> "crash natif"
                    ApplicationExitInfo.REASON_CRASH -> "exception Java"
                    ApplicationExitInfo.REASON_ANR -> "application bloquée"
                    ApplicationExitInfo.REASON_SIGNALED -> "tuée par un signal"
                    ApplicationExitInfo.REASON_LOW_MEMORY -> "mémoire insuffisante"
                    ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> "échec d'initialisation"
                    // The user closed it, an update replaced it: nothing went wrong.
                    else -> continue
                }
                val trace = try {
                    exit.traceInputStream?.use { it.readBytes() }
                } catch (ignored: Exception) {
                    null
                }
                val text = when {
                    trace == null -> "Android n'a pas conservé de trace."
                    exit.reason == ApplicationExitInfo.REASON_CRASH_NATIVE -> CrashRecord.describe(trace)
                    else -> String(trace)
                }
                val date = java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.US)
                    .format(java.util.Date(exit.timestamp))
                record(
                    context,
                    "Fermeture précédente",
                    "$reason, le $date",
                    "${exit.description ?: ""} (statut ${exit.status})\n${text.take(TRACE_LIMIT)}",
                )
            }
            exits.lastOrNull()?.let { seen.edit().putLong("last-exit", it.timestamp).apply() }
        }

        /** Appends one report to the log, newest last, keeping the file to a sane size. */
        @JvmStatic
        fun record(context: Context, kind: String, origin: String, detail: String) {
            val directory = context.getExternalFilesDir(null) ?: context.filesDir ?: return
            val file = java.io.File(directory, "crash.log")
            // A log nobody ever truncates eventually fills the directory.
            if (file.length() > 256 * 1024) {
                file.delete()
            }
            val stamp = java.text.SimpleDateFormat("yyyy-MM-dd HH:mm:ss", java.util.Locale.US)
                .format(java.util.Date())
            file.appendText(
                buildString {
                    append("\n==== $stamp · $kind · $origin ====\n")
                    append("Next ${BuildConfig.VERSION_NAME} · Android ${Build.VERSION.RELEASE} ")
                    append("(API ${Build.VERSION.SDK_INT}) · ${Build.MANUFACTURER} ${Build.MODEL} ")
                    append("· ${Build.SUPPORTED_ABIS.joinToString(",")}\n")
                    append(detail)
                    append("\n")
                },
            )
            publish(context, file.readText())
        }

        /**
         * Copies the whole log into `Download/Next/next-journal.txt` — `DIRECTORY_DOWNLOADS` is
         * spelled `Download`, singular — which is the one place a plugged-in phone actually shows.
         *
         * The row is deleted and written afresh rather than appended to: `MediaStore` would otherwise
         * hand back `next-journal (1).txt`, and the file worth reading would be whichever of a
         * growing pile happened to be newest.
         */
        private fun publish(context: Context, content: String) {
            if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
                // Before Android 10, writing outside the app's own directory needed a permission the
                // app does not ask for. On those versions `Android/data` is still visible over MTP,
                // so the copy above is already reachable.
                return
            }
            val resolver = context.contentResolver
            val collection = MediaStore.Downloads.EXTERNAL_CONTENT_URI
            val folder = Environment.DIRECTORY_DOWNLOADS + "/Next"
            try {
                resolver.delete(
                    collection,
                    "${MediaStore.MediaColumns.DISPLAY_NAME}=? AND ${MediaStore.MediaColumns.RELATIVE_PATH}=?",
                    arrayOf(LOG_NAME, "$folder/"),
                )
            } catch (ignored: Throwable) {
                // An older copy left behind is better than no new one.
            }
            val values = ContentValues().apply {
                put(MediaStore.MediaColumns.DISPLAY_NAME, LOG_NAME)
                put(MediaStore.MediaColumns.MIME_TYPE, "text/plain")
                put(MediaStore.MediaColumns.RELATIVE_PATH, folder)
            }
            val uri = resolver.insert(collection, values) ?: return
            resolver.openOutputStream(uri)?.use { it.write(content.toByteArray()) }
        }
    }
}

/**
 * Makes Android's record of a native crash readable.
 *
 * It is a protocol buffer (`Tombstone`, in AOSP's `debuggerd/proto/tombstone.proto`). Rather than bring
 * a decoder in for one message, this walks its top-level fields, keeps the four that say why the process
 * died, and prints the text they contain. The memory maps and the open files, which are most of the
 * record, are left out, and so is every thread but the one that crashed.
 */
internal object CrashRecord {
    private const val CRASHED_THREAD_ID = 6
    private const val SIGNAL = 10
    private const val ABORT_MESSAGE = 14
    private const val THREADS = 16
    private const val SYSTEM_LOG = 18

    private const val THREAD_NAME = 2
    private const val THREAD_FRAMES = 4

    fun describe(record: ByteArray): String = try {
        decode(record)
    } catch (e: RuntimeException) {
        // Not the layout expected: the text in it is still worth having.
        text(record)
    }

    private fun decode(record: ByteArray): String {
        val fields = fields(record)
        val crashed = fields.firstOrNull { it.number == CRASHED_THREAD_ID }?.value
        fun all(number: Int) = fields.filter { it.number == number }
        return section("Signal", all(SIGNAL)) +
            section("Message", all(ABORT_MESSAGE)) +
            section("Pile du thread fautif", stack(fields, crashed)) +
            section("Journal système", all(SYSTEM_LOG))
    }

    private fun section(title: String, fields: List<Field>): String {
        val text = fields.joinToString("\n") { text(it.bytes) }
        return if (text.isBlank()) "" else "-- $title\n$text\n"
    }

    /** The name and the frames of the thread that crashed; its registers and memory are left out. */
    private fun stack(record: List<Field>, crashed: Long?): List<Field> =
        record.filter { it.number == THREADS }
            // A map entry: the thread's number, then the thread.
            .map { fields(it.bytes) }
            .firstOrNull { entry -> entry.any { it.number == 1 && it.value == crashed } }
            ?.firstOrNull { it.number == 2 }
            ?.let { fields(it.bytes) }
            ?.filter { it.number == THREAD_NAME || it.number == THREAD_FRAMES }
            ?: emptyList()

    private class Field(val number: Int, val value: Long, val bytes: ByteArray)

    /** The fields of one message, without going into the messages they hold. */
    private fun fields(message: ByteArray): List<Field> {
        val found = mutableListOf<Field>()
        var at = 0
        fun varint(): Long {
            var value = 0L
            var shift = 0
            while (true) {
                val byte = message[at++].toInt()
                value = value or ((byte and 0x7f).toLong() shl shift)
                if (byte and 0x80 == 0) return value
                shift += 7
            }
        }
        while (at < message.size) {
            val tag = varint()
            val number = (tag ushr 3).toInt()
            when ((tag and 7).toInt()) {
                0 -> found += Field(number, varint(), ByteArray(0))
                1 -> at += 8
                2 -> {
                    val length = varint().toInt()
                    require(length in 0..message.size - at)
                    found += Field(number, 0, message.copyOfRange(at, at + length))
                    at += length
                }
                5 -> at += 4
                else -> throw IllegalArgumentException("wire type")
            }
        }
        return found
    }

    /** The printable runs of `bytes`, one per line, leaving out those too short to mean anything. */
    private fun text(bytes: ByteArray): String =
        String(bytes, Charsets.UTF_8).split(Regex("[\\p{Cntrl}\uFFFD]+")).filter { it.length >= 4 }.joinToString("\n")
}

/**
 * The voice of the `speaker` service: Android's `TextToSpeech`, driven from Rust.
 *
 * All of its state is touched on the main thread only, where Android delivers the engine's readiness;
 * Rust calls from any thread and hears back through [nativeFinished]. It reads one text at a time, and
 * expects no answer about one it has itself stopped.
 */
object NextSpeech {
    private class Utterance(val id: Long, val text: String, val rate: Float, val language: String)

    private val main = Handler(Looper.getMainLooper())
    private var engine: TextToSpeech? = null
    private var ready = false

    /** Asked for while the engine was still starting. */
    private var waiting: Utterance? = null

    /** Implemented in Rust. `error` is null when the text was read, or silenced on request. */
    @JvmStatic
    external fun nativeFinished(id: Long, error: String?)

    /** Reads `text`, replacing whatever was being read; the engine is started on first use. */
    @JvmStatic
    fun speak(context: Context, id: Long, text: String, rate: Float, language: String) {
        val app = context.applicationContext
        val utterance = Utterance(id, text, rate, language)
        main.post {
            try {
                if (engine != null && ready) {
                    say(utterance)
                } else {
                    waiting = utterance
                    if (engine == null) open(app)
                }
            } catch (e: Exception) {
                waiting = null
                nativeFinished(id, e.toString())
            }
        }
    }

    @JvmStatic
    fun stop() {
        main.post {
            waiting = null
            engine?.stop()
        }
    }

    /** Stops the voice and lets the engine go; the next [speak] starts another. */
    @JvmStatic
    fun release() {
        main.post { close() }
    }

    private fun open(context: Context) {
        var opened: TextToSpeech? = null
        // Posted, because with no engine to talk to the constructor reports the failure before returning.
        opened = TextToSpeech(context) { status -> main.post { started(opened, status) } }
        engine = opened
    }

    private fun started(which: TextToSpeech?, status: Int) {
        // Released while it was starting.
        if (which == null || which !== engine) return
        val utterance = waiting
        waiting = null
        if (status != TextToSpeech.SUCCESS) {
            close()
            utterance?.let { nativeFinished(it.id, "aucun moteur de synthèse vocale n'a répondu") }
            return
        }
        ready = true
        which.setOnUtteranceProgressListener(progress)
        utterance?.let { say(it) }
    }

    private fun say(utterance: Utterance) {
        val voice = engine ?: return
        val wanted = Locale.forLanguageTag(utterance.language)
        // A voice in another language beats no voice: the phone may not have the one asked for.
        val known = voice.isLanguageAvailable(wanted) >= TextToSpeech.LANG_AVAILABLE
        voice.setLanguage(if (known) wanted else Locale.getDefault())
        voice.setSpeechRate(utterance.rate)
        val queued = voice.speak(utterance.text, TextToSpeech.QUEUE_FLUSH, null, utterance.id.toString())
        if (queued != TextToSpeech.SUCCESS) {
            nativeFinished(utterance.id, "le moteur de synthèse vocale a refusé le texte")
        }
    }

    private fun close() {
        waiting = null
        ready = false
        engine?.stop()
        engine?.shutdown()
        engine = null
    }

    private val progress = object : UtteranceProgressListener() {
        override fun onStart(utteranceId: String?) {}

        override fun onDone(utteranceId: String?) = finished(utteranceId, null)

        override fun onStop(utteranceId: String?, interrupted: Boolean) = finished(utteranceId, null)

        @Deprecated("Deprecated in Java")
        override fun onError(utteranceId: String?) = finished(utteranceId, "la lecture a échoué")

        override fun onError(utteranceId: String?, errorCode: Int) =
            finished(utteranceId, "la lecture a échoué (code $errorCode)")

        private fun finished(utteranceId: String?, error: String?) {
            utteranceId?.toLongOrNull()?.let { nativeFinished(it, error) }
        }
    }
}

/**
 * Lets the user pick a file with Android's own browser: any folder, a USB key, a cloud drive that plugs
 * into it. The app is handed that one file and nothing else, so it needs no permission.
 *
 * Rust numbers its requests and hears back through [nativeSettled], once for each: with a name when it
 * worked, with an error when it did not, with neither when the user gave up. Only one browser can be open
 * at a time, so a request that finds another waiting takes its place.
 */
object NextFiles {
    private class Request(val id: Long, val content: ByteArray?)

    /** Far beyond any backup, and short of what would bring the app down: any file may be picked. */
    private const val SIZE_LIMIT = 64 * 1024 * 1024

    private val main = Handler(Looper.getMainLooper())
    private var waiting: Request? = null

    /** Implemented in Rust. */
    @JvmStatic
    external fun nativeSettled(id: Long, name: String?, content: ByteArray?, error: String?)

    /** Asks for a file to read. */
    @JvmStatic
    fun open(id: Long) = ask(Request(id, null)) {
        // Every type: a `.json` is announced as text, or as unknown data, depending on where it lives,
        // and a filter would grey out the very file the user came for.
        it.openDocument.launch(arrayOf("*/*"))
    }

    /** Asks where to write `content`, offering `name`. */
    @JvmStatic
    fun save(id: Long, name: String, content: ByteArray) = ask(Request(id, content)) {
        it.createDocument.launch(name)
    }

    private fun ask(request: Request, launch: (MainActivity) -> Unit) {
        main.post {
            waiting?.let { nativeSettled(it.id, null, null, null) }
            waiting = request
            try {
                launch(MainActivity.current?.get() ?: throw IllegalStateException("aucune fenêtre ouverte"))
            } catch (e: Exception) {
                waiting = null
                nativeSettled(request.id, null, null, "l'explorateur de fichiers ne s'est pas ouvert ($e)")
            }
        }
    }

    /** The browser closed, on the file at `uri` or on nothing. */
    fun picked(context: Context, uri: Uri?) {
        // Nothing waits when Android stopped the app behind the browser and started it again.
        val request = waiting ?: return
        waiting = null
        if (uri == null) {
            nativeSettled(request.id, null, null, null)
            return
        }
        // Not on the main thread: the file may be on a drive that has to be reached over the network.
        Thread {
            try {
                val content = request.content
                if (content == null) {
                    nativeSettled(request.id, nameOf(context, uri), read(context, uri), null)
                } else {
                    write(context, uri, content)
                    nativeSettled(request.id, nameOf(context, uri), null, null)
                }
            } catch (e: Exception) {
                nativeSettled(request.id, null, null, e.message ?: e.toString())
            }
        }.start()
    }

    private fun read(context: Context, uri: Uri): ByteArray {
        val input = context.contentResolver.openInputStream(uri) ?: throw java.io.IOException("fichier illisible")
        return input.use {
            val content = java.io.ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val count = it.read(buffer)
                if (count < 0) break
                content.write(buffer, 0, count)
                if (content.size() > SIZE_LIMIT) throw java.io.IOException("fichier trop volumineux")
            }
            content.toByteArray()
        }
    }

    private fun write(context: Context, uri: Uri, content: ByteArray) {
        // `t` empties the file first: the user may have chosen to replace a longer one.
        val output = context.contentResolver.openOutputStream(uri, "wt")
            ?: throw java.io.IOException("emplacement inaccessible")
        output.use { it.write(content) }
    }

    /** The name the user knows the file by; the address says little about it. */
    private fun nameOf(context: Context, uri: Uri): String {
        val name = try {
            context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
                if (it.moveToFirst()) it.getString(0) else null
            }
        } catch (ignored: Exception) {
            null
        }
        return name ?: uri.lastPathSegment ?: "fichier"
    }
}

/** The activity Dioxus renders into; `WryActivity` is generated by wry at build time. */
class MainActivity : WryActivity() {
    // Android wants both registered before the activity starts, hence here.
    internal val openDocument =
        registerForActivityResult(ActivityResultContracts.OpenDocument()) { NextFiles.picked(applicationContext, it) }
    internal val createDocument =
        registerForActivityResult(ActivityResultContracts.CreateDocument("application/json")) {
            NextFiles.picked(applicationContext, it)
        }

    // wry's own handling walks the web page's history, and Next has a single page.
    override val handleBackNavigation: Boolean = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        current = WeakReference(this)
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    // Rust knows which screen is open; it calls [leave] when there is none to go back to.
                    if (!nativeBackPressed()) leave()
                }
            },
        )
    }

    companion object {
        /** The activity on screen. Weak, so that one Android has closed can go. */
        internal var current: WeakReference<MainActivity>? = null

        /** Implemented in Rust. False while the interface is not there to answer. */
        @JvmStatic
        external fun nativeBackPressed(): Boolean

        /** Puts the app in the background without closing it: a run goes on. */
        @JvmStatic
        fun leave() {
            Handler(Looper.getMainLooper()).post { current?.get()?.moveTaskToBack(true) }
        }
    }
}

/**
 * Foreground service of type `microphone`: a persistent notification with an "Arrêter" action, plus a
 * bounded partial wake lock. An activity holding a service that requires the foreground (the
 * `listener`) runs under it, which is what lets the listening carry on screen off or locked.
 */
class NextBackgroundService : Service() {

    private var wakeLock: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        when (intent?.action) {
            ACTION_STOP -> {
                // The user tapped "Arrêter": tell the engine first, then let the service go.
                nativeStopRequested()
                stopForegroundCompat()
                stopSelf()
                return START_NOT_STICKY
            }
            ACTION_UPDATE -> {
                notify(intent.getStringExtra(EXTRA_TITLE) ?: name, intent.getStringExtra(EXTRA_TEXT) ?: "")
                return START_STICKY
            }
        }

        name = intent?.getStringExtra(EXTRA_TITLE) ?: name
        val notification = build(name, "En cours…")
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            startForeground(NOTIFICATION_ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        } else {
            startForeground(NOTIFICATION_ID, notification)
        }
        acquireWakeLock()
        running = true
        return START_STICKY
    }

    override fun onDestroy() {
        running = false
        wakeLock?.let { if (it.isHeld) it.release() }
        wakeLock = null
        super.onDestroy()
    }

    /** A bounded wake lock: the run keeps the CPU awake, but never for longer than [WAKE_LOCK_MS]. */
    private fun acquireWakeLock() {
        val power = getSystemService(Context.POWER_SERVICE) as PowerManager
        wakeLock = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Next:run").apply {
            setReferenceCounted(false)
            acquire(WAKE_LOCK_MS)
        }
    }

    private fun notify(title: String, text: String) {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        manager.notify(NOTIFICATION_ID, build(title, text))
    }

    private fun build(title: String, text: String): Notification {
        val manager = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O && manager.getNotificationChannel(CHANNEL) == null) {
            manager.createNotificationChannel(
                NotificationChannel(CHANNEL, "Exécution d'une activity", NotificationManager.IMPORTANCE_LOW).apply {
                    description = "Affichée pendant qu'une activity s'exécute en arrière-plan."
                    setShowBadge(false)
                },
            )
        }

        val open = PendingIntent.getActivity(
            this,
            0,
            Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stop = PendingIntent.getService(
            this,
            1,
            Intent(this, NextBackgroundService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )

        val builder = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            Notification.Builder(this, CHANNEL)
        } else {
            @Suppress("DEPRECATION")
            Notification.Builder(this)
        }
        return builder
            .setContentTitle(title)
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_media_play)
            .setContentIntent(open)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .addAction(Notification.Action.Builder(null, "Arrêter", stop).build())
            .build()
    }

    private fun stopForegroundCompat() {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N) {
            stopForeground(STOP_FOREGROUND_REMOVE)
        } else {
            @Suppress("DEPRECATION")
            stopForeground(true)
        }
    }

    companion object {
        private const val CHANNEL = "next.run"
        private const val NOTIFICATION_ID = 1
        private const val ACTION_STOP = "com.next.app.STOP"
        private const val ACTION_UPDATE = "com.next.app.UPDATE"
        private const val EXTRA_TITLE = "title"
        private const val EXTRA_TEXT = "text"

        /** The wake lock never outlives this, whatever happens to the run. */
        private const val WAKE_LOCK_MS = 6L * 60L * 60L * 1000L

        @Volatile
        private var running = false

        @Volatile
        private var name = "Next"

        /** Implemented in Rust: the engine stops the run and releases the microphone. */
        @JvmStatic
        external fun nativeStopRequested()

        /** Starts the session; false when Android refuses it (a missing permission, say). */
        @JvmStatic
        fun start(context: Context, activityId: String, activityName: String): Boolean = try {
            name = activityName
            val intent = Intent(context, NextBackgroundService::class.java)
                .putExtra(EXTRA_TITLE, activityName)
                .putExtra("activityId", activityId)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                context.startForegroundService(intent)
            } else {
                context.startService(intent)
            }
            true
        } catch (e: Exception) {
            // SecurityException, ForegroundServiceStartNotAllowedException… The Rust side turns this
            // into the message the run screen shows.
            false
        }

        /** Updates the notification's text ("Loop #3 › Listener"). */
        @JvmStatic
        fun update(context: Context, progress: String) {
            if (!running) return
            val intent = Intent(context, NextBackgroundService::class.java)
                .setAction(ACTION_UPDATE)
                .putExtra(EXTRA_TITLE, name)
                .putExtra(EXTRA_TEXT, progress)
            try {
                context.startService(intent)
            } catch (e: Exception) {
                // The service is gone: there is nothing left to update.
            }
        }

        @JvmStatic
        fun stop(context: Context) {
            running = false
            try {
                context.stopService(Intent(context, NextBackgroundService::class.java))
            } catch (e: Exception) {
                // Already stopped.
            }
        }

        @JvmStatic
        fun isRunning(): Boolean = running

        /** Asks for `permissions`, a comma-separated list of Android permission names. */
        @JvmStatic
        fun requestPermissions(context: Context, permissions: String) {
            val names = permissions.split(",").filter { it.isNotBlank() }.toTypedArray()
            if (names.isEmpty()) return
            val activity = context as? android.app.Activity ?: return
            activity.requestPermissions(names, 1)
        }

        @JvmStatic
        fun openAppSettings(context: Context) {
            val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
                .setData(Uri.fromParts("package", context.packageName, null))
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
        }

        /** True when the system may suspend the app in the background (Doze). */
        @JvmStatic
        fun isBatteryOptimized(context: Context): Boolean {
            val power = context.getSystemService(Context.POWER_SERVICE) as PowerManager
            return !power.isIgnoringBatteryOptimizations(context.packageName)
        }

        @JvmStatic
        fun openBatterySettings(context: Context) {
            val intent = Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            context.startActivity(intent)
        }
    }
}
