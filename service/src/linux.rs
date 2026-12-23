//! Linux: nfqws2 + nftables. Paketler NFQUEUE ile motora gider; kurallar servis durunca silinir.
use crate::{engine::Log, guard, resolver};
use std::{
    fs, io,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command},
};
use unhush_core::{config::EngineConfig, strategy::VOICE};

pub const ENGINE: &str = "nfqws2";
pub const SOCKET_MODE: u32 = 0o666; // kimin komut verebilecegini peer_uid denetler
pub const QUEUE: u16 = 210;
#[cfg(not(target_os = "android"))]
const TABLE: &str = "unhush";
/// nfqws2 kendi paketlerini bu bitle isaretler (varsayilani)
pub const MARK: u32 = 0x4000_0000;
#[cfg(not(target_os = "android"))]
const DNS_TABLE: &str = "unhush_dns";

pub use crate::socket::run;

pub fn run_dir() -> PathBuf {
    // Android'de /run yok; motor yetkisini biraktigi icin herkesin okuyabildigi bir yer gerekir
    if cfg!(target_os = "android") { "/dev/unhush" } else { "/run/unhush" }.into()
}

pub fn state_dir() -> PathBuf {
    if cfg!(target_os = "android") { "/data/adb/unhush" } else { "/var/lib/unhush" }.into()
}

/// Root disinda komut verebilecek kullanicilar
pub fn allowed_users() -> Vec<u32> {
    fs::read(state_dir().join("users.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg(not(target_os = "android"))]
pub fn allow_users(new: &[u32]) -> io::Result<()> {
    let mut all = allowed_users();
    all.extend(new);
    all.sort();
    all.dedup();
    fs::create_dir_all(state_dir())?;
    fs::write(state_dir().join("users.json"), serde_json::to_vec(&all)?)
}

/// Herkes okuyabilir: nfqws2 yetkisini biraktiktan sonra listeleri okur.
pub fn create_run_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))
}

/// Servis oldurulmusse kurallar kalmis olabilir.
pub fn recover() {
    detach();
    secure_dns(false);
}

pub fn arguments(c: &mut Command, lua: &dyn Fn(&str) -> String, config: &EngineConfig) {
    c.arg(format!("--qnum={QUEUE}"));
    for file in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-gui.lua"] {
        c.arg(format!("--lua-init=@{}", lua(file)));
    }
    c.arg(format!("--filter-tcp={}", config.tcp_ports));
}

pub use crate::engine::zapret_method as method;

/// Yalniz Android'in VPN tuneli icin
pub fn active(_: bool) {}

pub fn voice_arguments(c: &mut Command, config: &EngineConfig) {
    if config.voice {
        c.arg("--new").arg(format!("--filter-udp={}", config.udp_ports)).args(VOICE.split(' '));
    }
}

pub fn before_spawn(c: &mut Command) {
    // Servis olurse motor da olsun. Bu cagri servisin ana is parcaciginda yapilir, o da surekli yasar.
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
}

pub fn after_spawn(_: &Child) {}

/// Motor kuyruga baglandi mi. Kapsayicilarda cekirdegin listesi okunamayabilir: o zaman motorun son hazirlik satirina bakilir.
pub fn ready(_: &Child, log: &Log) -> bool {
    match fs::read_to_string("/proc/net/netfilter/nfnetlink_queue") {
        Ok(queues) => queues.lines().any(|l| l.split_whitespace().next() == Some(&QUEUE.to_string())),
        Err(_) => log.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|l| l.contains("setting copy_packet mode")),
    }
}

pub fn terminate(child: &mut Child) {
    unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
    for _ in 0..40 {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let _ = child.kill();
}

pub fn attach(config: &EngineConfig, _temporary: bool) -> Result<(), String> {
    guard::start();
    #[cfg(target_os = "android")]
    return crate::iptables::attach(config);
    #[cfg(not(target_os = "android"))]
    apply(&ruleset(config))
}

#[cfg(not(target_os = "android"))]
use std::{io::Write, process::Stdio};
#[cfg(not(target_os = "android"))]
use unhush_core::config::{format_ports, parse_ports};

#[cfg(not(target_os = "android"))]
fn apply(rules: &str) -> Result<(), String> {
    let mut nft =
        Command::new(nft()?).args(["-f", "-"]).stdin(Stdio::piped()).stderr(Stdio::piped()).stdout(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let mut input = nft.stdin.take().ok_or("nft")?;
    input.write_all(rules.as_bytes()).map_err(|e| e.to_string())?;
    drop(input);
    let out = nft.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

#[cfg(target_os = "android")]
pub fn secure_dns(on: bool) {
    crate::iptables::secure_dns(Some(on).filter(|on| *on).and_then(|_| resolver::port().ok()));
}

/// Giden DNS sorularini sifreli DNS'e soran kendi kapimiza yonlendirir; sistemin DNS ayarina dokunmaz.
/// Eski cekirdekte kural eklenemezse yalniz bu ozellik calismaz.
#[cfg(not(target_os = "android"))]
pub fn secure_dns(on: bool) {
    let Some(port) = Some(on).filter(|on| *on).and_then(|_| resolver::port().ok()) else { return delete(DNS_TABLE) };
    let out = format!("oifname != \"lo\" meta mark & {MARK:#x} == 0");
    let rules = format!(
        "add table inet {DNS_TABLE}
delete table inet {DNS_TABLE}
table inet {DNS_TABLE} {{
  chain out {{
    type nat hook output priority -100; policy accept;
    {out} udp dport 53 redirect to :{port}
    {out} tcp dport 53 redirect to :{port}
  }}
}}
"
    );
    if let Err(e) = apply(&rules) {
        eprintln!("sifreli DNS acilamadi: {e}");
    }
}

pub fn detach() {
    #[cfg(target_os = "android")]
    crate::iptables::detach();
    #[cfg(not(target_os = "android"))]
    delete(TABLE);
}

#[cfg(not(target_os = "android"))]
fn delete(table: &str) {
    if let Ok(nft) = nft() {
        let _ = Command::new(nft).args(["delete", "table", "inet", table]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

#[cfg(not(target_os = "android"))]
fn nft() -> Result<&'static str, String> {
    ["/usr/sbin/nft", "/sbin/nft", "/usr/bin/nft"].into_iter().find(|p| Path::new(p).exists()).ok_or_else(|| "nftables (nft) yok".to_owned())
}

/// zapret2 belgesindeki kurallar: giden baglantilarin ilk paketleri ve gelen SYN-ACK/FIN/RST motora gider.
/// `bypass`: motor calismiyorsa paketler normal gecer, internet kesilmez.
#[cfg(not(target_os = "android"))]
fn ruleset(config: &EngineConfig) -> String {
    // Kurala metin degil, cozulmus sayilar girer
    let ports = |s: &str| format!("{{ {} }}", format_ports(&parse_ports(s).unwrap_or_default(), ", "));
    let (tcp, udp) = (ports(&config.tcp_ports), ports(&config.udp_ports));
    let q = format!("queue num {QUEUE} bypass");
    let out = format!("oifname != \"lo\" meta mark & {MARK:#x} == 0");
    let voice = if config.voice { format!("    {out} udp dport {udp} ct original packets 1-9 {q}\n") } else { String::new() };
    format!(
        "add table inet {TABLE}
delete table inet {TABLE}
table inet {TABLE} {{
  chain post {{
    type filter hook postrouting priority srcnat + 1; policy accept;
    {out} tcp dport {tcp} ct original packets 1-9 {q}
    {out} tcp dport {tcp} tcp flags & (fin | rst) != 0 {q}
{voice}  }}
  chain pre {{
    type filter hook prerouting priority filter; policy accept;
    iifname != \"lo\" tcp sport {tcp} ct reply packets 1-3 {q}
    iifname != \"lo\" tcp sport {tcp} tcp flags & (syn | ack) == (syn | ack) {q}
    iifname != \"lo\" tcp sport {tcp} tcp flags & (fin | rst) != 0 {q}
  }}
  chain predefrag {{
    type filter hook output priority -401; policy accept;
    meta mark & {MARK:#x} != 0 notrack
  }}
}}
"
    )
}
