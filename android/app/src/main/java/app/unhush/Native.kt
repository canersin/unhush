package app.unhush

/** Rust köprüsü (android/native). İş kuralları orada; burası yalnız çağırır. */
object Native {
    init {
        System.loadLibrary("unhush_android")
    }

    @JvmStatic external fun init(dir: String, files: String, dynamic: Boolean, updates: Boolean)
    @JvmStatic external fun state(): String
    @JvmStatic external fun act(request: String)
    @JvmStatic external fun mode(root: Boolean): Boolean
    @JvmStatic external fun retryRoot()
    @JvmStatic external fun network(dns: String)
    @JvmStatic external fun report(): String

    /** Raporla dolu GitHub sorun sayfasının adresi */
    @JvmStatic external fun issue(): String
    @JvmStatic external fun palettes(): String

    /** Yeni sürümü indirir; ilerleme `state` içinde */
    @JvmStatic external fun download()

    /** Çalışan ayar, başkasına verilecek kod olarak */
    @JvmStatic external fun export(): String

    /** Kodun ne yapacağı (JSON): `method`, `sites`; geçersizse "null" */
    @JvmStatic external fun preview(code: String): String

    /** `fd`, `tunnelStop` dönene kadar açık kalmalı. */
    @JvmStatic external fun tunnelStart(fd: Int, mtu: Int)
    @JvmStatic external fun tunnelStop()

    /** Rust'ın kendi iş parçacıklarından çağrılır. */
    @JvmStatic fun changed() = Unhush.refresh()
}
