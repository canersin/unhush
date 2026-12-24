//! macOS: tpws yerel SOCKS kapisi olarak, kullanicinin kendi oturumunda. Sistem proxy'si buraya yonlendirilir,
//! durunca eski haline doner. Root gerekmez; ag ayari yonetici izni isterse macOS kendi penceresiyle sorar.
use crate::{engine::Log, guard, relay};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    net::TcpStream,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command},
};
use unhush_core::{config::EngineConfig, proto::GATE};

pub const ENGINE: &str = "tpws";
pub const SOCKET_MODE: u32 = 0o600;
const PORT: u16 = GATE;
/// Motorun kendi kapisi; programlar oraya `relay` uzerinden ulasir
const ENGINE_PORT: u16 = PORT + 1;

pub use crate::socket::run;

pub fn state_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/unhush")
}

pub fn run_dir() -> PathBuf {
    state_dir()
}

pub fn create_run_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700))
}

/// Servis zaten kullanicinin kendi oturumunda
pub fn allowed_users() -> Vec<u32> {
    vec![]
}

fn pid_file() -> PathBuf {
    state_dir().join("engine.pid")
}

/// Servis oldurulmusse tpws calisir, sistem proxy'si acik kalmis olabilir.
pub fn recover() {
    if let Some(pid) = fs::read_to_string(pid_file()).ok().and_then(|p| p.trim().parse::<i32>().ok()) {
        // Numara baska bir programa gecmis olabilir: gercekten tpws mi
        let name = Command::new("/bin/ps").args(["-o", "comm=", "-p", &pid.to_string()]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned());
        if name.is_ok_and(|n| n.ends_with("/tpws")) {
            unsafe { libc::kill(pid, libc::SIGTERM) };
        }
    }
    detach();
}

/// Yontemler tek tek denenir
pub const LANES: u8 = 1;

pub fn arguments(c: &mut Command, _lua: &dyn Fn(&str) -> String, _: &EngineConfig, _lane: u8) {
    c.args(["--socks", "--bind-addr=127.0.0.1"]).arg(format!("--port={ENGINE_PORT}"));
}

pub use crate::engine::zapret_method as method;

/// Yalniz Android'in VPN tuneli icin
pub fn active(_: bool) {}

/// tpws yalniz TCP tasir.
pub fn voice_arguments(_: &mut Command, _: &EngineConfig) {}

pub fn before_spawn(_: &mut Command) {}

pub fn after_spawn(child: &Child) {
    let _ = fs::write(pid_file(), child.id().to_string());
}

pub fn ready(_: &Child, _: &Log, _lane: u8) -> bool {
    TcpStream::connect(("127.0.0.1", ENGINE_PORT)).is_ok()
}

pub fn terminate(child: &mut Child) {
    let _ = child.kill();
    let _ = fs::remove_file(pid_file());
}

#[derive(Serialize, Deserialize)]
struct Proxy {
    service: String,
    on: bool,
    server: String,
    port: String,
}

fn backup_file() -> PathBuf {
    state_dir().join("proxy-backup.json")
}

fn networksetup(args: &[&str]) -> String {
    let out = Command::new("/usr/sbin/networksetup").args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr)).unwrap_or_else(|e| format!("Error: {e}"))
}

/// Kurallari baskasi silebilir mi: yalniz Linux'ta
pub fn attached() -> bool {
    true
}

pub fn attach(_: &EngineConfig, temporary: bool) -> Result<(), String> {
    relay::start(PORT, ENGINE_PORT).map_err(|e| format!("127.0.0.1:{PORT}: {e}"))?;
    if temporary {
        return Ok(());
    }
    guard::start();
    let port = PORT.to_string();
    let listing = networksetup(&["-listallnetworkservices"]);
    // Ilk satir aciklama; '*' ile baslayanlar kapali servisler
    let services: Vec<&str> = listing.lines().skip(1).filter(|l| !l.is_empty() && !l.starts_with('*')).collect();
    if services.is_empty() {
        return Err("etkin ag servisi yok".into());
    }
    let old: Vec<Proxy> = services
        .iter()
        .map(|s| {
            let text = networksetup(&["-getsocksfirewallproxy", s]);
            let get = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(": ")).unwrap_or_default().to_owned();
            let (server, p) = (get("Server"), get("Port"));
            let ours = server == "127.0.0.1" && p == port;
            Proxy { service: s.to_string(), on: get("Enabled") == "Yes" && !ours, server, port: p }
        })
        .collect();
    fs::write(backup_file(), serde_json::to_vec(&old).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut commands = vec![];
    for s in services {
        commands.push(vec!["-setsocksfirewallproxy", s, "127.0.0.1", &port]);
        commands.push(vec!["-setsocksfirewallproxystate", s, "on"]);
    }
    apply(&commands)
}

pub fn secure_dns(on: bool) {
    relay::SECURE_DNS.store(on, std::sync::atomic::Ordering::SeqCst);
}

pub fn detach() {
    let Some(old) = fs::read(backup_file()).ok().and_then(|b| serde_json::from_slice::<Vec<Proxy>>(&b).ok()) else { return };
    let mut commands = vec![];
    for p in &old {
        if p.on && !p.server.is_empty() {
            commands.push(vec!["-setsocksfirewallproxy", &p.service, &p.server, &p.port]);
            commands.push(vec!["-setsocksfirewallproxystate", &p.service, "on"]);
        } else {
            commands.push(vec!["-setsocksfirewallproxystate", &p.service, "off"]);
        }
    }
    if apply(&commands).is_ok() {
        let _ = fs::remove_file(backup_file());
    }
}

/// networksetup hata olunca da 0 donebilir: ciktisina bakilir. Bir ag servisi baska bir nedenle reddederse
/// otekiler yine uygulanir; hicbiri olmazsa hata verilir.
fn apply(commands: &[Vec<&str>]) -> Result<(), String> {
    let (mut done, mut errors) = (0, vec![]);
    for (i, c) in commands.iter().enumerate() {
        let out = networksetup(c);
        let low = out.to_lowercase();
        if !low.contains("error") && !low.contains("admin") {
            done += 1;
        } else if ["admin", "privilege", "authoriz", "permission"].iter().any(|w| low.contains(w)) {
            return as_admin(&commands[i..]);
        } else {
            errors.push(out.trim().to_owned());
        }
    }
    if done > 0 || errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join(" | "))
    }
}

/// Kalan komutlari macOS'un parola penceresiyle tek seferde calistirir. Tirnaklamayi AppleScript yapar.
fn as_admin(commands: &[Vec<&str>]) -> Result<(), String> {
    let script = "on run argv
set s to \"\"
repeat with a in argv
if a as text is \";\" then
set s to s & \";\"
else
set s to s & \" \" & quoted form of (a as text)
end if
end repeat
do shell script s with administrator privileges
end run";
    let mut c = Command::new("/usr/bin/osascript");
    c.args(["-e", script]);
    for (i, args) in commands.iter().enumerate() {
        if i > 0 {
            c.arg(";");
        }
        c.arg("/usr/sbin/networksetup").args(args);
    }
    let out = c.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// `LANES` 1 iken cagrilmaz
pub fn attach_lanes(_: &EngineConfig, _: u8) -> Result<(), String> {
    Err("tek tek".into())
}
