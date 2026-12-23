// The whole Kotlin side of the Android build.
//
// `dx` writes this file as `dev/dioxus/main/MainActivity.kt` (see `[application] android_main_activity`
// in Dioxus.toml) and it is the only Kotlin file the project owns, so the foreground service lives here
// too: Android will not start a service that no manifest declares and no class implements, and that
// service is what keeps the microphone alive with the screen off.
//
// Everything Rust calls is a `@JvmStatic` method of `NextBackgroundService.Companion`; the one call the
// other way, "Arrêter" on the notification, goes through `nativeStopRequested`.
//
// User-facing strings are in French, like the rest of the application.

package dev.dioxus.main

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
import android.os.Environment
import android.os.IBinder
import android.os.PowerManager
import android.provider.MediaStore
import android.provider.Settings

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
 * A line is written at every start, not only on a crash. A file that exists and ends at "démarrage"
 * says the process got this far and died later; no file at all says it died before `onCreate`, which
 * means inside the dynamic linker. Those two need opposite fixes, and otherwise look identical.
 *
 * `Application.onCreate` runs before any activity class is even loaded, so this also catches a
 * failure while `WryActivity` loads the native library.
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

/** The activity Dioxus renders into; `WryActivity` is generated by wry at build time. */
class MainActivity : WryActivity()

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
