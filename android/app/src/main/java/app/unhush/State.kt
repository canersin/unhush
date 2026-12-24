package app.unhush

import org.json.JSONArray
import org.json.JSONObject

data class Site(val name: String, val host: String, val state: String)
data class Tried(val id: String, val name: String, val opened: Int, val of: Int)
data class Method(val id: String, val name: String, val text: String, val params: String = "")
data class Preset(val name: String, val on: Boolean)
data class Finder(
    val deep: Boolean, val total: Int, val current: String, val cancelling: Boolean, val tried: List<Tried>,
    val title: String?, val text: String?, val more: Boolean,
)

/** "Neden açılmıyor?"; `text` yoksa hâlâ bakılıyor */
data class Why(val text: String?, val fine: Boolean, val fix: String?)

/** Topluluk listesi; `fresh`: kullanıcıda olmayan site sayısı */
data class SiteList(val index: Int, val name: String, val about: String, val sites: List<String>, val fresh: Int, val on: Boolean, val white: Boolean, val effect: String, val link: String)

/** Liste açılınca ya da kapatılınca ne oldu; `shared`: ortak olduğu için kalan */
data class Change(val added: Int, val removed: Int, val shared: Int)

/** Bağlantıyla gelip eklenen liste; `note`: öteki moda aitse neden etkisi görünmediği */
data class Arrived(val name: String, val sites: List<String>, val white: Boolean, val effect: String, val note: String?)

/** `state`: Loading, Ready ya da Failed; `problem`: Ask, Sending, Sent ya da Failed */
data class Community(
    val state: String, val lists: List<SiteList>, val change: Change?, val problem: String, val canReport: Boolean, val arrived: Arrived?, val link: String?, val page: String,
)

/** Idle, Loading, Ready ya da Failed */
data class Download(val state: String, val percent: Int, val file: String)

/** Rust'ın `state` yanıtı */
data class State(
    val power: String, val reachable: Boolean?, val adapting: Boolean, val finding: Boolean, val canToggle: Boolean, val busy: Boolean,
    val autostart: Boolean, val settling: Boolean, val keep: Boolean, val tunnel: Boolean, val sites: List<Site>,
    val error: String?, val crashed: String?, val reverted: Boolean, val conflicts: List<String>, val finder: Finder?, val community: Community,
    val presets: List<Preset>, val list: List<String>, val method: Method, val methods: List<Method>,
    val tcpOk: Boolean, val udpOk: Boolean, val settings: JSONObject, val colors: Map<String, String>?, val version: String, val engine: String,
    private val raw: JSONObject,
) {
    val tr = settings.optString("lang") == "Tr"
    val root = settings.optBoolean("root")
    val on = power == "On"
    /** All, Only ya da Except; `apps` paket adlarıdır */
    val appMode: String = settings.optString("app_mode", "All")
    val apps: List<String> = settings.optJSONArray("apps")?.let { a -> List(a.length()) { a.getString(it) } } ?: emptyList()
    /** İstek alındı, servis henüz işlemedi */
    val waiting get() = keep && power == "Off" && !finding

    /** Paylaşma sorulacaksa: Ask, Sending, Sent ya da Failed ve gidecek metin */
    val share get() = raw.optJSONObject("share")?.let { it.getString("state") to it.getString("report") }
    /** Daha yeni sürüm varsa numarası */
    val update get() = if (raw.isNull("update")) null else raw.getString("update")
    val why get() = raw.optJSONObject("why")?.let { Why(if (it.optBoolean("looking")) null else it.getString("text"), it.optBoolean("fine"), it.text("fix")) }
    val download get() = raw.getJSONObject("download").let { Download(it.getString("state"), it.optInt("percent"), it.optString("file")) }
    val updatePage: String get() = raw.getString("update_page")

    fun t(tr: String, en: String) = if (this.tr) tr else en
    fun flag(key: String) = settings.optBoolean(key)
    fun text(key: String): String = settings.optString(key)

    companion object {
        private fun <T> JSONArray.map(f: (JSONObject) -> T) = List(length()) { f(getJSONObject(it)) }
        private fun JSONArray.strings() = List(length()) { getString(it) }
        private fun JSONObject.text(key: String) = if (isNull(key)) null else getString(key)
        private fun JSONObject.method() = Method(getString("id"), getString("name"), getString("text"), optString("params"))

        fun parse(j: JSONObject): State? {
            if (!j.has("power")) return null
            return State(
                power = j.getString("power"), reachable = if (j.isNull("reachable")) null else j.getBoolean("reachable"),
                adapting = j.getBoolean("adapting"), finding = j.getBoolean("finding"), canToggle = j.getBoolean("can_toggle"), busy = j.getBoolean("busy"),
                autostart = j.getBoolean("autostart"), settling = j.getBoolean("settling"), keep = j.getBoolean("keep"), tunnel = j.getBoolean("tunnel"),
                sites = j.getJSONArray("sites").map { Site(it.getString("name"), it.getString("host"), it.getString("state")) },
                error = j.text("error"), crashed = j.text("crashed"), reverted = j.getBoolean("reverted"), conflicts = j.getJSONArray("conflicts").strings(),
                finder = j.optJSONObject("finder")?.let { f ->
                    Finder(
                        f.getBoolean("deep"), f.getInt("total"), f.getString("current"), f.getBoolean("cancelling"),
                        f.getJSONArray("tried").map { Tried(it.getString("id"), it.getString("name"), it.getInt("opened"), it.getInt("of")) },
                        f.text("title"), f.text("text"), f.getBoolean("more"),
                    )
                },
                community = j.getJSONObject("community").let { c ->
                    Community(
                        c.getString("state"),
                        c.getJSONArray("lists").map {
                            SiteList(it.getInt("index"), it.getString("name"), it.getString("about"), it.getJSONArray("sites").strings(), it.getInt("new"), it.getBoolean("on"), it.getBoolean("white"), it.getString("effect"), it.getString("link"))
                        },
                        c.optJSONObject("change")?.let { Change(it.getInt("added"), it.getInt("removed"), it.getInt("shared")) }, c.getString("problem"), c.getBoolean("can_report"),
                        c.optJSONObject("arrived")?.let { Arrived(it.getString("name"), it.getJSONArray("sites").strings(), it.getBoolean("white"), it.getString("effect"), it.text("note")) }, c.text("link"), c.getString("page"),
                    )
                },
                presets = j.getJSONArray("presets").map { Preset(it.getString("name"), it.getBoolean("on")) },
                list = j.getJSONArray("list").strings(), method = j.getJSONObject("method").method(), methods = j.getJSONArray("methods").map { it.method() },
                tcpOk = j.getBoolean("tcp_ok"), udpOk = j.getBoolean("udp_ok"), settings = j.getJSONObject("settings"),
                colors = j.optJSONObject("colors")?.let { c -> c.keys().asSequence().associateWith { c.getString(it) } },
                version = j.getString("version"), engine = j.getString("engine"), raw = j,
            )
        }
    }
}
