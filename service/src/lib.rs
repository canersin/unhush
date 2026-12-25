//! Yetkili arka plan servisi. Yalniz `proto::Request` komutlarini anlar; disaridan gelen hicbir metni
//! kabukta calistirmaz. Motorun parametreleri `core::strategy` tablosundan ve dogrulanmis listelerden kurulur.
mod adapt;
#[cfg(not(feature = "vpn"))]
mod console;
mod engine;
#[cfg(all(unix, not(feature = "vpn")))]
mod guard;
#[cfg(not(any(target_os = "android", feature = "vpn")))]
mod install;
#[cfg(all(any(target_os = "linux", target_os = "android"), not(feature = "vpn")))]
mod iptables;
#[cfg(any(target_os = "macos", feature = "vpn"))]
pub mod relay;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd"), not(feature = "vpn")))]
mod resolver;
#[cfg(all(unix, not(feature = "vpn")))]
mod socket;
#[cfg(all(any(target_os = "linux", target_os = "android", target_os = "freebsd"), not(feature = "vpn")))]
mod users;

#[cfg(all(target_os = "linux", not(feature = "vpn")))]
mod linux_apps;
// `vpn`: servis ayri bir program degil, Android uygulamasinin icinde calisir
#[cfg(all(any(target_os = "linux", target_os = "android"), not(feature = "vpn")))]
mod linux;
#[cfg(feature = "vpn")]
#[path = "byedpi.rs"]
pub mod platform;
#[cfg(all(any(target_os = "linux", target_os = "android"), not(feature = "vpn")))]
use linux as platform;
#[cfg(all(target_os = "macos", not(feature = "vpn")))]
#[path = "macos.rs"]
mod platform;
#[cfg(target_os = "freebsd")]
#[path = "freebsd.rs"]
mod platform;
#[cfg(windows)]
#[path = "windows.rs"]
mod platform;

use std::path::PathBuf;

pub struct Options {
    /// Motorun (nfqws2 / winws2 / tpws) ve `lua` klasorunun yeri
    pub engine: PathBuf,
    /// Root disinda komut verebilecek kullanicilar; yalniz Linux'ta ise yarar
    pub allow: Vec<u32>,
}

/// Uygulamanin icinde calisan servis
#[cfg(feature = "vpn")]
pub struct Embedded(std::sync::mpsc::Sender<engine::Msg>);

#[cfg(feature = "vpn")]
impl Embedded {
    pub fn start(host: platform::Host, engine: PathBuf) -> Self {
        let _ = platform::HOST.set(host);
        let (tx, inbox) = std::sync::mpsc::channel();
        let own = tx.clone();
        std::thread::spawn(move || engine::serve(&Options { engine, allow: vec![] }, own, inbox));
        Self(tx)
    }

    pub fn call(&self, request: &unhush_core::proto::Request) -> std::io::Result<unhush_core::proto::Response> {
        engine::ask(&self.0, request.clone(), None)
    }
}

#[cfg(not(feature = "vpn"))]
const USAGE: &str = "unhush-service run [--engine KLASOR] [--allow-uid UID]...   servisi on planda calistirir\nunhush-service check [--engine KLASOR]                       butun stratejileri motora dogrulatir\nunhush-service install [--allow-uid UID]...                 acilista baslayacak bicimde kaydeder\nunhush-service refresh                                      (Linux) paket guncellenince: kayitliysa yeni surumu baslatir\nunhush-service uninstall                                    kaydi siler, ag ayarlarini geri alir";

#[cfg(not(feature = "vpn"))]
pub fn main() {
    let mut args = std::env::args().skip(1);
    let command = args.next().unwrap_or_default();
    let exe = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("engine")));
    let mut options = Options { engine: exe.unwrap_or_default(), allow: vec![] };
    while let Some(a) = args.next() {
        match (a.as_str(), args.next()) {
            ("--engine", Some(v)) => options.engine = v.into(),
            ("--allow-uid", Some(v)) if v.parse::<u32>().is_ok() => options.allow.extend(v.parse::<u32>()),
            _ => return fail(USAGE),
        }
    }
    let result = match command.as_str() {
        "run" => platform::run(options),
        "check" => engine::check(options),
        // Android'de uygulama `su` ile baslatir ve boruyla konusur; boru kapaninca kapanir
        #[cfg(target_os = "android")]
        "stdio" => socket::run_on_stdio(options),
        #[cfg(not(target_os = "android"))]
        "install" => install::install(&options.allow).map_err(std::io::Error::other),
        #[cfg(not(target_os = "android"))]
        "uninstall" => install::uninstall().map_err(std::io::Error::other),
        #[cfg(target_os = "linux")]
        "refresh" => install::refresh().map_err(std::io::Error::other),
        #[cfg(unix)]
        "guard" => {
            guard::run();
            Ok(())
        }
        #[cfg(windows)]
        "service" => platform::run_as_service(),
        _ => return fail(USAGE),
    };
    if let Err(e) = result {
        fail(&e.to_string());
    }
}

#[cfg(not(feature = "vpn"))]
fn fail(message: &str) {
    eprintln!("{message}");
    std::process::exit(1);
}
