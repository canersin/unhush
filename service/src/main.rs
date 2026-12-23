//! Yetkili arka plan servisi. Yalniz `proto::Request` komutlarini anlar; disaridan gelen hicbir metni
//! kabukta calistirmaz. Motorun parametreleri `core::strategy` tablosundan ve dogrulanmis listelerden kurulur.
mod adapt;
mod engine;
#[cfg(unix)]
mod guard;
mod install;
#[cfg(target_os = "macos")]
mod relay;
#[cfg(target_os = "linux")]
mod resolver;
#[cfg(unix)]
mod socket;

#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod platform;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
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

const USAGE: &str = "unhush-service run [--engine KLASOR] [--allow-uid UID]...   servisi on planda calistirir\nunhush-service check [--engine KLASOR]                       butun stratejileri motora dogrulatir\nunhush-service install [--allow-uid UID]...                 acilista baslayacak bicimde kaydeder\nunhush-service uninstall                                    kaydi siler, ag ayarlarini geri alir";

fn main() {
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
        "install" => install::install(&options.allow).map_err(std::io::Error::other),
        "uninstall" => install::uninstall().map_err(std::io::Error::other),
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

fn fail(message: &str) {
    eprintln!("{message}");
    std::process::exit(1);
}
