package com.next.app.run

import android.annotation.SuppressLint
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.os.PowerManager
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import com.next.app.MainActivity
import com.next.app.R
import dagger.hilt.android.AndroidEntryPoint
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.cancelChildren
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch
import javax.inject.Inject

/**
 * Foreground Service Android de type `microphone` : maintient le processus (et l'accès au micro)
 * vivant tant qu'une activity contenant le `listener` s'exécute, **écran éteint ou verrouillé**.
 *
 *  - notification persistante (canal « Exécution des activities ») avec action « Arrêter » ;
 *  - `PARTIAL_WAKE_LOCK` borné (6 h max) pour que le CPU ne s'endorme pas pendant l'écoute ;
 *  - ne contient PAS la logique d'exécution : elle reste dans [RunController] ; le service n'est que le
 *    « garde-processus » + l'affichage de la progression.
 *
 * Démarré par [RunController.start] depuis l'écran (app au premier plan) : indispensable depuis
 * Android 11/12, qui interdisent de démarrer un service micro depuis l'arrière-plan.
 */
@AndroidEntryPoint
class RunForegroundService : Service() {

    @Inject lateinit var controller: RunController

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private var wakeLock: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        createChannel()
    }

    @SuppressLint("InlinedApi") // FOREGROUND_SERVICE_TYPE_MICROPHONE (API 30) : constante inlinée, ignorée avant API 29
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == ACTION_STOP) {
            controller.stop()
            stopSelf()
            return START_NOT_STICKY
        }
        val activityId = intent?.getStringExtra(EXTRA_ACTIVITY_ID)
        val name = intent?.getStringExtra(EXTRA_ACTIVITY_NAME) ?: getString(R.string.app_name)

        try {
            // Doit être appelé dans les 5 s suivant startForegroundService().
            ServiceCompat.startForeground(
                this, NOTIFICATION_ID, notification(name, activityId, "Démarrage…"),
                ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE,
            )
        } catch (e: Exception) { // SecurityException : RECORD_AUDIO non accordée (Android 14+) ; démarrage en arrière-plan refusé…
            controller.fail("Android a refusé le service d'arrière-plan : ${e.message}")
            stopSelf()
            return START_NOT_STICKY
        }

        acquireWakeLock()
        scope.coroutineContext.cancelChildren()
        scope.launch {
            controller.state.map { it.progressText() }.distinctUntilChanged().collect { text ->
                getSystemService(NotificationManager::class.java)
                    .notify(NOTIFICATION_ID, notification(name, activityId, text))
            }
        }
        return START_NOT_STICKY // si Android tue le processus, l'exécution est perdue : on ne relance pas à l'aveugle
    }

    override fun onDestroy() {
        scope.cancel()
        wakeLock?.takeIf { it.isHeld }?.release()
        super.onDestroy()
    }

    private fun notification(activityName: String, activityId: String?, text: String): Notification {
        val open = PendingIntent.getActivity(
            this, 0,
            Intent(this, MainActivity::class.java)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_CLEAR_TOP)
                .putExtra(MainActivity.EXTRA_OPEN_RUN_ID, activityId),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val stop = PendingIntent.getService(
            this, 1,
            Intent(this, RunForegroundService::class.java).setAction(ACTION_STOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        return NotificationCompat.Builder(this, CHANNEL_ID)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Next · $activityName")
            .setContentText(text)
            .setOngoing(true)
            .setOnlyAlertOnce(true)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_IMMEDIATE)
            .setContentIntent(open)
            .addAction(0, "Arrêter", stop)
            .build()
    }

    private fun createChannel() {
        val channel = NotificationChannel(CHANNEL_ID, "Exécution des activities", NotificationManager.IMPORTANCE_LOW).apply {
            description = "Affichée tant qu'une activity tourne en arrière-plan (micro actif)."
            setShowBadge(false)
        }
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
    }

    @SuppressLint("WakelockTimeout") // un timeout est bien fourni (WAKE_LOCK_MAX_MS)
    private fun acquireWakeLock() {
        if (wakeLock?.isHeld == true) return
        wakeLock = getSystemService(PowerManager::class.java)
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "Next:RunWakeLock")
            .apply {
                setReferenceCounted(false)
                acquire(WAKE_LOCK_MAX_MS)
            }
    }

    companion object {
        const val ACTION_STOP = "com.next.app.action.STOP_RUN"
        private const val EXTRA_ACTIVITY_ID = "activity_id"
        private const val EXTRA_ACTIVITY_NAME = "activity_name"
        private const val CHANNEL_ID = "next_run"
        private const val NOTIFICATION_ID = 1001
        private const val WAKE_LOCK_MAX_MS = 6 * 60 * 60 * 1000L

        /** @throws Exception (`SecurityException`, `ForegroundServiceStartNotAllowedException`…) si Android refuse. */
        fun start(context: Context, activityId: String, activityName: String) {
            ContextCompat.startForegroundService(
                context,
                Intent(context, RunForegroundService::class.java)
                    .putExtra(EXTRA_ACTIVITY_ID, activityId)
                    .putExtra(EXTRA_ACTIVITY_NAME, activityName),
            )
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, RunForegroundService::class.java))
        }
    }
}
