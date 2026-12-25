//! Arayuz, komut satiri, servis ve ileride Android'in ortak kismi.
pub mod apps;
pub mod backend;
pub mod client;
pub mod community;
pub mod config;
pub mod console;
pub mod diagnose;
pub mod dns;
pub mod i18n;
pub mod isp;
pub mod model;
pub mod names;
pub mod net;
pub mod presets;
pub mod proto;
pub mod settings;
pub mod share;
pub mod strategy;
pub mod system;
pub mod transfer;
pub mod update;
pub mod why;

/// Uygulamanin gorunen adi. Dosya, servis ve klasor adlarinda kucuk harfli hali kullanilir.
pub const NAME: &str = "Unhush";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Surumlerin yayimlandigi GitHub deposu ("kullanici/depo"). Bossa yeni surum bakilmaz.
pub const REPOSITORY: &str = "canersin/unhush";

pub fn engine_version() -> &'static str {
    match strategy::engine() {
        strategy::Engine::Zapret2 => "zapret2 v1.0.9",
        strategy::Engine::Tpws => "zapret v72.13 (tpws)",
        strategy::Engine::ByeDpi => "ByeDPI 17.3",
    }
}
