package app.unhush

import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.net.ConnectivityManager
import android.net.LinkProperties
import android.net.Network
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.util.Log
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import org.json.JSONObject
import java.net.Inet6Address
import kotlin.concurrent.thread

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        Unhush.start(this)
    }
}

/** Uygulamanın tek durumu. Arayüz, bildirim, karo ve VPN servisi buradan okur. */
object Unhush {
    private lateinit var app: Context
    private val worker = Handler(HandlerThread("unhush").apply { start() }.looper)
    private val flow = MutableStateFlow<State?>(null)
    val state: StateFlow<State?> = flow

    /** Bağlı ağın IPv6 interneti var mı: tünel yalnız o zaman IPv6 taşır. */
    val ipv6 = MutableStateFlow(false)

    fun start(context: Context) {
        app = context
        worker.post {
            Native.init(app.filesDir.path, app.applicationInfo.nativeLibraryDir, Build.VERSION.SDK_INT >= 31, BuildConfig.UPDATES)
            watchNetwork()
            readNow()
        }
    }

    /** Her iş parçacığından çağrılabilir; art arda gelenler birleşir. */
    fun refresh() {
        worker.removeCallbacks(read)
        worker.post(read)
    }

    private val read = Runnable { readNow() }

    private fun readNow() {
        val new = State.parse(JSONObject(Native.state())) ?: return
        flow.value = new
        new.update?.let { announce(new, it) }
        // Ayar değişince Rust kısa bir süre bekler, sonra uygular
        if (new.settling || new.waiting) worker.postDelayed(read, 300)
        try {
            if (new.keep && !EngineService.running) app.startForegroundService(Intent(app, EngineService::class.java))
            if (new.tunnel && EngineService.running && !Tunnel.running) app.startService(Intent(app, Tunnel::class.java))
        } catch (e: IllegalStateException) {
            Log.w("unhush", "arka planda başlatılamadı", e)
        }
    }

    private var announced = false

    /** Yeni sürümü bir kez bildirir; ana sayfadaki kart durur. */
    private fun announce(s: State, version: String) {
        if (announced) return
        announced = true
        val seen = app.getSharedPreferences("update", Context.MODE_PRIVATE)
        if (seen.getString("seen", null) == version) return
        val manager = app.getSystemService(NotificationManager::class.java)
        if (!manager.areNotificationsEnabled()) return
        manager.createNotificationChannel(NotificationChannel("update", s.t("Yeni sürüm", "New version"), NotificationManager.IMPORTANCE_DEFAULT))
        val open = PendingIntent.getActivity(app, 2, Intent(app, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(app, "update").setSmallIcon(R.drawable.face).setContentTitle("Unhush $version")
            .setContentText(s.t("Yeni sürüm çıktı. Güncellemek için dokun.", "A new version is out. Tap to update.")).setContentIntent(open).setAutoCancel(true)
        manager.notify(2, n.build())
        seen.edit().putString("seen", version).apply()
    }

    fun act(what: String, vararg fields: Pair<String, Any>) {
        val request = JSONObject().put("do", what)
        fields.forEach { (k, v) -> request.put(k, v) }
        worker.post { Native.act(request.toString()) }
    }

    /** Açıksa kapatır. */
    fun stop() {
        if (state.value?.on == true) act("toggle")
    }

    /** Ayarların bir kısmını değiştirir. */
    fun set(vararg fields: Pair<String, Any>) = act("set", "settings" to JSONObject(fields.toMap()))

    enum class RootAsk { No, Asking, Refused }

    val rootAsk = MutableStateFlow(RootAsk.No)

    /** Root moduna yalnız izin gerçekten verildiyse geçilir; yoksa VPN modunda kalır. */
    fun root(on: Boolean) {
        if (rootAsk.value == RootAsk.Asking) return
        rootAsk.value = if (on) RootAsk.Asking else RootAsk.No
        // Root yöneticisi yanıtı bekletebilir: durum okuyan iş parçacığı beklemesin
        thread { rootAsk.value = if (Native.mode(on) || !on) RootAsk.No else RootAsk.Refused }
    }

    fun download() = worker.post { Native.download() }

    fun retryRoot() = worker.post { Native.retryRoot() }

    private fun watchNetwork() {
        val manager = app.getSystemService(ConnectivityManager::class.java)
        manager.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            private var last: Network? = null

            override fun onLinkPropertiesChanged(network: Network, link: LinkProperties) {
                // Kendi trafiğimiz tünelin dışında: buraya hep asıl ağ gelir
                if (link.interfaceName?.startsWith("tun") == true) return
                // Her bağlantı yeni bir Network'tür: iki Wi-Fi aynı yerel adresi verse de fark edilir
                if (last != null && last != network) act("network_changed")
                last = network
                Native.network(link.dnsServers.mapNotNull { it.hostAddress }.joinToString(","))
                // Yalnız internet adresi (2000::/3) sayılır; yerel IPv6 ile dışarı çıkılmaz
                val address = link.linkAddresses.any { a -> a.address.let { it is Inet6Address && (it.address[0].toInt() and 0xe0) == 0x20 } }
                ipv6.value = address && link.routes.any { it.isDefaultRoute && it.destination.address is Inet6Address }
            }
        }, worker)
    }
}
