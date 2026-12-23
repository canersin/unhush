//! Linux ve root'lu Android: nfqws2. Paketler NFQUEUE ile motora gider; kurallar servis durunca silinir.
//! Kurallar nftables ile, o yoksa ya da cekirdek desteklemiyorsa `iptables` ile kurulur.
use crate::{engine::Log, guard, iptables, resolver};
use std::{
    fs, io,
    io::Write,
    os::unix::{fs::PermissionsExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use unhush_core::{
    config::{format_ports, parse_ports, EngineConfig},
    strategy::VOICE,
};

/// Android yalniz "lib*.so" adli dosyalari calistirilabilir olarak kurar.
pub const ENGINE: &str = if cfg!(target_os = "android") { "libnfqws2.so" } else { "nfqws2" };
pub const SOCKET_MODE: u32 = 0o666; // kimin komut verebilecegini peer_uid denetler
pub const QUEUE: u16 = 210;
const TABLE: &str = "unhush";
/// nfqws2 kendi paketlerini bu bitle isaretler (varsayilani)
pub const MARK: u32 = 0x4000_0000;
const DNS_TABLE: &str = "unhush_dns";

pub use crate::socket::run;

pub fn run_dir() -> PathBuf {
    // Android'de /run yok; motor yetkisini biraktigi icin herkesin okuyabildigi bir yer gerekir
    if cfg!(target_os = "android") {
        "/dev/unhush".into()
    } else {
        unhush_core::system::run_dir()
    }
}

pub fn state_dir() -> PathBuf {
    if cfg!(target_os = "android") {
        "/data/adb/unhush".into()
    } else {
        unhush_core::system::state_dir()
    }
}

/// Root disinda komut verebilecek kullanicilar
pub fn allowed_users() -> Vec<u32> {
    fs::read(state_dir().join("users.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg_attr(target_os = "android", allow(dead_code))]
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

/// Servis oldurulmusse kurallar ve motor kalmis olabilir.
pub fn recover() {
    detach();
    secure_dns(false);
    kill_leftover();
}

/// Bizim kuyruga bagli kalan motor yenisinin acilmasini engeller. (Motor yetki birakinca cekirdek
/// `before_spawn`daki "servisle birlikte ol" istegini siler; systemd disinda kimse onu kapatmaz.)
fn kill_leftover() {
    let ours = || {
        fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|d| {
            let pid: i32 = d.file_name().to_str()?.parse().ok()?;
            let line = fs::read(d.path().join("cmdline")).ok()?;
            let mut args = line.split(|b| *b == 0);
            let engine = args.next()?.ends_with(format!("/{ENGINE}").as_bytes());
            (engine && args.next()? == format!("--qnum={QUEUE}").as_bytes()).then_some(pid)
        })
    };
    for _ in 0..40 {
        let mut any = false;
        ours().for_each(|pid| {
            any = true;
            unsafe { libc::kill(pid, libc::SIGKILL) };
        });
        if !any {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

pub fn arguments(c: &mut Command, lua: &dyn Fn(&str) -> String, config: &EngineConfig) {
    c.arg(format!("--qnum={QUEUE}"));
    if cfg!(target_os = "android") {
        // Motor yetkisini "nobody"ye birakir. Kendi sectigi 2147483647 uygulama numarasi sayilir: bazi ozel ROM'larin libc'si
        // uygulamalarda her dosya acista process_vm_readv cagirir, motorun seccomp suzgeci de bunun icin sureci oldurur.
        c.arg("--uid=9999:9999");
    }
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
    // Servis motor daha acilirken olurse motor da olsun; sonrasi `kill_leftover`in isi. Bu cagri servisin ana is parcaciginda yapilir, o da surekli yasar.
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
    match apply(&ruleset(config)) {
        Err(_) if iptables::available() => iptables::attach(config),
        r => r,
    }
}

/// Kurallarimiz hala yerinde mi
pub fn attached() -> bool {
    match nft() {
        Ok(nft) if !iptables::used() => {
            Command::new(nft).args(["list", "table", "inet", TABLE]).stdout(Stdio::null()).stderr(Stdio::null()).status().map_or(true, |s| s.success())
        }
        _ => iptables::attached(),
    }
}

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

/// Giden DNS sorularini sifreli DNS'e soran kendi kapimiza yonlendirir; sistemin DNS ayarina dokunmaz.
/// Eski cekirdekte kural eklenemezse yalniz bu ozellik calismaz.
pub fn secure_dns(on: bool) {
    let Some(port) = Some(on).filter(|on| *on).and_then(|_| resolver::port().ok()) else {
        delete(DNS_TABLE);
        return iptables::secure_dns(None);
    };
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
    match apply(&rules) {
        Err(_) if iptables::available() => iptables::secure_dns(Some(port)),
        Err(e) => eprintln!("sifreli DNS acilamadi: {e}"),
        Ok(()) => {}
    }
    if cfg!(target_os = "android") {
        forget_names();
    }
}

/// Android'in DNS onbellegini bosaltir: saglayicinin daha once verdigi yanlis adresler suresi dolana kadar kullanilmasin.
fn forget_names() {
    const FLUSH_NETWORK_CACHE: &str = "11"; // IDnsResolver.aidl, sirasi degismez (kararli arayuz)
    let Ok(out) = Command::new("/system/bin/dumpsys").arg("connectivity").output() else { return };
    for id in network_ids(&String::from_utf8_lossy(&out.stdout)) {
        let _ = Command::new("/system/bin/service").args(["call", "dnsresolver", FLUSH_NETWORK_CACHE, "i32", &id.to_string()]).stdout(Stdio::null()).status();
    }
}

/// "NetworkAgentInfo{network{108} ..." satirlarindaki numaralar
fn network_ids(dump: &str) -> std::collections::BTreeSet<u32> {
    dump.split("NetworkAgentInfo{network{").skip(1).filter_map(|t| t.split('}').next()?.parse().ok()).collect()
}

pub fn detach() {
    delete(TABLE);
    iptables::detach();
}

fn delete(table: &str) {
    if let Ok(nft) = nft() {
        let _ = Command::new(nft).args(["delete", "table", "inet", table]).stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

fn nft() -> Result<&'static str, String> {
    ["/usr/sbin/nft", "/sbin/nft", "/usr/bin/nft", "/opt/sbin/nft", "/run/current-system/sw/bin/nft"]
        .into_iter()
        .find(|p| Path::new(p).exists())
        .ok_or_else(|| "nftables (nft) yok".to_owned())
}

/// zapret2 belgesindeki kurallar: giden baglantilarin ilk paketleri ve gelen SYN-ACK/FIN/RST motora gider.
/// `bypass`: motor calismiyorsa paketler normal gecer, internet kesilmez.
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

#[cfg(test)]
mod tests {
    #[test]
    fn network_ids_are_read_from_the_dump() {
        let dump = "x\n  NetworkAgentInfo{network{108}  handle{1} ni{MOBILE}}\n  NetworkAgentInfo{network{109}  handle{2}}\nNetworkAgentInfo{network{108}";
        assert_eq!(super::network_ids(dump).into_iter().collect::<Vec<_>>(), [108, 109]);
    }
}
