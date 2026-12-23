package app.unhush

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.IBinder
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.distinctUntilChangedBy
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch

/**
 * Açıkken uygulamayı ayakta tutar, bildirimi gösterir. Tünel ayrı serviste: süreç ölünce Android, VPN servisini
 * yeniden başlatmıyor (bağını önce kopardığı için); bunu başlatır, o da tüneli yeniden kurdurur.
 */
class EngineService : Service() {
    companion object {
        @Volatile var running = false
        private const val CHANNEL = "state"
        private const val STOP = "app.unhush.STOP"
    }

    private val main = CoroutineScope(SupervisorJob() + Dispatchers.Main)

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        running = true
        val channel = NotificationChannel(CHANNEL, "Unhush", NotificationManager.IMPORTANCE_LOW).apply { setShowBadge(false) }
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        show(Unhush.state.value)
        main.launch {
            var seen = false
            Unhush.state.filterNotNull().distinctUntilChangedBy { listOf(it.power, it.keep, it.adapting, it.finding, it.canToggle, it.tr, it.method.name, it.reachable) }
                .collect { s ->
                    if (s.keep) {
                        seen = true
                        show(s)
                    } else if (seen || s.reachable == false) {
                        stopSelf()
                    }
                }
        }
        Unhush.refresh() // tünel gerekiyorsa artık kurulabilir
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        when {
            intent == null -> Unhush.act("resume") // sistem süreci yeniden başlattı
            intent.action == STOP -> Unhush.stop()
        }
        return START_STICKY
    }

    private fun show(s: State?) {
        val tr = s?.tr ?: (resources.configuration.locales[0].language == "tr")
        fun t(a: String, b: String) = if (tr) a else b
        val title = when {
            s == null || s.waiting || s.power == "Starting" -> t("Açılıyor", "Starting")
            s.finding -> t("Ayar aranıyor", "Searching for a setup")
            s.adapting -> t("Ağa uyum sağlanıyor", "Adapting to the network")
            s.power == "Stopping" -> t("Kapanıyor", "Stopping")
            else -> t("Siteler açık", "Sites are open")
        }
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val stop = PendingIntent.getService(this, 1, Intent(this, EngineService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(this, CHANNEL).setSmallIcon(R.drawable.face).setContentTitle(title).setContentText(s?.method?.name)
            .setContentIntent(open).setOngoing(true).setShowWhen(false)
        if (s?.on == true && s.canToggle) n.addAction(Notification.Action.Builder(null, t("Durdur", "Stop"), stop).build())
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(1, n.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
        } else {
            startForeground(1, n.build())
        }
    }

    override fun onDestroy() {
        running = false
        main.cancel()
        super.onDestroy()
        Unhush.refresh() // bu arada yeniden açıldıysa servis yeniden başlasın
    }
}
