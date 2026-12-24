package app.unhush

import android.content.ClipData
import android.content.ClipboardManager
import android.net.Uri
import android.content.Intent
import android.content.ActivityNotFoundException
import android.content.Context
import android.widget.Toast
import androidx.activity.compose.BackHandler
import androidx.core.content.FileProvider
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.scale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

private enum class Page(val icon: Icon) { Home(Icon.Home), Sites(Icon.Shield), Community(Icon.Globe), Methods(Icon.Tune), Settings(Icon.Settings), Advanced(Icon.Code) }

private fun Page.title(s: State) = when (this) {
    Page.Home -> s.t("Ana sayfa", "Home")
    Page.Sites -> s.t("Siteler", "Sites")
    Page.Community -> s.t("Topluluk", "Community")
    Page.Methods -> s.t("Yöntemler", "Methods")
    Page.Settings -> s.t("Ayarlar", "Settings")
    Page.Advanced -> s.t("Gelişmiş", "Advanced")
}

/** `allowed`: VPN izni alındıktan sonra çalıştırır. */
@Composable
fun Screen(s: State, allowed: (() -> Unit) -> Unit) {
    var page by rememberSaveable { mutableStateOf(Page.Home) }
    BackHandler(page != Page.Home) { page = if (page == Page.Advanced) Page.Settings else Page.Home }
    val site = rememberCommunity(s)
    ShareDialog(s)
    LaunchedEffect(s.community.arrived != null) { if (s.community.arrived != null) page = Page.Sites }
    Scaffold(bottomBar = {
        NavigationBar {
            // Gelişmiş, Ayarlar'ın içinde: altta beşten çok öğe sığmaz
            (Page.entries - Page.Advanced).forEach { p ->
                NavigationBarItem(page == p || p == Page.Settings && page == Page.Advanced, { page = p }, { Symbol(p.icon) }, label = { Text(p.title(s), maxLines = 1, overflow = TextOverflow.Ellipsis) })
            }
        }
    }) { inner ->
        if (page == Page.Community) CommunityPage(s, site, Modifier.fillMaxSize().padding(inner).consumeWindowInsets(inner).imePadding())
        else key(page) {
            Box(Modifier.fillMaxSize().padding(inner).imePadding().verticalScroll(rememberScrollState()), Alignment.TopCenter) {
                Column(Modifier.widthIn(max = 640.dp).fillMaxWidth().padding(16.dp), Arrangement.spacedBy(12.dp)) {
                    val find = { deep: Boolean -> allowed { Unhush.act("find", "deep" to deep) }; page = Page.Methods }
                    when (page) {
                        Page.Home -> Home(s, allowed) { find(false) }
                        Page.Sites -> Sites(s) { page = Page.Community }
                        Page.Community -> {}
                        Page.Methods -> Methods(s, find)
                        Page.Settings -> SettingsPage(s) { page = Page.Advanced }
                        Page.Advanced -> Advanced(s)
                    }
                }
            }
        }
    }
}

// ---- parçalar

@Composable
private fun Title(title: String, text: String) {
    Column(Modifier.padding(4.dp, 8.dp)) {
        Text(title, style = MaterialTheme.typography.headlineMedium)
        Text(text, color = MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)
    }
}

@Composable
private fun Section(content: @Composable ColumnScope.() -> Unit) =
    Card(Modifier.fillMaxWidth(), RoundedCornerShape(24.dp), CardDefaults.cardColors(MaterialTheme.colorScheme.surfaceContainer)) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp), content = content)
    }

@Composable
private fun Muted(text: String, modifier: Modifier = Modifier) =
    Text(text, modifier, MaterialTheme.colorScheme.onSurfaceVariant, style = MaterialTheme.typography.bodyMedium)

/** İlk satır ne olduğunu söyler; kalanı "Ayrıntılar" altında. */
@Composable
private fun Notice(s: State, text: String, bad: Boolean = true, action: (@Composable () -> Unit)? = null) {
    val c = MaterialTheme.colorScheme
    var open by remember { mutableStateOf(false) }
    val rest = text.substringAfter('\n', "")
    Card(Modifier.fillMaxWidth(), RoundedCornerShape(20.dp), CardDefaults.cardColors(if (bad) c.errorContainer else c.secondaryContainer)) {
        Column(Modifier.padding(16.dp), Arrangement.spacedBy(8.dp)) {
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Symbol(if (bad) Icon.Warning else Icon.Info)
                Text(text.substringBefore('\n'), style = MaterialTheme.typography.bodyMedium)
            }
            if (rest.isNotEmpty()) {
                if (open) Text(rest, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
                TextButton({ open = !open }) { Text(if (open) s.t("Gizle", "Hide") else s.t("Ayrıntılar", "Details")) }
            }
            action?.invoke()
        }
    }
}

@Composable
private fun Switch(title: String, text: String, on: Boolean, enabled: Boolean = true, change: (Boolean) -> Unit) =
    Row(
        Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).toggleable(on, enabled, Role.Switch, onValueChange = change).padding(vertical = 6.dp),
        Arrangement.spacedBy(16.dp), Alignment.CenterVertically,
    ) {
        Column(Modifier.weight(1f)) {
            Text(title)
            Muted(text)
        }
        Switch(on, null, enabled = enabled)
    }

@Composable
private fun <T> Choice(options: List<Pair<T, String>>, value: T, pick: (T) -> Unit) =
    SingleChoiceSegmentedButtonRow(Modifier.fillMaxWidth()) {
        options.forEachIndexed { i, (v, name) ->
            SegmentedButton(v == value, { pick(v) }, SegmentedButtonDefaults.itemShape(i, options.size)) { Text(name, maxLines = 1, overflow = TextOverflow.Ellipsis) }
        }
    }

// ---- ana sayfa

@Composable
private fun Home(s: State, allowed: (() -> Unit) -> Unit, find: () -> Unit) {
    val c = MaterialTheme.colorScheme
    val blocked = s.sites.any { it.state == "Blocked" || it.state == "Dns" }
    val status = when {
        s.reachable == false -> s.t("Sorun var", "Problem")
        s.finding -> s.t("Ayar aranıyor", "Searching")
        s.adapting -> s.t("Ağa uyum sağlanıyor", "Adapting to network")
        s.waiting || s.power == "Starting" -> s.t("Açılıyor", "Starting")
        s.power == "Stopping" -> s.t("Kapanıyor", "Stopping")
        s.on -> s.t("Çalışıyor", "On")
        s.error != null || s.crashed != null -> s.t("Sorun var", "Problem")
        else -> s.t("Kapalı", "Off")
    }
    val hint = when {
        s.reachable == false && s.root -> s.t("Root izni alınamadı.", "Root access was not granted.")
        s.finding -> s.t("Bitince en iyisi seçilecek.", "The best one will be picked when done.")
        s.adapting -> s.t("Birkaç dakika sürebilir.", "It may take a few minutes.")
        s.on && blocked -> s.t("Bazı siteler açılmadı. Başka bir ayar ara.", "Some sites did not open. Search for another setup.")
        s.on -> s.t("Siteler açık. Uygulamayı kapatabilirsin.", "Sites are open. You can close the app.")
        s.power == "Off" && !s.waiting -> s.t("Engelli siteleri açmak için düğmeye bas.", "Press the button to open blocked sites.")
        else -> s.t("Birkaç saniye sürer.", "This takes a few seconds.")
    }
    Column(Modifier.fillMaxWidth().padding(top = 24.dp, bottom = 12.dp), Arrangement.spacedBy(12.dp), Alignment.CenterHorizontally) {
        val on = s.on || s.power == "Stopping"
        val source = remember { MutableInteractionSource() }
        val pressed by source.collectIsPressedAsState()
        val size by animateFloatAsState(if (pressed) 0.95f else 1f, label = "press")
        val back by animateColorAsState(if (on) c.primary else c.surfaceContainerHighest, label = "back")
        val front by animateColorAsState(if (on) c.onPrimary else c.onSurface, label = "front")
        val working = !s.canToggle && s.reachable != false
        val label = if (on) s.t("Durdur", "Stop") else s.t("Başlat", "Start")
        Box(contentAlignment = Alignment.Center) {
            if (working) CircularProgressIndicator(Modifier.size(188.dp), strokeWidth = 5.dp) else Spacer(Modifier.size(188.dp).border(5.dp, if (on) c.primary else c.outlineVariant, CircleShape))
            Box(
                Modifier.size(156.dp).scale(size).clip(CircleShape).background(back)
                    .clickable(source, ripple(), s.canToggle, role = Role.Button) { if (s.on) Unhush.act("toggle") else allowed { Unhush.act("toggle") } }
                    .semantics { contentDescription = label },
                Alignment.Center,
            ) { Symbol(Icon.Power, size = 72.dp, color = front) }
        }
        Text(status, style = MaterialTheme.typography.headlineMedium, color = if (status == s.t("Sorun var", "Problem")) c.error else c.onSurface)
        Muted(hint, Modifier.fillMaxWidth(), TextAlign.Center)
    }
    s.update?.let { v ->
        val context = LocalContext.current
        val download = s.download
        // İnince kurulumu bir kez kendiliğinden aç; vazgeçilirse düğme durur
        var asked by rememberSaveable { mutableStateOf(false) }
        LaunchedEffect(download.state) {
            if (download.state == "Ready" && asked) install(context, s, download.file)
            if (download.state == "Ready") asked = false
        }
        Notice(s, "${s.t("Yeni sürüm var:", "New version available:")} $v", bad = false) {
            when (download.state) {
                "Loading" -> {
                    LinearProgressIndicator({ download.percent / 100f }, Modifier.fillMaxWidth())
                    Muted("${s.t("İndiriliyor…", "Downloading…")} %${download.percent}")
                }
                "Ready" -> Button({ install(context, s, download.file) }) { Text(s.t("Kur", "Install")) }
                else -> {
                    if (download.state == "Failed") Muted(s.t("İndirilemedi. Yeniden dene ya da sayfadan indir.", "The download failed. Try again, or use the download page."))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Button({ asked = true; Unhush.download() }) { Text(s.t("Güncelle", "Update")) }
                        if (download.state == "Failed") OutlinedButton({ browse(context, s, s.updatePage) }) { Text(s.t("İndirme sayfası", "Download page")) }
                    }
                }
            }
        }
    }
    if (s.reachable == false && s.root) {
        Notice(s, s.t("Root modu için yetkiye izin vermelisin. Root yoksa Ayarlar'dan VPN modunu seç.", "Root mode needs your permission. If this phone is not rooted, choose VPN mode in Settings.")) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button({ Unhush.retryRoot() }) { Text(s.t("Yeniden dene", "Try again")) }
                OutlinedButton({ Unhush.root(false) }) { Text(s.t("VPN moduna geç", "Use VPN mode")) }
            }
        }
    }
    s.error?.let { Notice(s, it) }
    if (s.error == null) s.crashed?.let { Notice(s, s.t("Motor kendiliğinden kapandı.", "The engine stopped by itself.") + "\n" + it) }
    if (s.reverted) {
        Notice(s, s.t("Son ayar interneti kestiği için geri alındı. Başka bir yöntem dene.", "The last setup cut the internet, so it was undone. Try another method."))
    }
    Section {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Text(s.t("Siteler açılıyor mu?", "Do the sites open?"), Modifier.weight(1f), style = MaterialTheme.typography.titleMedium)
            val label = s.t("Yeniden dene", "Check again")
            IconButton({ Unhush.act("check") }, Modifier.semantics { contentDescription = label }, !s.busy) { Symbol(Icon.Refresh) }
        }
        s.sites.forEach {
            val (icon, color, text) = when (it.state) {
                "Checking" -> Triple(Icon.Refresh, c.onSurfaceVariant, s.t("Deneniyor…", "Checking…"))
                "Open" -> Triple(Icon.Check, c.primary, s.t("Açılıyor", "Opens"))
                "Dns" -> Triple(Icon.Warning, c.error, s.t("DNS engeli", "DNS block"))
                "Blocked" -> Triple(Icon.Cancel, c.error, s.t("Açılmıyor", "Blocked"))
                else -> Triple(Icon.Globe, c.onSurfaceVariant, s.t("Denenmedi", "Not checked"))
            }
            Row(Modifier.semantics(mergeDescendants = true) {}, Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Symbol(icon, color = color)
                Text(it.name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(text, color = color, style = MaterialTheme.typography.bodyMedium)
            }
        }
    }
    Section {
        Muted(s.t("Kullanılan ayar", "Current setup"))
        Text(s.method.name, style = MaterialTheme.typography.titleMedium)
        Muted(s.method.text)
        FilledTonalButton(find, enabled = s.canToggle && !s.busy) { Text(s.t("Bana uygun ayarı bul", "Find what works for me")) }
    }
    if (!s.finding && !s.adapting && (s.on && blocked || s.error != null || s.crashed != null || s.why != null)) WhyCard(s, allowed)
}

/** Tek neden, varsa tek düğmelik çözüm. Sorun yokken görünmez. */
@Composable
private fun WhyCard(s: State, allowed: (() -> Unit) -> Unit) = Section {
    val why = s.why
    Text(s.t("Neden açılmıyor?", "Why won't it open?"), style = MaterialTheme.typography.titleMedium)
    when {
        why == null -> Muted(s.t("Bütün kontrolleri yapar, sorunu ve çözümünü söyler.", "Runs every check, then tells you the problem and how to fix it."))
        why.text == null -> Muted(s.t("Bakılıyor, birkaç saniye sürer…", "Looking, this takes a few seconds…"))
        else -> Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Symbol(if (why.fine) Icon.Check else Icon.Warning, color = if (why.fine) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error)
            Text(why.text, style = MaterialTheme.typography.bodyMedium)
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        why?.fix?.let { Button({ allowed { Unhush.act("fix") } }, enabled = !s.busy) { Text(it) } }
        val again = if (why?.text != null) s.t("Yeniden bak", "Look again") else s.t("Nedenini bul", "Find out why")
        if (why?.fix != null) OutlinedButton({ Unhush.act("why") }, enabled = !s.busy) { Text(again) }
        else Button({ Unhush.act("why") }, enabled = !s.busy) { Text(again) }
    }
}

@Composable
private fun Muted(text: String, modifier: Modifier, align: TextAlign) =
    Text(text, modifier, MaterialTheme.colorScheme.onSurfaceVariant, textAlign = align, style = MaterialTheme.typography.bodyMedium)

// ---- siteler

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Sites(s: State, community: () -> Unit) {
    Title(s.t("Siteler", "Sites"), s.t("Hangi sitelerin engelden geçirileceğini seç.", "Choose which sites get unblocked."))
    val only = s.text("list_mode") == "Only"
    LaunchedEffect(Unit) { Unhush.act("lists", "again" to false) }
    s.community.arrived?.let { ArrivedList(s, it) }
    Section {
        Choice(listOf(true to s.t("Yalnız bunlar", "Only these"), false to s.t("Bunlar hariç", "All except")), only) { Unhush.set("list_mode" to if (it) "Only" else "Except") }
        Muted(
            if (only) s.t("Whitelist, önerilen. Listede olmayan sitelere hiç dokunulmaz.", "Whitelist, recommended. Sites not on the list are left alone.")
            else s.t("Blacklist. Bütün sitelere uygulanır. Bozulan bir site olursa buraya ekle.", "Blacklist. Applies to every site. If one breaks, add it here."),
        )
    }
    Section {
        Text(s.t("Hazır gruplar", "Ready groups"), style = MaterialTheme.typography.titleMedium)
        FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            s.presets.forEachIndexed { i, p -> FilterChip(p.on, { Unhush.act("preset", "index" to i, "on" to !p.on) }, { Text(p.name) }) }
        }
    }
    CommunityLists(s, community)
    if (s.community.canReport) ProblemSite(s)
    Apps(s)
    Section {
        var text by rememberSaveable { mutableStateOf("") }
        val add = {
            if ('.' in text) {
                Unhush.act("add_site", "text" to text)
                text = ""
            }
        }
        OutlinedTextField(
            text, { text = it }, Modifier.fillMaxWidth(), label = { Text(s.t("Site ya da liste bağlantısı ekle", "Add a site or list link")) }, placeholder = { Text("example.com") }, singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done), keyboardActions = KeyboardActions { add() },
            trailingIcon = {
                val label = s.t("Ekle", "Add")
                IconButton(add, Modifier.semantics { contentDescription = label }, '.' in text) { Symbol(Icon.Add) }
            },
        )
        s.community.link?.let { ShareLink(s, it, s.t("Listemi paylaş", "Share my list")) }
        s.list.forEach { site ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(site, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
                val label = s.t("$site sitesini çıkar", "Remove $site")
                IconButton({ Unhush.act("remove_site", "site" to site) }, Modifier.semantics { contentDescription = label }) { Symbol(Icon.Close, size = 20.dp) }
            }
        }
        if (s.list.isEmpty()) Muted(s.t("Liste boş.", "The list is empty."))
    }
}

private fun count(s: State, n: Int) = "$n ${s.t("site", if (n == 1) "site" else "sites")}"

@Composable
private fun ShareLink(s: State, link: String, label: String) {
    val context = LocalContext.current
    TextButton({ context.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, link), null)) }) { Text(label) }
}

/** Bağlantıyla gelip eklenen liste: ne geldiği görünür, istenmezse tek dokunuşla gider */
@Composable
private fun ArrivedList(s: State, list: Arrived) = Section {
    Text("${s.t("Eklendi:", "Added:")} ${list.name}", style = MaterialTheme.typography.titleMedium)
    Effect(list.effect, list.white)
    s.community.change?.let { Muted(changed(s, it)) }
    list.note?.let {
        Muted(it)
        FilledTonalButton({ Unhush.act("arrived_mode") }) {
            Text(if (list.white) s.t("Whitelist moduna geç", "Switch to whitelist mode") else s.t("Blacklist moduna geç", "Switch to blacklist mode"))
        }
    }
    SiteNames(s, list.sites)
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Button({ Unhush.act("arrived", "keep" to true) }) { Text(s.t("Tamam", "OK")) }
        OutlinedButton({ Unhush.act("arrived", "keep" to false) }) { Text(s.t("Kaldır", "Remove")) }
    }
}

/** "Whitelist: engeli açar" ya da "Blacklist: dokunmaz" */
@Composable
private fun Effect(text: String, white: Boolean) =
    Text(text, style = MaterialTheme.typography.labelLarge, color = if (white) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.tertiary)

@Composable
private fun SiteNames(s: State, sites: List<String>) {
    val more = if (sites.size > 40) " +${sites.size - 40} ${s.t("site daha", "more")}" else ""
    if (sites.isNotEmpty()) Text(sites.take(40).joinToString(", ") + more, style = MaterialTheme.typography.bodySmall)
}

/** Hazır listeler: "Ekle" kullanıcınınkine katar, listesini silmez */
@Composable
private fun CommunityLists(s: State, community: () -> Unit) = Section {
    val c = s.community
    Text(s.t("Topluluk listeleri", "Community lists"), style = MaterialTheme.typography.titleMedium)
    Muted(s.t("Kendi listene eklenir. Kaldırınca ortak siteler kalır.", "Added to your own list. Shared sites stay when you remove one."))
    if (c.arrived == null) c.change?.let { Text(changed(s, it), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary) }
    when {
        c.state == "Loading" -> LinearProgressIndicator(Modifier.fillMaxWidth())
        c.state == "Failed" -> {
            Muted(s.t("Listelere ulaşılamadı.", "The lists could not be loaded."))
            OutlinedButton({ Unhush.act("lists", "again" to true) }) { Text(s.t("Yeniden dene", "Try again")) }
        }
    }
    c.lists.forEach { list ->
        var open by rememberSaveable(list.index) { mutableStateOf(false) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Column(Modifier.weight(1f)) {
                Text(list.name)
                list.effect?.let { Effect(it, list.white) } // öteki moda eklenmiş
                Muted(listOf(count(s, list.sites.size), list.about).filter { it.isNotEmpty() }.joinToString(" · "))
            }
            when {
                list.fresh > 0 -> Button({ Unhush.act("list", "index" to list.index, "add" to true) }) { Text("${s.t("Ekle", "Add")} (${list.fresh})") }
                !list.on -> Muted(s.t("Zaten listende", "Already yours"))
            }
        }
        Row {
            TextButton({ open = !open }) { Text(if (open) s.t("Gizle", "Hide") else s.t("Siteleri gör", "Show the sites")) }
            ShareLink(s, list.link, s.t("Paylaş", "Share"))
            if (list.on) TextButton({ Unhush.act("list", "index" to list.index, "add" to false) }) { Text(s.t("Kaldır", "Remove")) }
        }
        if (open) SiteNames(s, list.sites)
    }
    OutlinedButton(community) { Text(s.t("Topluluğa göz at", "Browse the community")) }
}

/** Ortak siteler neden durdu, kullanıcı bilsin */
private fun changed(s: State, c: Change) = listOfNotNull(
    if (c.added > 0) "${count(s, c.added)} ${s.t("eklendi.", "added.")}" else null,
    if (c.removed > 0) "${count(s, c.removed)} ${s.t("silindi.", "removed.")}" else null,
    if (c.shared > 0) "${count(s, c.shared)} ${s.t("kaldı: başka listende de var ya da önceden sendeydi.", "kept: also in another list, or yours from before.")}" else null,
).joinToString(" ").ifEmpty { s.t("Bu siteler zaten listende.", "You already have these sites.") }

/** Açılmayan ya da bozulan siteyi bildirme; bildirilenler incelenip topluluk listelerine girer */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun ProblemSite(s: State) = Section {
    var site by rememberSaveable { mutableStateOf("") }
    val state = s.community.problem
    Text(s.t("Sorunlu bir site mi var?", "Trouble with a site?"), style = MaterialTheme.typography.titleMedium)
    Muted(
        s.t(
            "Bildir, topluluk listelerine ekleyelim. Sitenin adı, uygulama sürümü, sistemin, ülken ve sağlayıcının adı kaydedilir; IP adresin kaydedilmez.",
            "Report it so we can add it to the community lists. The site's name, app version, your system, country and provider are saved; your IP address is not.",
        ),
    )
    OutlinedTextField(
        site, { site = it; if (state != "Ask") Unhush.act("problem_edited") }, Modifier.fillMaxWidth(), label = { Text(s.t("Site adresi", "Site address")) },
        placeholder = { Text("example.com") }, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Uri, imeAction = ImeAction.Done),
    )
    val ready = '.' in site && state != "Sending" && state != "Sent"
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilledTonalButton({ Unhush.act("problem", "site" to site, "broken" to false) }, enabled = ready) { Text(s.t("Açılmıyor", "Won't open")) }
        FilledTonalButton({ Unhush.act("problem", "site" to site, "broken" to true) }, enabled = ready) { Text(s.t("Unhush açıkken bozuluyor", "Breaks with Unhush on")) }
    }
    when (state) {
        "Sending" -> Muted(s.t("Gönderiliyor…", "Sending…"))
        "Sent" -> Muted(s.t("Gönderildi, teşekkürler!", "Sent, thank you!"))
        "Failed" -> Text(s.t("Gönderilemedi. Biraz sonra yeniden dene.", "Could not be sent. Try again later."), color = MaterialTheme.colorScheme.error)
    }
}

private data class Installed(val id: String, val name: String)

/** Menüde görünen uygulamalar, ada göre */
private fun installed(context: Context): List<Installed> {
    val pm = context.packageManager
    val found = pm.queryIntentActivities(Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER), 0)
    return found.map { Installed(it.activityInfo.packageName, it.loadLabel(pm).toString()) }.filter { it.id != context.packageName }.distinctBy { it.id }.sortedBy { it.name.lowercase() }
}

@Composable
private fun Apps(s: State) = Section {
    Text(s.t("Uygulamalar", "Apps"), style = MaterialTheme.typography.titleMedium)
    Choice(
        listOf("All" to s.t("Hepsi", "All"), "Only" to s.t("Seçilenler", "Only picked"), "Except" to s.t("Seçilen hariç", "Not picked")), s.appMode,
    ) { Unhush.set("app_mode" to it) }
    Muted(
        when {
            s.appMode == "All" -> s.t("Bütün uygulamalara uygulanır.", "Applies to every app.")
            s.apps.isEmpty() -> s.t("Uygulama seçene kadar hepsine uygulanır.", "Applies to every app until you pick some.")
            s.appMode == "Only" -> s.t("Diğer uygulamalara dokunulmaz.", "Other apps are left alone.")
            else -> s.t("Seçtiklerine dokunulmaz. Bozulan bir uygulama olursa buraya ekle.", "The apps you pick are left alone. Add an app here if it breaks.")
        },
    )
    if (s.appMode == "All") return@Section
    val context = LocalContext.current
    // Yüzlerce uygulamanın adını okumak sürer: ekran beklemesin
    val all by produceState<List<Installed>?>(null) { value = withContext(Dispatchers.IO) { installed(context) } }
    var text by rememberSaveable { mutableStateOf("") }
    val pick = { id: String, on: Boolean -> Unhush.set("apps" to JSONArray(if (on) s.apps + id else s.apps - id)) }
    val names = all.orEmpty().associate { it.id to it.name }
    s.apps.forEach { AppRow(names[it] ?: it, true) { on -> pick(it, on) } }
    OutlinedTextField(text, { text = it }, Modifier.fillMaxWidth(), label = { Text(s.t("Uygulama ara", "Search apps")) }, singleLine = true)
    if (all == null) LinearProgressIndicator(Modifier.fillMaxWidth())
    val found = all.orEmpty().filter { it.id !in s.apps && (it.name.contains(text.trim(), true) || it.id.contains(text.trim(), true)) }
    found.take(if (text.isBlank()) 8 else 30).forEach { AppRow(it.name, false) { on -> pick(it.id, on) } }
    if (text.isBlank() && found.size > 8) Muted(s.t("${found.size - 8} uygulama daha var, adıyla ara.", "${found.size - 8} more apps, search by name."))
}

@Composable
private fun AppRow(name: String, on: Boolean, change: (Boolean) -> Unit) = Row(
    Modifier.fillMaxWidth().toggleable(on, role = Role.Checkbox, onValueChange = change), verticalAlignment = Alignment.CenterVertically,
) {
    Text(name, Modifier.weight(1f), maxLines = 1, overflow = TextOverflow.Ellipsis)
    Checkbox(on, null, Modifier.padding(12.dp))
}

// ---- yöntemler

@Composable
private fun Methods(s: State, find: (Boolean) -> Unit) {
    Title(s.t("Yöntemler", "Methods"), s.t("Her ağda başka bir yöntem işe yarar. En kolayı aratmaktır.", "Different networks need different methods. Searching is easiest."))
    val f = s.finder
    Section {
        when {
            f == null -> {
                Text(s.t("Bana uygun ayarı bul", "Find what works for me"), style = MaterialTheme.typography.titleMedium)
                Muted(s.t("Sitelerini tek tek dener ve işe yarayanı açar.", "Tries your sites with each method and turns on the one that works."))
                Button({ find(false) }, enabled = s.canToggle) { Text(s.t("Ara", "Search")) }
            }
            f.title == null -> {
                Text(f.current, style = MaterialTheme.typography.titleMedium)
                LinearProgressIndicator({ f.tried.size / f.total.toFloat() }, Modifier.fillMaxWidth())
                Muted("${f.tried.size} / ${f.total}")
                OutlinedButton({ Unhush.act("cancel_find") }, enabled = !f.cancelling) { Text(if (f.cancelling) s.t("Bırakılıyor…", "Stopping…") else s.t("Aramayı bırak", "Stop searching")) }
            }
            else -> {
                Text(f.title, style = MaterialTheme.typography.titleMedium)
                f.text?.takeIf { it.isNotEmpty() }?.let { Muted(it) }
                s.conflicts.forEach { Muted("• $it") }
                Button({ find(f.more) }, enabled = s.canToggle) { Text(if (f.more) s.t("Derin ara", "Search deeper") else s.t("Yeniden ara", "Search again")) }
            }
        }
    }
    Share(s)
    Section {
        s.methods.forEach { m ->
            val tried = f?.tried?.find { it.id == m.id }
            Row(
                Modifier.fillMaxWidth().clip(RoundedCornerShape(12.dp)).selectable(m.id == s.method.id, !s.finding, Role.RadioButton) { Unhush.act("method", "id" to m.id) }.padding(vertical = 6.dp),
                Arrangement.spacedBy(12.dp), Alignment.CenterVertically,
            ) {
                RadioButton(m.id == s.method.id, null, enabled = !s.finding)
                Column(Modifier.weight(1f)) {
                    Text(m.name)
                    Muted(m.text)
                }
                if (tried != null) {
                    Text("${tried.opened}/${tried.of}", color = if (tried.opened == tried.of) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
        }
    }
}

private fun shareText(s: State) = s.t(
    "Aynı sağlayıcıyı kullananlara yardım eder. Sağlayıcının adı ve ülken de kaydedilir; IP adresin ve kendi eklediğin siteler kaydedilmez.",
    "It helps others on your provider. Your provider's name and country are saved too; your IP address and the sites you added yourself are not.",
)

/** Arama bitince hangi sayfada olunursa olunsun bir kez sorar; geçiştirilirse Yöntemler sayfasındaki kart durur */
@Composable
private fun ShareDialog(s: State) {
    var waiting by rememberSaveable { mutableStateOf(false) }
    LaunchedEffect(s.finding) { if (s.finding) waiting = true }
    val (state, report) = s.share ?: return
    if (!waiting || s.finding || state != "Ask") return
    var open by remember { mutableStateOf(false) }
    AlertDialog(
        { waiting = false },
        { Button({ Unhush.act("share"); waiting = false }) { Text(s.t("Gönder", "Send")) } },
        dismissButton = { TextButton({ waiting = false }) { Text(s.t("Şimdi değil", "Not now")) } },
        title = { Text(s.t("Sonucu paylaşmak ister misin?", "Share the result?")) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
                Text(shareText(s))
                TextButton({ open = !open }) { Text(if (open) s.t("Gizle", "Hide") else s.t("Ne gidecek?", "What is sent?")) }
                if (open) Text(report, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
                TextButton({ Unhush.set("ask_share" to false) }) { Text(s.t("Bir daha sorma", "Don't ask again")) }
            }
        },
    )
}

/** Arama bitince: sonucu bize yollamak ister misin */
@Composable
private fun Share(s: State) {
    val (state, report) = s.share ?: return
    Section {
        if (state == "Sent") {
            Text(s.t("Gönderildi, teşekkürler!", "Sent, thank you!"))
            return@Section
        }
        Text(s.t("Sonucu paylaşmak ister misin?", "Share the result?"), style = MaterialTheme.typography.titleMedium)
        Muted(shareText(s))
        if (state == "Failed") Text(s.t("Gönderilemedi. Biraz sonra yeniden dene.", "Could not be sent. Try again later."), color = MaterialTheme.colorScheme.error)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Button({ Unhush.act("share") }, enabled = state != "Sending") { Text(if (state == "Sending") s.t("Gönderiliyor…", "Sending…") else s.t("Gönder", "Send")) }
            OutlinedButton({ Unhush.set("ask_share" to false) }, enabled = state != "Sending") { Text(s.t("Bir daha sorma", "Don't ask again")) }
        }
        var open by remember { mutableStateOf(false) }
        TextButton({ open = !open }) { Text(if (open) s.t("Gizle", "Hide") else s.t("Ne gidecek?", "What is sent?")) }
        if (open) Text(report, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
    }
}

/** İndirilen ve özeti doğrulanan sürümü sistemin kurucusuna verir; imzayı ve onayı o sorar. */
private fun install(context: Context, s: State, file: String) = try {
    val uri = FileProvider.getUriForFile(context, "app.unhush.files", File(file))
    context.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
} catch (_: ActivityNotFoundException) {
    browse(context, s, s.updatePage)
}

internal fun browse(context: Context, s: State, url: String) = try {
    context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
} catch (_: ActivityNotFoundException) {
    Toast.makeText(context, s.t("Tarayıcı bulunamadı", "No browser found"), Toast.LENGTH_SHORT).show()
}

private fun copy(context: Context, s: State, text: String) {
    context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Unhush", text))
    // Android 13'ten beri sistem kendisi gösteriyor
    if (android.os.Build.VERSION.SDK_INT < 33) Toast.makeText(context, s.t("Kopyalandı", "Copied"), Toast.LENGTH_SHORT).show()
}

/** Çalışan ayarı başkasına vermek ya da başkasınınkini almak */
@Composable
private fun Exchange(s: State) = Section {
    val context = LocalContext.current
    Text(s.t("Ayarları aktar", "Move settings"), style = MaterialTheme.typography.titleMedium)
    Muted(
        s.t(
            "Çalışan ayarını arkadaşına ya da başka cihazına ver. Yöntem ve site listen gider; tema ve uygulama seçimi gitmez.",
            "Give your working setup to a friend or another device. It has your method and site list, not your theme or picked apps.",
        ),
    )
    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        FilledTonalButton({
            val send = Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, Native.export())
            context.startActivity(Intent.createChooser(send, null))
        }) { Text(s.t("Paylaş", "Share")) }
        FilledTonalButton({ copy(context, s, Native.export()) }) { Text(s.t("Kodu kopyala", "Copy code")) }
    }
    var code by remember { mutableStateOf("") }
    val found = remember(code, s.method.id, s.tr) { if (code.isBlank()) null else Native.preview(code).takeIf { it != "null" }?.let(::JSONObject) }
    val focus = LocalFocusManager.current
    // Klavye aşağıdaki düğmeyi kapatmasın
    LaunchedEffect(found != null) { if (found != null) focus.clearFocus() }
    OutlinedTextField(
        code, { code = it }, Modifier.fillMaxWidth(), label = { Text(s.t("Sana verilen kod", "A code you were given")) }, maxLines = 3, isError = code.isNotBlank() && found == null,
        supportingText = if (code.isNotBlank() && found == null) ({ Text(s.t("Bu geçerli bir ayar kodu değil.", "This is not a valid settings code.")) }) else null,
    )
    if (found != null) {
        val method = if (found.isNull("method")) s.t("bu cihazda yok, seninki kalır", "not on this device, yours stays") else found.getString("method")
        Muted("${s.t("Yöntem", "Method")}: $method, ${found.getInt("sites")} ${s.t("site. Şimdiki site listenin yerine geçer.", "sites. Replaces your current site list.")}")
        Button({ Unhush.act("import", "code" to code); code = "" }, enabled = !s.finding) { Text(s.t("Bu ayarı kullan", "Use this setup")) }
    }
}

// ---- ayarlar

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SettingsPage(s: State, advanced: () -> Unit) {
    Title(s.t("Ayarlar", "Settings"), s.t("Değişiklikler kendiliğinden kaydedilir.", "Changes are saved automatically."))
    Section {
        Text(s.t("Çalışma şekli", "How it works"), style = MaterialTheme.typography.titleMedium)
        Choice(listOf(false to "VPN", true to "Root"), s.root) { if (it != s.root) Unhush.root(it) }
        Muted(
            if (s.root) s.t("zapret2 motoru root ile çalışır. Daha çok yöntemi vardır, VPN yuvasını boş bırakır.", "The zapret2 engine runs as root. It has more methods and leaves the VPN slot free.")
            else s.t("Root gerekmez. Trafik telefondan çıkmadan düzenlenir, başka bir sunucuya gitmez. Aynı anda başka VPN açılamaz.", "No root needed. Traffic is adjusted on the phone and does not go to another server. No other VPN can run at the same time."),
        )
        val ask by Unhush.rootAsk.collectAsState()
        if (ask == Unhush.RootAsk.Asking) Muted(s.t("Root izni bekleniyor…", "Waiting for root access…"))
        if (ask == Unhush.RootAsk.Refused) {
            Notice(s, s.t("Root izni yok, VPN modunda kalındı. Root yöneticinde (APatch, KernelSU, Magisk) Unhush'a izin verip yeniden seç.", "No root access, so VPN mode was kept. Allow Unhush in your root manager (APatch, KernelSU, Magisk), then choose Root again."))
        }
    }
    Section {
        Switch(s.t("Telefon açılınca başlat", "Start with the phone"), s.t("Siteler sen bir şey yapmadan açılır.", "Sites open without you doing anything."), s.autostart, s.reachable == true) { Unhush.act("autostart", "on" to it) }
        Switch(s.t("Ağ değişince uyum sağla", "Adapt when the network changes"), s.t("Yeni ağda siteler açılmazsa uygun ayarı bulur ve hatırlar.", "If sites stop opening on a new network, it finds and remembers a setup that works."), s.flag("adapt")) { Unhush.set("adapt" to it) }
        Switch(s.t("Şifreli DNS", "Encrypted DNS"), s.t("Site adresleri Cloudflare'e şifreli sorulur; sağlayıcı yanlış adres veremez.", "Site addresses are asked from Cloudflare over encryption, so your provider cannot fake them."), s.flag("dns")) { Unhush.set("dns" to it) }
        Switch(s.t("Discord sesli sohbet ve yayın", "Discord voice and streams"), s.t("Ses ve yayın bağlantılarını da açar.", "Unblocks voice and stream connections too."), s.flag("voice")) { Unhush.set("voice" to it) }
        Switch(s.t("Arama sonucunu paylaşmayı sor", "Ask to share search results"), s.t("Sorulur, sen göndermeden bir şey gitmez.", "You are asked; nothing is sent until you press Send."), s.flag("ask_share")) { Unhush.set("ask_share" to it) }
    }
    Exchange(s)
    Section {
        Text(s.t("Renkler", "Colors"), style = MaterialTheme.typography.titleMedium)
        val palettes = remember(s.tr) { JSONArray(Native.palettes()).let { a -> List(a.length()) { a.getJSONObject(it) } } }
        val current = s.text("theme_palette")
        FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            if (dynamicColors) Swatch(phoneColors(LocalContext.current, isSystemInDarkTheme()).primary, s.t("Telefonun rengi", "Phone colors"), current == "System") { Unhush.set("theme_palette" to "System") }
            palettes.forEach { p -> Swatch(parseColor(p.getString("color")), p.getString("name"), current == p.getString("id")) { Unhush.set("theme_palette" to p.getString("id")) } }
        }
    }
    Section {
        Text(s.t("Dil", "Language"), style = MaterialTheme.typography.titleMedium)
        Choice(listOf("Tr" to "Türkçe", "En" to "English"), s.text("lang")) { Unhush.set("lang" to it) }
    }
    Section {
        Text(s.t("Gelişmiş", "Advanced"), style = MaterialTheme.typography.titleMedium)
        Muted(s.t("Portlar, motor parametreleri, sorun raporu ve sıfırlama.", "Ports, engine parameters, problem report and reset."))
        FilledTonalButton(advanced) { Text(s.t("Aç", "Open")) }
    }
}

@Composable
private fun Swatch(color: Color, name: String, selected: Boolean, pick: () -> Unit) =
    Column(
        Modifier.width(80.dp).clip(RoundedCornerShape(12.dp)).selectable(selected, role = Role.RadioButton, onClick = pick).padding(4.dp),
        Arrangement.spacedBy(4.dp), Alignment.CenterHorizontally,
    ) {
        val ring = if (selected) MaterialTheme.colorScheme.onSurface else Color.Transparent
        Box(Modifier.size(44.dp).border(3.dp, ring, CircleShape).padding(5.dp).background(color, CircleShape))
        Text(name, style = MaterialTheme.typography.labelSmall, textAlign = TextAlign.Center, maxLines = 2, minLines = 2, overflow = TextOverflow.Ellipsis)
    }

// ---- gelişmiş

@Composable
private fun Advanced(s: State) {
    val context = LocalContext.current
    fun copy(text: String) = copy(context, s, text)
    Title(s.t("Gelişmiş", "Advanced"), s.t("Ne yaptığını biliyorsan değiştir. Bozulursa sıfırlayabilirsin.", "Change these only if you know what they do. You can always reset."))
    Section {
        Text(s.t("Motor parametreleri", "Engine parameters"), style = MaterialTheme.typography.titleMedium)
        Muted(s.method.name)
        Text(s.method.params, style = MaterialTheme.typography.bodySmall, fontFamily = FontFamily.Monospace)
        FilledTonalButton({ copy(s.method.params) }) { Text(s.t("Kopyala", "Copy")) }
    }
    Section {
        Ports(s.t("TCP portları", "TCP ports"), s.t("Web siteleri 443 kullanır. Discord'unkiler kendiliğinden eklenir.", "Websites use 443. Discord's are added by themselves."), s.text("tcp_ports"), s.tcpOk) { Unhush.set("tcp_ports" to it) }
        Ports(s.t("UDP portları", "UDP ports"), s.t("Discord sesli sohbet için.", "For Discord voice chat."), s.text("udp_ports"), s.udpOk) { Unhush.set("udp_ports" to it) }
        Text(s.t("Bekleme süresi", "Timeout"))
        Choice(listOf(3, 5, 10).map { it to s.t("$it sn", "$it s") }, s.settings.optInt("timeout")) { Unhush.set("timeout" to it) }
    }
    Section {
        Text(s.t("Sorun raporu", "Problem report"), style = MaterialTheme.typography.titleMedium)
        Muted(s.t("Yardım isterken paylaş. IP adresin ve site listen içinde yok.", "Share it when asking for help. It has no IP address or site list."))
        Muted(s.t("GitHub sayfası raporla dolu açılır. Okuyup kendin gönderirsin, herkes görebilir.", "The GitHub page opens filled with the report. You read it and send it yourself; anyone can see it."))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilledTonalButton({ copy(Native.report()) }) { Text(s.t("Kopyala", "Copy")) }
            FilledTonalButton({ browse(context, s, Native.issue()) }) { Text(s.t("GitHub'da bildir", "Report on GitHub")) }
        }
        Row {
            var sure by remember { mutableStateOf(false) }
            OutlinedButton({ sure = true }) { Text(s.t("Ayarları sıfırla", "Reset settings")) }
            if (sure) {
                AlertDialog(
                    { sure = false }, { TextButton({ Unhush.act("reset"); sure = false }) { Text(s.t("Sıfırla", "Reset")) } },
                    dismissButton = { TextButton({ sure = false }) { Text(s.t("Vazgeç", "Cancel")) } },
                    title = { Text(s.t("Ayarlar sıfırlansın mı?", "Reset settings?")) },
                    text = { Text(s.t("Site listen de ilk haline döner.", "Your site list also goes back to the original.")) },
                )
            }
        }
    }
    Muted("Unhush ${s.version} · ${s.engine}", Modifier.padding(4.dp))
}

/** Yazarken imleç kaymasın diye metin burada tutulur; dışarıdan değişirse (sıfırlama) yenilenir. */
@Composable
private fun Ports(label: String, hint: String, value: String, ok: Boolean, change: (String) -> Unit) {
    var text by remember { mutableStateOf(value) }
    var sent by remember { mutableStateOf(value) }
    if (value != sent && text == sent) text = value
    if (value == text) sent = value
    OutlinedTextField(
        text, { text = it; sent = it; change(it) }, Modifier.fillMaxWidth(), label = { Text(label) }, singleLine = true, isError = !ok,
        supportingText = { Text(hint) }, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Ascii),
    )
}
