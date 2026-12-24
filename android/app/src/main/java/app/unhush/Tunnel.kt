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
    /** Kurulu tünelin biçimi: değişince tünel yeniden kurulur */
    private var shape: Shape? = null

    private data class Shape(val ipv6: Boolean, val appMode: String, val apps: List<String>)
    private data class Wish(val tunnel: Boolean, val keep: Boolean, val shape: Shape)

    override fun onCreate() {
        super.onCreate()
        running = true
        scope.launch {
            var seen = false
            combine(Unhush.state.filterNotNull(), Unhush.ipv6) { s, v6 ->
                Wish(s.tunnel, s.keep, Shape(v6, s.appMode, if (s.appMode == "All") emptyList() else s.apps))
            }.distinctUntilChanged().collect { (wanted, keep, shape) ->
                update(wanted, shape)
                seen = seen || keep
                if (seen && !keep && !wanted) stopSelf()
            }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, id: Int): Int {
        if (intent?.action == SERVICE_INTERFACE) Unhush.act("resume") // "her zaman açık VPN"
        return START_NOT_STICKY
    }

    private fun update(wanted: Boolean, new: Shape) {
        if (tunnel != null && (!wanted || new != shape)) close()
        if (!wanted || tunnel != null) return
        val builder = Builder().setSession("Unhush").setMtu(MTU).setBlocking(false)
            .addAddress("198.18.0.1", 32).addRoute("0.0.0.0", 0).addDnsServer("198.18.0.2")
        choose(builder, new)
        // IPv6'sız ağda söz verilmez: uygulamalar IPv6 deneyip takılmasın. Verilmeyince sistem IPv6'yı kapatır, sızıntı olmaz.
        if (new.ipv6) builder.addAddress("fd00:7568::1", 128).addRoute("::", 0)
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
        shape = new
        Native.tunnelStart(fd.fd, MTU)
    }

    /** Hangi uygulamalar tünelden geçer. Android izin verilenlerle yasaklananları bir arada kabul etmez. */
    private fun choose(builder: Builder, shape: Shape) {
        // Silinmiş bir uygulama listede kalmış olabilir
        val installed = shape.apps.filter { it != packageName && runCatching { packageManager.getPackageInfo(it, 0) }.isSuccess }
        if (shape.appMode == "Only" && installed.isNotEmpty()) {
            installed.forEach { builder.addAllowedApplication(it) }
        } else {
            builder.addDisallowedApplication(packageName) // motorun kendi bağlantıları doğrudan çıkar
            if (shape.appMode == "Except") installed.forEach { builder.addDisallowedApplication(it) }
        }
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
