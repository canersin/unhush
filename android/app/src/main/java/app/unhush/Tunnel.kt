package app.unhush

import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.util.Log
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.asCoroutineDispatcher
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.filterNotNull
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import java.util.concurrent.Executors

/** Root'suz mod: telefonun trafiğini tünelle Rust'taki kapıya verir. */
class Tunnel : VpnService() {
    companion object {
        @Volatile var running = false
        private const val MTU = 8500
    }

    // Kurma ve kapatma sırayla, tek iş parçacığında
    private val single = Executors.newSingleThreadExecutor().asCoroutineDispatcher()
    private val scope = CoroutineScope(SupervisorJob() + single)
    private var tunnel: ParcelFileDescriptor? = null
    private var tunnelIpv6 = false

    override fun onCreate() {
        super.onCreate()
        running = true
        scope.launch {
            var seen = false
            combine(Unhush.state.filterNotNull(), Unhush.ipv6) { s, v6 -> Triple(s.tunnel, s.keep, v6) }.distinctUntilChanged().collect { (wanted, keep, v6) ->
                update(wanted, v6)
                seen = seen || keep
                if (seen && !keep && !wanted) stopSelf()
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        if (intent?.action == SERVICE_INTERFACE) Unhush.act("resume") // "her zaman açık VPN"
        return START_NOT_STICKY
    }

    private fun update(wanted: Boolean, ipv6: Boolean) {
        if (tunnel != null && (!wanted || ipv6 != tunnelIpv6)) close()
        if (!wanted || tunnel != null) return
        val builder = Builder().setSession("Unhush").setMtu(MTU).setBlocking(false)
            .addAddress("198.18.0.1", 32).addRoute("0.0.0.0", 0).addDnsServer("198.18.0.2")
            .addDisallowedApplication(packageName) // motorun kendi bağlantıları doğrudan çıkar
        // IPv6'sız ağda söz verilmez: uygulamalar IPv6 deneyip takılmasın. Verilmeyince sistem IPv6'yı kapatır, sızıntı olmaz.
        if (ipv6) builder.addAddress("fd00:7568::1", 128).addRoute("::", 0)
        if (Build.VERSION.SDK_INT >= 29) builder.setMetered(false)
        val fd = try {
            // Telefon yeniden başlayınca izin durur ama önce bu çağrı gerekir; null: izin var
            if (prepare(this) == null) builder.establish() else null
        } catch (e: Exception) {
            Log.w("unhush", "tünel kurulamadı", e)
            null
        }
        if (fd == null) { // izin geri alınmış
            Log.w("unhush", "VPN izni yok, kapatılıyor")
            Unhush.stop()
            return
        }
        tunnel = fd
        tunnelIpv6 = ipv6
        Native.tunnelStart(fd.fd, MTU)
    }

    private fun close() {
        Native.tunnelStop()
        tunnel?.close()
        tunnel = null
    }

    /** Kullanıcı başka bir VPN açtı ya da izni kaldırdı. */
    override fun onRevoke() = Unhush.stop()

    override fun onDestroy() {
        running = false
        scope.cancel()
        runBlocking(single) { close() }
        single.close()
        super.onDestroy()
        Unhush.refresh() // bu arada yeniden açıldıysa tünel yeniden kurulsun
    }
}
