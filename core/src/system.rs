//! Linux ve FreeBSD: sistemde ne oldugunu sinar, eksigi ve cozumunu soyler. Root gerekmez, hicbir seyi degistirmez.
//! Dagitim adina bakilmaz; hangi paket yoneticisi varsa komutu ona gore onerilir.
use crate::i18n::Lang;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::OnceLock,
};

/// Servisi bu programin kurdugu, eksikleri sinanabilen sistemler
pub const SUPPORTED: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Init {
    Systemd,
    OpenRc,
    Runit,
    S6,
    Dinit,
    Sysv,
    /// OpenWrt
    Procd,
    /// Kendi init'i olmayan modemlerde /opt altindaki ek sistem (Keenetic, Asus)
    Entware,
    /// FreeBSD
    Rc,
}

const ENTWARE: &str = "/opt/etc/init.d/rc.func";

fn openwrt() -> bool {
    Path::new("/etc/openwrt_release").exists()
}

fn entware() -> bool {
    init() == Ok(Init::Entware)
}

/// Servisin calisirken kullandigi klasor; yeniden baslatinca bosalir.
pub fn run_dir() -> PathBuf {
    // Bazi modemlerde /run yok
    let base = ["/run", "/var/run"].into_iter().find(|d| Path::new(d).is_dir()).unwrap_or("/tmp");
    Path::new(base).join("unhush")
}

/// Servisin hatirladiklari. OpenWrt'de /var bellektedir, modemlerde kalici tek yer /opt'tur.
pub fn state_dir() -> PathBuf {
    if cfg!(target_os = "freebsd") {
        "/var/db/unhush"
    } else if openwrt() {
        "/etc/unhush"
    } else if entware() {
        "/opt/etc/unhush"
    } else {
        "/var/lib/unhush"
    }
    .into()
}

/// Err: PID 1'in adi
pub fn init() -> Result<Init, String> {
    if cfg!(target_os = "freebsd") {
        return Ok(Init::Rc);
    }
    let pid1 = read("/proc/1/comm");
    let pid1 = pid1.trim();
    let dir = |d: &str| Path::new(d).is_dir();
    Ok(if dir("/run/systemd/system") {
        Init::Systemd
    } else if openwrt() {
        Init::Procd
    } else if pid1 == "dinit" {
        Init::Dinit
    } else if pid1.starts_with("runit") || dir("/run/runit") {
        Init::Runit
    } else if pid1.starts_with("s6-svscan") || dir("/run/s6-rc") || dir("/run/s6") {
        Init::S6
    } else if dir("/run/openrc") || pid1 == "openrc-init" {
        Init::OpenRc
    } else if Path::new(ENTWARE).exists() {
        Init::Entware
    } else if dir("/etc/init.d") {
        Init::Sysv
    } else {
        return Err(pid1.to_owned());
    })
}

const DIRS: [&str; 10] =
    ["/usr/bin", "/usr/sbin", "/bin", "/sbin", "/usr/local/bin", "/usr/local/sbin", "/run/current-system/sw/bin", "/command", "/opt/sbin", "/opt/bin"];

/// Adresi tarayicida acar; masaustu yoksa false.
pub fn open_page(url: &str) -> bool {
    let (program, args): (&str, &[&str]) = if cfg!(windows) {
        ("rundll32", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", &[])
    } else if ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|k| std::env::var_os(k).is_some()) {
        ("xdg-open", &[])
    } else {
        return false;
    };
    let quiet = std::process::Stdio::null;
    std::process::Command::new(program).args(args).arg(url).stdin(quiet()).stdout(quiet()).stderr(quiet()).spawn().is_ok()
}

pub fn program(name: &str) -> Option<PathBuf> {
    DIRS.iter().map(|d| Path::new(d).join(name)).find(|p| p.exists())
}

fn read(path: &str) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

/// Dagitim paketinin koydugu systemd servisi ve calistirdigi program
pub const PACKAGED_UNIT: &str = "/usr/lib/systemd/system/unhush.service";
pub const PACKAGED_EXE: &str = "/usr/lib/unhush/unhush-service";

/// Servisin kayitli oldugu dosyalar
const REGISTERED: [&str; 10] = [
    "/etc/systemd/system/unhush.service",
    // Servis dosyasi paketten geliyorsa: acilista baslamasi istenmis
    "/etc/systemd/system/multi-user.target.wants/unhush.service",
    "/etc/init.d/unhush",
    "/etc/sv/unhush",
    "/etc/runit/sv/unhush",
    "/etc/s6/sv/unhush",
    "/etc/dinit.d/unhush",
    "/var/lib/unhush/s6",
    "/opt/etc/init.d/S95unhush",
    "/usr/local/etc/rc.d/unhush",
];

pub fn registered() -> bool {
    REGISTERED.iter().any(|p| Path::new(p).exists())
}

/// Bu programin yanindaki servis
pub fn service_exe() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.join("unhush-service")).filter(|p| p.exists())
}

/// Sistemde kurulu baska bir zapret. Dokunulmaz, yalniz soylenir.
pub fn other_zapret() -> Option<&'static str> {
    // Arch paketinde motorumuz zapret2 paketindendir: kurulu olmasi degil, kendi servisinin acik olmasi cakisir
    let shared = service_exe().is_some_and(|p| p.with_file_name("engine").join("nfqws2").is_symlink());
    let harmless = |p: &str| shared && ["/opt/zapret2", "/usr/lib/systemd/system/zapret2.service"].contains(&p);
    let known = [
        "/opt/zapret2",
        "/opt/zapret",
        "/etc/systemd/system/zapret2.service",
        "/etc/systemd/system/multi-user.target.wants/zapret2.service",
        "/etc/systemd/system/zapret.service",
        "/usr/lib/systemd/system/zapret2.service",
        "/usr/lib/systemd/system/zapret.service",
        "/etc/init.d/zapret2",
        "/etc/init.d/zapret",
        "/etc/sv/zapret2",
        "/etc/sv/zapret",
    ];
    known.into_iter().find(|p| !harmless(p) && Path::new(p).exists())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    Service,
    Init,
    Firewall,
    Kernel,
    Cpu,
    Writable,
    Security,
    OtherZapret,
    /// Modemin trafigi guvenlik duvarini atlatarak hizlandirmasi
    Offload,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Ok,
    /// Calisir ama bilinmesi iyi olur
    Warn,
    Missing,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Check {
    pub item: Item,
    pub state: State,
    /// Teknik ayrinti
    pub detail: String,
    /// "Duzelt" dugmesinin root olarak calistiracagi komut
    pub fix: Option<Vec<String>>,
}

/// `running`: servis yanit veriyor mu
pub fn checks(running: bool) -> Vec<Check> {
    let mut out = vec![];
    let mut add = |item, state, detail: String, fix| out.push(Check { item, state, detail, fix });
    let nixos = Path::new("/etc/NIXOS").exists();

    let init = init();
    let install = service_exe().map(|e| vec![e.display().to_string(), "install".into()]);
    let possible = init.is_ok() && !nixos;
    match (running, registered()) {
        (true, _) => add(Item::Service, State::Ok, String::new(), None),
        (false, false) => add(Item::Service, State::Missing, String::new(), install.filter(|_| possible)),
        (false, true) => add(Item::Service, State::Missing, "registered, not answering".into(), install.filter(|_| possible)),
    }
    match &init {
        Ok(i) => add(Item::Init, State::Ok, format!("{i:?}"), None),
        Err(pid1) => add(Item::Init, State::Missing, format!("PID 1: {pid1}"), None),
    }

    let (nft, ipt) = (program("nft"), program("iptables").is_some());
    match (&nft, ipt) {
        _ if cfg!(target_os = "freebsd") => add(Item::Firewall, if program("ipfw").is_some() { State::Ok } else { State::Missing }, "ipfw".into(), None),
        (Some(p), _) => add(Item::Firewall, State::Ok, format!("nftables ({})", p.display()), None),
        (None, true) => add(Item::Firewall, State::Ok, "iptables".into(), None),
        _ => add(Item::Firewall, State::Missing, "nft, iptables".into(), package("nftables")),
    }

    let needed: &[&str] = if nft.is_some() { &["nfnetlink_queue", "nft_queue"] } else { &["nfnetlink_queue", "xt_NFQUEUE"] };
    let (state, detail) = kernel(needed);
    let fix = if state == State::Missing && openwrt() { package(if nft.is_some() { "kmod-nft-queue" } else { "kmod-ipt-nfqueue" }) } else { None };
    add(Item::Kernel, state, detail, fix);

    let cpu = std::env::consts::ARCH;
    add(Item::Cpu, if ["x86_64", "aarch64", "arm"].contains(&cpu) { State::Ok } else { State::Missing }, cpu.into(), None);

    if nixos || read_only("/etc") {
        add(Item::Writable, State::Missing, if nixos { "NixOS" } else { "/etc: ro" }.into(), None);
    }
    if !running && registered() && read("/sys/fs/selinux/enforce").trim() == "1" {
        add(Item::Security, State::Warn, "SELinux: enforcing\nausearch -m avc -c unhush-service".into(), None);
    }
    if openwrt() && offloading(&read("/etc/config/firewall")) {
        add(Item::Offload, State::Warn, "/etc/config/firewall: flow_offloading".into(), None);
    }
    if let Some(p) = other_zapret() {
        add(Item::OtherZapret, State::Warn, p.into(), None);
    }
    out
}

/// `option flow_offloading '1'` satiri acik mi
fn offloading(config: &str) -> bool {
    config
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>())
        .any(|w| matches!(w[..], ["option", "flow_offloading", v] if v.trim_matches(['\'', '"']) == "1"))
}

fn kernel(needed: &[&str]) -> (State, String) {
    if cfg!(target_os = "freebsd") {
        let missing: Vec<_> = ["ipfw", "ipdivert"].into_iter().filter(|m| !Path::new("/boot/kernel").join(format!("{m}.ko")).exists()).collect();
        return (if missing.is_empty() { State::Ok } else { State::Missing }, format!("FreeBSD {}", missing.join(", ")));
    }
    let release = read("/proc/sys/kernel/osrelease").trim().to_owned();
    let dirs = [format!("/lib/modules/{release}"), format!("/usr/lib/modules/{release}"), format!("/run/booted-system/kernel-modules/lib/modules/{release}")];
    let loaded = |m: &str| Path::new("/sys/module").join(m).exists();
    // Modemlerde liste (modules.dep) yok, moduller duz dosya olarak durur; cekirdege gomulu de olabilir
    if openwrt() || entware() {
        let missing: Vec<_> = needed.iter().filter(|m| !loaded(m) && !dirs.iter().any(|d| Path::new(d).join(format!("{m}.ko")).exists())).copied().collect();
        return match missing[..] {
            [] => (State::Ok, format!("Linux {release}")),
            _ if openwrt() => (State::Missing, format!("Linux {release}: {}", missing.join(", "))),
            _ => (State::Warn, format!("Linux {release}: {} ?", missing.join(", "))),
        };
    }
    let Some(dir) = dirs.iter().find(|d| Path::new(d).join("modules.dep").exists()) else {
        // Cekirdek guncellendi ama yeniden baslatilmadi: calisan surumun modulleri silinmis
        return (if needed.iter().all(|m| loaded(m)) { State::Ok } else { State::Warn }, format!("Linux {release}, /lib/modules/{release} yok"));
    };
    let known = read(&format!("{dir}/modules.dep")) + &read(&format!("{dir}/modules.builtin"));
    let missing: Vec<_> = needed.iter().filter(|m| !loaded(m) && !known.contains(&format!("/{m}.ko"))).copied().collect();
    match missing[..] {
        [] => (State::Ok, format!("Linux {release}")),
        _ => (State::Missing, format!("Linux {release}: {}", missing.join(", "))),
    }
}

/// Yolun bulundugu dosya sistemi salt okunur mu
fn read_only(path: &str) -> bool {
    let mounts = read("/proc/mounts");
    let at = mounts.lines().filter_map(|l| {
        let mut w = l.split(' ').skip(1);
        let (dir, _, options) = (w.next()?, w.next()?, w.next()?);
        Path::new(path).starts_with(dir).then_some((dir.len(), options.split(',').any(|o| o == "ro")))
    });
    // Ayni yere sonradan baglanan oncekini orter
    at.max_by_key(|(len, _)| *len).is_some_and(|(_, ro)| ro)
}

/// Paketi kuran komut. Ad butun bu dagitimlarda ayni (Gentoo haric).
fn package(name: &str) -> Option<Vec<String>> {
    if Path::new("/run/ostree-booted").exists() {
        return None; // salt okunur sistem: paket yoneticisi burada ise yaramaz
    }
    let known: [(&str, &[&str]); 8] = [
        ("apt-get", &["install", "-y"]),
        ("dnf", &["install", "-y"]),
        ("zypper", &["--non-interactive", "install"]),
        ("pacman", &["-S", "--noconfirm"]),
        ("apk", &["--update-cache", "add"]),
        ("xbps-install", &["-y"]),
        ("emerge", &[]),
        ("opkg", &["install"]),
    ];
    let (exe, args) = known.iter().find_map(|(p, a)| Some((program(p)?, a)))?;
    let name = if exe.ends_with("emerge") { format!("net-firewall/{name}") } else { name.into() };
    Some([exe.display().to_string()].into_iter().chain(args.iter().map(|a| a.to_string())).chain([name]).collect())
}

fn service_file(init: Init) -> &'static str {
    match init {
        Init::Systemd if Path::new(PACKAGED_UNIT).exists() => PACKAGED_UNIT,
        Init::Systemd => "/etc/systemd/system/unhush.service",
        Init::OpenRc | Init::Sysv | Init::Procd => "/etc/init.d/unhush",
        Init::Runit => "/etc/sv/unhush",
        Init::S6 => "/etc/s6/sv/unhush",
        Init::Dinit => "/etc/dinit.d/unhush",
        Init::Entware => "/opt/etc/init.d/S95unhush",
        Init::Rc => "/usr/local/etc/rc.d/unhush",
    }
}

/// Kurulum neyi degistirecek
pub fn changes(l: Lang) -> Vec<String> {
    let file = init().map_or("?", service_file);
    let table = if cfg!(target_os = "freebsd") {
        "ipfw: set 27"
    } else if program("nft").is_some() {
        "nftables: inet unhush, inet unhush_dns"
    } else {
        "iptables: unhush_post, unhush_pre, unhush_dns"
    };
    vec![
        format!("{} {file}", l.t("Arka plan servisi eklenir ve açılışta başlar:", "Adds a background service that starts at boot:")),
        format!("{} {}", l.t("Servisin hatırladıkları burada durur:", "What the service remembers is kept in:"), state_dir().display()),
        format!("{} {table}", l.t("Yalnız açıkken kendi güvenlik duvarı kurallarını ekler:", "Adds its own firewall rules, only while turned on:")),
        l.t(
            "Senin kurallarına ve DNS ayarına dokunmaz. Kaldırınca hepsi silinir.",
            "Your own rules and DNS settings are left alone. Removing it deletes all of this.",
        )
        .into(),
    ]
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RootError {
    /// polkit yok ya da soracak pencere yok: kullanici komutu kendisi calistirir
    Manual(String),
    /// Kullanici vazgecti
    Cancelled,
    Failed(String),
}

/// Kullanicinin terminalde calistiracagi hali
pub fn manual(command: &[String]) -> String {
    if of_user(command) {
        return command.join(" ");
    }
    let with = ["sudo", "doas"].into_iter().find(|p| program(p).is_some());
    match with {
        Some(p) => format!("{p} {}", command.join(" ")),
        None => format!("su -c '{}'", command.join(" ")),
    }
}

/// Izni polkit sorar; parolayi biz gormeyiz. Kabuk kullanilmaz.
pub fn as_root(command: &[String]) -> Result<(), RootError> {
    let Some(pkexec) = program("pkexec") else { return Err(RootError::Manual(manual(command))) };
    let out = Command::new(pkexec).args(command).stdin(Stdio::null()).output().map_err(|e| RootError::Failed(e.to_string()))?;
    match out.status.code() {
        Some(0) => Ok(()),
        Some(126) => Err(RootError::Cancelled),
        Some(127) => Err(RootError::Manual(manual(command))),
        _ => Err(RootError::Failed(String::from_utf8_lossy(&out.stderr).trim().to_owned())),
    }
}

/// `systemctl --user`: kullanicinin kendi servisi, yetki gerekmez
fn of_user(command: &[String]) -> bool {
    command.iter().any(|a| a == "--user")
}

/// Cakisan programin servisini kapatir (`Finding::stop`).
pub fn stop_program(command: &[String]) -> Result<(), RootError> {
    if !of_user(command) {
        return as_root(command);
    }
    let Some((name, args)) = command.split_first() else { return Ok(()) };
    let out = Command::new(name).args(args).stdin(Stdio::null()).output().map_err(|e| RootError::Failed(e.to_string()))?;
    out.status.success().then_some(()).ok_or_else(|| RootError::Failed(String::from_utf8_lossy(&out.stderr).trim().to_owned()))
}

/// Kurulumu engelleyen ilk eksik (servis disinda)
pub fn missing() -> Option<Check> {
    if !SUPPORTED {
        return None;
    }
    checks(true).into_iter().find(|c| c.state == State::Missing)
}

/// "Android 17", "Windows 11 (26100)", "Arch Linux"
pub fn version() -> String {
    static VERSION: OnceLock<String> = OnceLock::new();
    VERSION.get_or_init(os_version).clone()
}

#[cfg(windows)]
fn os_version() -> String {
    #[repr(C)]
    struct Info {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        pack: [u16; 128],
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut Info) -> i32;
    }
    let mut i = Info { size: size_of::<Info>() as u32, major: 0, minor: 0, build: 0, platform: 0, pack: [0; 128] };
    unsafe { RtlGetVersion(&mut i) };
    // Windows 11 de kendini 10.0 diye tanitir
    let name = if i.build >= 22000 { 11 } else { i.major };
    format!("Windows {name} ({})", i.build)
}

#[cfg(not(windows))]
fn os_version() -> String {
    let ask = |program: &str, argument: &str| {
        let out = Command::new(program).arg(argument).output();
        out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned()).unwrap_or_default()
    };
    if cfg!(target_os = "android") {
        return format!("Android {}", ask("/system/bin/getprop", "ro.build.version.release"));
    }
    if cfg!(target_os = "macos") {
        return format!("macOS {}", ask("/usr/bin/sw_vers", "-productVersion"));
    }
    distro()
}

fn distro() -> String {
    let release = read("/etc/os-release");
    release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).unwrap_or("?").trim_matches('"').to_owned()
}

/// Sorun raporundaki sistem satiri
pub fn summary() -> String {
    let distro = distro();
    let bad: Vec<_> = checks(true).into_iter().filter(|c| c.state != State::Ok).map(|c| format!("{:?} ({})", c.item, c.detail)).collect();
    let firewall = [("nft", "nftables"), ("iptables", "iptables"), ("firewall-cmd", "firewalld"), ("ufw", "ufw")];
    let firewall: Vec<_> = firewall.into_iter().filter(|(p, _)| program(p).is_some()).map(|(_, n)| n).collect();
    let init = init().map_or_else(|p| p, |i| format!("{i:?}"));
    format!("{distro} | {} | {init} | {} | {}", read("/proc/sys/kernel/osrelease").trim(), firewall.join(", "), bad.join(", "))
}

impl Check {
    pub fn title(&self, l: Lang) -> &'static str {
        match self.item {
            Item::Service => l.t("Arka plan servisi", "Background service"),
            Item::Init => l.t("Açılış sistemi", "Init system"),
            Item::Firewall => l.t("Güvenlik duvarı aracı", "Firewall tool"),
            Item::Kernel => l.t("Çekirdek desteği", "Kernel support"),
            Item::Cpu => l.t("İşlemci", "Processor"),
            Item::Writable => l.t("Yazılabilir sistem", "Writable system"),
            Item::Security => l.t("Güvenlik denetimi", "Security policy"),
            Item::OtherZapret => l.t("Başka bir zapret", "Another zapret"),
            Item::Offload => l.t("Hızlandırma", "Flow offloading"),
        }
    }

    /// Neden gerektigi; sorun varsa ne yapilacagi
    pub fn text(&self, l: Lang) -> &'static str {
        match (self.item, self.state) {
            (Item::Service, State::Ok) => {
                l.t("Hazır bekliyor. Sen açmadan sitelere dokunmaz.", "Ready and waiting. It leaves sites alone until you turn it on.")
            }
            (Item::Service, _) => l.t(
                "Siteleri açan yetkili kısım. Bir kez izin verip kurman gerekiyor.",
                "The privileged part that opens sites. You need to allow and install it once.",
            ),
            (Item::Init, State::Ok) => l.t("Servisi açılışta başlatır.", "Starts the service at boot."),
            (Item::Init, _) => l.t("Tanınmadı, servis kendiliğinden başlatılamaz.", "Not recognised, so the service cannot be started automatically."),
            (Item::Firewall, State::Ok) => l.t("Bağlantıların başını motora yönlendirir.", "Sends the start of connections to the engine."),
            (Item::Firewall, _) => l.t("Bağlantıları motora yönlendirmek için nftables gerekli.", "nftables is needed to send connections to the engine."),
            (Item::Kernel, State::Ok) => l.t("Paketleri motora verebiliyor.", "It can hand packets to the engine."),
            (Item::Kernel, State::Warn) if entware() => l.t(
                "NFQUEUE bulunamadı. Keenetic'te \"Netfilter altsistemi çekirdek modülleri\" bileşenini kur.",
                "NFQUEUE was not found. On Keenetic, install the \"Kernel modules for Netfilter\" component.",
            ),
            (Item::Kernel, State::Missing) if openwrt() => {
                l.t("Paketleri motora vermek için bir çekirdek modülü eksik.", "A kernel module is missing for handing packets to the engine.")
            }
            (Item::Kernel, State::Warn) => {
                l.t("Çekirdek güncellenmiş olabilir. Bilgisayarı yeniden başlat.", "The kernel may have been updated. Restart the computer.")
            }
            (Item::Kernel, _) => l.t(
                "Bu çekirdekte NFQUEUE yok. Dağıtımının standart çekirdeğini kullan.",
                "This kernel has no NFQUEUE. Use your distribution's standard kernel.",
            ),
            (Item::Cpu, State::Ok) => l.t("Destekleniyor.", "Supported."),
            (Item::Cpu, _) => l.t("Yalnız 64 bit Intel/AMD ile ARM destekleniyor.", "Only 64-bit Intel/AMD and ARM are supported."),
            (Item::Writable, _) => l.t(
                "Bu sistemin ayarları salt okunur. Kurulum burada desteklenmiyor.",
                "This system's configuration is read-only. Installing is not supported here.",
            ),
            (Item::Security, _) => {
                l.t("Servis kurulu ama çalışmıyor; SELinux engelliyor olabilir.", "The service is installed but not running; SELinux may be blocking it.")
            }
            (Item::Offload, _) => l.t(
                "Açık. Evdeki cihazlarda siteler açılmazsa modemin güvenlik duvarı ayarından kapat.",
                "It is on. If sites do not open on your devices, turn it off in the router's firewall settings.",
            ),
            (Item::OtherZapret, _) => {
                l.t("Kurulu görünüyor. Dokunmayız, ama ikisini birlikte çalıştırma.", "It looks installed. We leave it alone, but do not run both together.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announced_service_file_is_a_registered_one() {
        for i in [Init::Systemd, Init::OpenRc, Init::Sysv, Init::Procd, Init::Runit, Init::S6, Init::Dinit, Init::Entware, Init::Rc] {
            let file = service_file(i);
            assert!(REGISTERED.contains(&file) || file == PACKAGED_UNIT, "{i:?}: {file}");
        }
    }

    #[test]
    fn checks_cover_the_basics() {
        let all = checks(true);
        for item in [Item::Service, Item::Init, Item::Firewall, Item::Kernel, Item::Cpu] {
            assert_eq!(all.iter().filter(|c| c.item == item).count(), 1, "{item:?}");
        }
        assert_eq!(all[0].state, State::Ok);
        assert!(read_only("/proc/yok") || !read_only("/tmp"));
    }

    #[test]
    fn reads_the_offloading_option() {
        assert!(offloading("config defaults\n\toption flow_offloading '1'\n") && offloading("option flow_offloading 1"));
        assert!(!offloading("\toption flow_offloading '0'\n#option flow_offloading '1'") && !offloading(""));
    }

    #[test]
    fn commands_are_shown_whole() {
        assert!(manual(&["/usr/lib/unhush/unhush-service".into(), "install".into()]).contains("/usr/lib/unhush/unhush-service install"));
    }
}
