package app.unhush

import android.annotation.SuppressLint
import android.net.Uri
import android.view.ViewGroup
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/** Uygulamanın içindeki topluluk sitesi. Bir kez kurulur; sayfalar arasında gezince seçilenler durur. */
class CommunitySite {
    var view: WebView? = null
    var url: String? = null
    var state by mutableStateOf(Load.Loading)
    /** Logo seçme penceresini açar */
    var choose: () -> Unit = {}
    var chosen: ValueCallback<Array<Uri>>? = null

    enum class Load { Loading, Ready, Failed }
}

@Composable
fun rememberCommunity(s: State): CommunitySite {
    val site = remember { CommunitySite() }
    val picker = rememberLauncherForActivityResult(ActivityResultContracts.GetContent()) { file ->
        site.chosen?.onReceiveValue(if (file == null) null else arrayOf(file))
        site.chosen = null
    }
    site.choose = { picker.launch("image/*") }
    DisposableEffect(site) {
        onDispose {
            site.view?.destroy()
            site.view = null
        }
    }
    return site
}

@Composable
fun CommunityPage(s: State, site: CommunitySite, modifier: Modifier) {
    val context = LocalContext.current
    val dark = s.colors != null || isSystemInDarkTheme()
    val back = MaterialTheme.colorScheme.background.toArgb()
    val url = "${s.community.page}?app=1&lang=${if (s.tr) "tr" else "en"}&theme=${if (dark) "dark" else "light"}"
    Box(modifier, Alignment.Center) {
        AndroidView(
            factory = {
                val view = site.view ?: create(context, site, Uri.parse(s.community.page).host) { browse(context, s, it) }.also { site.view = it }
                (view.parent as? ViewGroup)?.removeView(view)
                view
            },
            modifier = Modifier.fillMaxSize(),
            update = { view ->
                view.setBackgroundColor(back)
                if (site.url != url) {
                    site.url = url
                    view.loadUrl(url)
                }
            },
        )
        if (site.state == CommunitySite.Load.Loading) CircularProgressIndicator()
        if (site.state == CommunitySite.Load.Failed) {
            Surface(Modifier.fillMaxSize()) {
                Column(Modifier.padding(32.dp), Arrangement.spacedBy(12.dp, Alignment.CenterVertically), Alignment.CenterHorizontally) {
                    Text(s.t("Topluluğa ulaşılamadı", "The community could not be reached"), style = MaterialTheme.typography.titleLarge, textAlign = TextAlign.Center)
                    Text(s.t("İnternetini kontrol edip yeniden dene.", "Check your connection and try again."), textAlign = TextAlign.Center)
                    Button({ site.state = CommunitySite.Load.Loading; site.view?.reload() }) { Text(s.t("Yeniden dene", "Try again")) }
                }
            }
        }
    }
}

/** Yalnız kendi sitemiz açılır. Sayfa uygulamaya tek yoldan seslenir: `unhush:` bağlantısı, yani site listesi. */
@SuppressLint("SetJavaScriptEnabled")
private fun create(context: android.content.Context, site: CommunitySite, host: String?, browse: (String) -> Unit) = WebView(context).apply {
    // Yoksa sayfa pencere yüksekliğini sıfır sanar, açılan pencereler ezilir
    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
    settings.javaScriptEnabled = true
    settings.domStorageEnabled = true // dil, görünüm ve verilen oylar
    settings.allowFileAccess = false
    settings.allowContentAccess = false
    webViewClient = object : WebViewClient() {
        private var failed = false

        override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
            val to = request.url
            if (to.scheme == "unhush") Unhush.act("open_link", "text" to to.toString())
            else if (to.host == host && to.scheme == "https") return false
            else if (to.scheme == "https") browse(to.toString())
            return true
        }

        override fun onPageStarted(view: WebView, url: String, icon: android.graphics.Bitmap?) {
            failed = false
        }

        override fun onReceivedError(view: WebView, request: WebResourceRequest, error: WebResourceError) = fail(request)

        override fun onReceivedHttpError(view: WebView, request: WebResourceRequest, answer: WebResourceResponse) = fail(request)

        private fun fail(request: WebResourceRequest) {
            if (!request.isForMainFrame) return
            failed = true
            site.state = CommunitySite.Load.Failed
        }

        override fun onPageFinished(view: WebView, url: String) {
            if (!failed) site.state = CommunitySite.Load.Ready
        }
    }
    webChromeClient = object : WebChromeClient() {
        override fun onShowFileChooser(view: WebView, done: ValueCallback<Array<Uri>>, params: FileChooserParams): Boolean {
            site.chosen?.onReceiveValue(null)
            site.chosen = done
            site.choose()
            return true
        }
    }
}
