package app.unhush

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.net.VpnService
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.Surface
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Modifier

class MainActivity : ComponentActivity() {
    companion object {
        const val START = "app.unhush.START"
    }

    private var afterPermission: (() -> Unit)? = null
    private val vpn = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
        if (it.resultCode == Activity.RESULT_OK) {
            afterPermission?.invoke()
            askNotifications()
        }
        afterPermission = null
    }
    private val notifications = registerForActivityResult(ActivityResultContracts.RequestPermission()) {}

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent {
            val state by Unhush.state.collectAsState()
            // Hazır paletler hep koyu: üstteki saat ve simgeler telefonun değil bizim rengimize uymalı
            val dark = state?.colors != null || isSystemInDarkTheme()
            LaunchedEffect(dark) {
                val bar = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
                enableEdgeToEdge(bar, bar)
            }
            UnhushTheme(state?.colors) {
                Surface(Modifier.fillMaxSize()) { state?.let { Screen(it, ::withPermission) } ?: Box(Modifier) }
            }
        }
        if (savedInstanceState == null) started(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        started(intent)
    }

    private fun started(intent: Intent?) {
        if (intent?.action == START) withPermission { Unhush.act("resume") }
        // Liste bağlantısı: hemen eklenmez, Siteler sayfasında gösterilip sorulur
        if (intent?.action == Intent.ACTION_VIEW) intent.dataString?.let { Unhush.act("open_link", "text" to it) }
    }

    /** Tünel için sistem bir kez izin sorar; root modunda gerekmez. */
    private fun withPermission(then: () -> Unit) {
        val ask = if (Unhush.state.value?.root == true) null else VpnService.prepare(this)
        if (ask == null) {
            then()
            return askNotifications()
        }
        afterPermission = then
        vpn.launch(ask)
    }

    /** Bir kez, açma isteğinden sonra: iki izin penceresi üst üste binmesin. */
    private fun askNotifications() {
        if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED &&
            !getPreferences(MODE_PRIVATE).getBoolean("asked", false)
        ) {
            getPreferences(MODE_PRIVATE).edit().putBoolean("asked", true).apply()
            notifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        }
    }
}
