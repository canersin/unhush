package app.unhush

import android.annotation.SuppressLint
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.service.quicksettings.TileService
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull

/** Telefon açılınca: ayarı açıksa başlatır. */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        if (intent.action != Intent.ACTION_BOOT_COMPLETED) return
        val done = goAsync()
        Unhush.act("boot")
        CoroutineScope(Dispatchers.Default).launch {
            // Karar verilene kadar süreç yaşasın; açıldıysa bundan sonrasını EngineService tutar
            withTimeoutOrNull(8000) {
                Unhush.state.first { it?.reachable != null }
                delay(2000)
            }
            done.finish()
        }
    }
}

/** Hızlı ayarlar karosu */
class Tile : TileService() {
    private var job: Job? = null

    override fun onStartListening() {
        job = CoroutineScope(Dispatchers.Main).launch {
            Unhush.state.collect { s ->
                val tile = qsTile ?: return@collect
                tile.state = if (s?.keep == true) android.service.quicksettings.Tile.STATE_ACTIVE else android.service.quicksettings.Tile.STATE_INACTIVE
                tile.updateTile()
            }
        }
    }

    override fun onStopListening() {
        job?.cancel()
    }

    @SuppressLint("StartActivityAndCollapseDeprecated")
    override fun onClick() {
        val s = Unhush.state.value
        if (s?.on == true) return Unhush.act("toggle")
        if (s?.root != true && VpnService.prepare(this) != null) {
            // İzin penceresi yalnız uygulamadan açılabilir
            val intent = Intent(this, MainActivity::class.java).setAction(MainActivity.START).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            if (Build.VERSION.SDK_INT >= 34) {
                startActivityAndCollapse(PendingIntent.getActivity(this, 2, intent, PendingIntent.FLAG_IMMUTABLE))
            } else {
                @Suppress("DEPRECATION") startActivityAndCollapse(intent)
            }
            return
        }
        Unhush.act("resume")
    }
}
