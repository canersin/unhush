//! Root'suz Android: ByeDPI yerel bir SOCKS kapisi olarak calisir. Telefonun trafigini VpnService (Kotlin) toplar,
//! `relay` uzerinden buraya verir. Uygulamanin kendi soketleri VPN'in disindadir; trafik dogrudan cikar.
use crate::{
    engine::{Filter, Log},
    relay,
};
use std::{
    fs, io,
    net::TcpStream,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{atomic::Ordering::SeqCst, OnceLock},
};
use unhush_core::{
    config::EngineConfig,
    net,
    proto::{engine_port, GATE},
    strategy::Strategy,
};

/// Android yalniz "lib*.so" adli dosyalari calistirilabilir olarak kurar.
pub const ENGINE: &str = if cfg!(target_os = "android") { "libciadpi.so" } else { "ciadpi" };

/// Uygulamanin verdigi yer ve haber kanali
pub struct Host {
    pub dir: PathBuf,
    /// Motor kalici olarak acildi ya da kapandi: VPN tuneli buna gore kurulur
    pub active: Box<dyn Fn(bool) + Send + Sync>,
}

pub static HOST: OnceLock<Host> = OnceLock::new();

pub fn state_dir() -> PathBuf {
    HOST.get().map(|h| h.dir.clone()).unwrap_or_default()
}

pub fn run_dir() -> PathBuf {
    state_dir()
}

pub fn create_run_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

/// Motor ve tunel uygulama surecine baglidir: geride bir sey kalmaz.
pub fn recover() {}

pub const LANES: u8 = net::LANES;

pub fn arguments(c: &mut Command, _lua: &dyn Fn(&str) -> String, _: &EngineConfig, lane: u8) {
    // Adlari ve UDP'yi `relay` halleder
    c.args(["-i", "127.0.0.1", "-p", &engine_port(lane).to_string(), "-N", "-U", "-c", "2000"]);
}

/// Kosullar kendi gruplarindadir; hicbirine uymayan baglantiya ByeDPI dokunmaz.
pub fn method(c: &mut Command, strategy: &Strategy, filter: Filter) {
    match filter {
        Filter::Only(file) => c.args(["-K", "t", "-H", &file]),
        Filter::Except(file) => c.args(["-K", "t", "-H", &file, "-A", "n", "-K", "t"]),
        Filter::Ips(file) => c.args(["-K", "t", "-j", &file]),
        Filter::Everything => c.args(["-K", "t"]),
    };
    c.args(strategy.params.split(' '));
}

pub fn voice_arguments(_: &mut Command, _: &EngineConfig) {}

pub fn before_spawn(c: &mut Command) {
    // Uygulama olurse motor da olsun
    unsafe {
        c.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
}

pub fn after_spawn(_: &Child) {}

pub fn ready(_: &Child, _: &Log, lane: u8) -> bool {
    TcpStream::connect(("127.0.0.1", engine_port(lane))).is_ok()
}

pub fn terminate(child: &mut Child) {
    let _ = child.kill();
}

/// Kurallari baskasi silebilir mi: yalniz Linux'ta
pub fn attached() -> bool {
    true
}

pub fn attach(config: &EngineConfig, _temporary: bool) -> Result<(), String> {
    relay::set_voice(config);
    relay::start(GATE, engine_port(0)).map_err(|e| format!("127.0.0.1:{GATE}: {e}"))
}

pub fn detach() {}

pub fn secure_dns(on: bool) {
    relay::SECURE_DNS.store(on, SeqCst);
}

pub fn active(on: bool) {
    if let Some(h) = HOST.get() {
        (h.active)(on);
    }
}

/// Denemeler motorlarin kapilarina dogrudan baglanir
pub fn attach_lanes(_: &EngineConfig, _: u8) -> Result<(), String> {
    Ok(())
}
