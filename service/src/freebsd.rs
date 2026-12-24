//! FreeBSD: dvtws2. ipfw giden baglantilari `divert` ile motora verir; kurallar servis durunca silinir.
use crate::{engine::Log, guard, resolver};
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
};
use unhush_core::{
    config::{format_ports, parse_ports, EngineConfig},
    strategy::VOICE,
};

pub const ENGINE: &str = "dvtws2";
/// Sifreli DNS'in dinledigi kapi: adresler resolv.conf'a yazilir, orada port belirtilemez
pub const DNS_PORT: u16 = 53;
const PORT: u16 = 10989;
/// Kurallarimizin ipfw kumesi; hepsi tek seferde silinir, otekilere dokunulmaz
const SET: &str = "27";
const RULE: &str = "50";
const RESOLV: &str = "/etc/resolv.conf";

pub use crate::{engine::zapret_method as method, socket::run, users::*};
pub use unhush_core::system::{run_dir, state_dir};

fn run_quiet(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Servis oldurulmusse kurallar, motor ve DNS ayari kalmis olabilir.
pub fn recover() {
    detach();
    secure_dns(false);
    let _ = run_quiet("/bin/pkill", &["-9", "-f", &format!("/{ENGINE} --port={PORT} ")]);
}

/// Yontemler tek tek denenir
pub const LANES: u8 = 1;

pub fn arguments(c: &mut Command, lua: &dyn Fn(&str) -> String, config: &EngineConfig, _lane: u8) {
    c.arg(format!("--port={PORT}"));
    for file in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-gui.lua"] {
        c.arg(format!("--lua-init=@{}", lua(file)));
    }
    c.arg(format!("--filter-tcp={}", config.tcp_ports));
}

pub fn voice_arguments(c: &mut Command, config: &EngineConfig) {
    if config.voice {
        c.arg("--new").arg(format!("--filter-udp={}", config.udp_ports)).args(VOICE.split(' '));
    }
}

/// Yalniz Android'in VPN tuneli icin
pub fn active(_: bool) {}

/// `divert` soketi motordan once hazir olmali
pub fn before_spawn(_: &mut Command) {
    if let Err(e) = modules() {
        eprintln!("{e}");
    }
}

pub fn after_spawn(_: &Child) {}

pub fn ready(_: &Child, log: &Log, _lane: u8) -> bool {
    log.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|l| l.contains("initializing raw sockets"))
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

/// ipfw yuklu degilse yuklenir. Varsayilani her seyi engellemektir: once "izin ver"e cevrilir, yoksa internet kesilir.
fn modules() -> Result<(), String> {
    if run_quiet("/sbin/kldstat", &["-q", "-m", "ipfw"]).is_err() {
        run_quiet("/bin/kenv", &["net.inet.ip.fw.default_to_accept=1"])?;
        run_quiet("/sbin/kldload", &["ipfw"])?;
    }
    if run_quiet("/sbin/kldstat", &["-q", "-m", "ipdivert"]).is_err() {
        run_quiet("/sbin/kldload", &["ipdivert"])?;
    }
    Ok(())
}

/// zapret2 belgesindeki kurallar: giden paketler ile gelen SYN-ACK/FIN/RST. Indirilen veri motordan gecmez.
pub fn attach(config: &EngineConfig, _temporary: bool) -> Result<(), String> {
    guard::start();
    modules()?;
    detach();
    // Kurala metin degil, cozulmus sayilar girer
    let ports = |s: &str| format_ports(&parse_ports(s).unwrap_or_default(), ",");
    let (tcp, udp, port) = (ports(&config.tcp_ports), ports(&config.udp_ports), PORT.to_string());
    let add = |rule: &str| {
        let args: Vec<&str> = ["-q", "add", RULE, "set", SET, "divert", &port].into_iter().chain(rule.split(' ')).collect();
        run_quiet("/sbin/ipfw", &args).map(drop)
    };
    let rules = || -> Result<(), String> {
        add(&format!("tcp from any to any {tcp} out not diverted not via lo0"))?;
        for flags in ["syn,ack", "fin", "rst"] {
            add(&format!("tcp from any {tcp} to any tcpflags {flags} in not diverted not via lo0"))?;
        }
        if config.voice {
            add(&format!("udp from any to any {udp} out not diverted not via lo0"))?;
        }
        Ok(())
    };
    rules().inspect_err(|_| detach())
}

/// Kurallarimiz ve DNS ayarimiz hala yerinde mi; yeni bir aga baglaninca sistem resolv.conf'u yeniden yazar
pub fn attached() -> bool {
    let dns = !saved_resolv().exists() || fs::read_to_string(RESOLV).is_ok_and(|t| t == OURS);
    dns && run_quiet("/sbin/ipfw", &["list", RULE]).is_ok()
}

pub fn detach() {
    if run_quiet("/sbin/kldstat", &["-q", "-m", "ipfw"]).is_ok() {
        let _ = run_quiet("/sbin/ipfw", &["-q", "delete", "set", SET]);
    }
}

fn saved_resolv() -> PathBuf {
    state_dir().join("resolv.conf")
}

/// Sistem DNS'i 127.0.0.1'deki kendi kapimiza sorar; kapaninca eski dosya geri gelir.
/// Sirketlerin kullandigi bir DNS sunucusu 53'u tutuyorsa yalniz bu ozellik calismaz.
pub fn secure_dns(on: bool) {
    let done = if on { point_to_us() } else { restore() };
    if let Err(e) = done {
        eprintln!("sifreli DNS: {e}");
    }
}

const OURS: &str = "# Unhush\nnameserver 127.0.0.1\n";

fn point_to_us() -> io::Result<()> {
    resolver::port()?;
    let now = fs::read_to_string(RESOLV).unwrap_or_default();
    if now != OURS {
        fs::create_dir_all(state_dir())?;
        fs::write(saved_resolv(), now)?;
        fs::write(RESOLV, OURS)?;
    }
    Ok(())
}

fn restore() -> io::Result<()> {
    let saved = saved_resolv();
    if !Path::new(&saved).exists() {
        return Ok(());
    }
    // Arada baskasi yazdiysa (yeni ag) onunki dogrudur
    if fs::read_to_string(RESOLV).is_ok_and(|t| t == OURS) {
        fs::copy(&saved, RESOLV)?;
    }
    fs::remove_file(saved)
}

/// Agin kendi DNS sunuculari icin bakilacak dosyalar
pub fn resolv_files() -> Vec<PathBuf> {
    vec![saved_resolv(), RESOLV.into()]
}

/// `LANES` 1 iken cagrilmaz
pub fn attach_lanes(_: &EngineConfig, _: u8) -> Result<(), String> {
    Err("tek tek".into())
}
