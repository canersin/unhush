//! Arayuz ile servis arasindaki konusma: baglanti basina bir satir JSON istek, bir satir JSON yanit.
use crate::{
    config::{ConfigError, EngineConfig},
    strategy::{self, Engine},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::{self, BufRead, BufReader, Read, Write};

#[cfg(windows)]
pub const PIPE: &str = r"\\.\pipe\unhush";

/// Linux'ta servis root'tur ve tum oturumlara hizmet eder; macOS'ta kullanicinin kendi oturumunda calisir.
#[cfg(unix)]
pub fn socket() -> std::path::PathBuf {
    if cfg!(target_os = "macos") {
        std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Library/Application Support/unhush/service.sock")
    } else {
        crate::system::run_dir().join("service.sock")
    }
}

/// Yerel SOCKS kapisi (macOS ve root'suz Android). Oteki sistemlerde trafik dogrudan yakalanir.
pub const GATE: u16 = 10818;

pub fn proxy_port() -> Option<u16> {
    (strategy::engine() != Engine::Zapret2).then_some(GATE)
}

/// ByeDPI motorunun kapisi. 0: olagan motor (onune `GATE` konur), sonrasi aramada yan yana denenenler.
pub fn engine_port(lane: u8) -> u16 {
    GATE + 1 + u16::from(lane)
}

const MAX_LINE: u64 = 1 << 20;

/// Servisin yapabildiklerinin tamami.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Request {
    Status,
    Start(EngineConfig),
    /// Arama icin gecici calistirma: ayar saklanmaz, sistem ayarina dokunulmaz
    Try(EngineConfig),
    /// Ayni ayarla en cok `net::LANES` yontem birden; her birinden yalniz kendi yerel kapi araligi gecer.
    /// Bilmeyen (eski) servis `BadRequest` der, o zaman tek tek denenir.
    TryMany(EngineConfig, Vec<String>),
    Stop,
    /// Bilgisayar acilinca son ayarla baslasin mi
    Autostart(bool),
    /// Konsol ve televizyonlar icin ev agina acik proxy
    Console(bool),
    /// Baska bir aga gecildi (Android bildirir): yerel adres ayni kalsa da siteler yeniden yoklansin
    NetworkChanged,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    /// Calisan servisin surumu
    pub version: String,
    pub running: bool,
    pub strategy: Option<String>,
    pub autostart: bool,
    /// Servis yeni aga uygun ayari ariyor
    pub adapting: bool,
    /// Motorun son satirlari
    pub log: String,
    /// Motor kendiliginden kapandiysa son satirlari
    pub crashed: Option<String>,
    /// Son ayar interneti kestigi icin geri alindi
    pub reverted: bool,
    /// Konsol ve televizyonlar icin proxy istendi mi
    pub console: bool,
    /// Istendi ama acilamadi
    pub console_error: Option<String>,
    /// Son iki dakikada onu kullanan cihazlarin yerel adresleri
    pub console_seen: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServiceError {
    Config(ConfigError),
    /// Istek anlasilmadi (arayuz ile servis farkli surum olabilir)
    BadRequest,
    EngineMissing(String),
    /// Ag kurallari eklenemedi
    Rules(String),
    /// Motor baslayamadi; son satirlari
    Engine(String),
    /// Bu sirada kullanici baska bir sey istedi (servisin kendi aramasi icin)
    Superseded,
    Io(String),
}

impl From<io::Error> for ServiceError {
    fn from(e: io::Error) -> Self {
        Self::Io(e.to_string())
    }
}

pub type Response = Result<Status, ServiceError>;

pub fn read<T: DeserializeOwned>(from: impl Read) -> io::Result<T> {
    let mut line = String::new();
    BufReader::new(from.take(MAX_LINE)).read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_str(&line)?)
}

pub fn write<T: Serialize>(mut to: impl Write, value: &T) -> io::Result<()> {
    let mut line = serde_json::to_vec(value)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_garbage() {
        let r = Request::Start(crate::config::sample());
        let mut buf = vec![];
        write(&mut buf, &r).unwrap();
        assert_eq!(read::<Request>(&buf[..]).unwrap(), r);
        for bad in ["", "{\"Run\":\"sh\"}\n", "\"Status\"", "[]\n"] {
            assert!(read::<Request>(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
