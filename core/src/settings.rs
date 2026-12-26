//! Kullanicinin ayarlari; arayuz ve komut satiri ayni dosyayi kullanir.
use crate::{
    community::Taken,
    config::{join_ports, AppMode, EngineConfig, ListMode},
    i18n::Lang,
    presets::{self, Target, PRESETS},
    strategy::{self, quick, Strategy},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub lang: Lang,
    pub voice: bool,
    /// Sifreli DNS
    pub dns: bool,
    /// Ag degisince kendini ayarla
    pub adapt: bool,
    /// Android: zapret2 root ile calissin; kapaliysa VPN tuneli ve ByeDPI
    pub root: bool,
    /// Saatin yanindaki simge
    pub tray: bool,
    /// Arama bitince sonucu paylasmayi sor
    pub ask_share: bool,
    /// Masaustu uygulamasindaki hareketler
    pub motion: bool,
    pub list_mode: ListMode,
    pub sites: Vec<String>,
    pub except: Vec<String>,
    /// Acik topluluk listeleri ve uygulama gruplari: siteleri yukaridakilere katilmistir
    pub lists: Vec<Taken>,
    /// Hangi ulkenin listeleri gorunsun; `None`: bulundugu, bos: hepsi
    pub country: Option<String>,
    pub app_mode: AppMode,
    pub apps: Vec<String>,
    pub strategy: String,
    pub tcp_ports: String,
    pub udp_ports: String,
    pub timeout: u32,
    pub theme_palette: String,
    /// #RRGGBB
    pub theme_custom_color: String,
    /// Elle secilen resim; bos ise masaustununki bulunur.
    pub theme_wallpaper: String,
}

/// Discord sesin ve yayinin baglantisini (*.discord.media) bunlardan birine verir; hangisi oldugunu sunucu secer.
/// Kullanici bilmek zorunda kalmasin: Discord sesi acikken kendiliginden eklenirler.
const DISCORD_TCP: &str = "443,2053,2083,2087,2096,8443";
const DISCORD_UDP: &str = "19294-19344,50000-50100";

impl Default for Settings {
    fn default() -> Self {
        let mut sites = vec![];
        PRESETS[..2].iter().rev().for_each(|p| p.add(&mut sites));
        Self {
            lang: Lang::system(),
            voice: true,
            dns: true,
            adapt: true,
            root: false,
            tray: true,
            ask_share: true,
            motion: true,
            list_mode: ListMode::Only,
            sites,
            except: vec![],
            lists: vec![],
            country: None,
            app_mode: AppMode::All,
            apps: vec![],
            strategy: quick()[0].id.into(),
            tcp_ports: "443".into(),
            udp_ports: "50000-50100".into(),
            timeout: 5,
            theme_palette: "Midnight".into(),
            theme_custom_color: "#4C9BFF".into(),
            theme_wallpaper: String::new(),
        }
    }
}

impl Settings {
    /// Ayarlarin ve kullaniciya ait oteki dosyalarin klasoru
    pub fn dir() -> Option<PathBuf> {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let dir = if cfg!(windows) {
            var("APPDATA")?
        } else if cfg!(target_os = "macos") {
            var("HOME")?.join("Library/Application Support")
        } else {
            var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
        };
        Some(dir.join("unhush"))
    }

    fn path() -> Option<PathBuf> {
        Some(Self::dir()?.join("settings.json"))
    }

    pub fn load() -> Self {
        Self::path().and_then(|p| std::fs::read(p).ok()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or(std::io::ErrorKind::NotFound)?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp"); // yarim yazilmis dosya kalmasin
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(tmp, path)
    }

    pub fn strategy(&self) -> &'static Strategy {
        strategy::find(&self.strategy).unwrap_or(&quick()[0])
    }

    pub fn engine_config(&self) -> EngineConfig {
        EngineConfig {
            strategy: self.strategy().id.into(),
            list_mode: self.list_mode,
            sites: self.sites.clone(),
            except: self.except.clone(),
            ips: vec![],
            voice: self.voice,
            dns: self.dns,
            adapt: self.adapt,
            tcp_ports: if self.voice { join_ports(&self.tcp_ports, DISCORD_TCP) } else { self.tcp_ports.clone() },
            udp_ports: join_ports(&self.udp_ports, DISCORD_UDP),
            // Etkisi olmayan bir degisiklik motoru yeniden baslatmasin
            app_mode: if self.apps.is_empty() { AppMode::All } else { self.app_mode },
            apps: if self.app_mode == AppMode::All { vec![] } else { self.apps.clone() },
        }
    }

    /// Uygulama secimi etkin mi (`EngineConfig::app_filter` ile ayni kural)
    pub fn selects_apps(&self) -> bool {
        self.app_mode != AppMode::All && !self.apps.is_empty()
    }

    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout.clamp(1, 30).into())
    }

    pub fn targets(&self) -> Vec<Target> {
        presets::targets(&self.sites)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Eski ayar dosyalarinda yalniz 443 yazar: yayin yine de acilmali
    #[test]
    fn discord_ports_are_added_while_its_voice_is_on() {
        let mut s = Settings { tcp_ports: "80,443".into(), udp_ports: "50000-50100".into(), ..Settings::default() };
        let c = s.engine_config();
        assert_eq!((c.tcp_ports.as_str(), c.udp_ports.as_str()), ("80,443,2053,2083,2087,2096,8443", "19294-19344,50000-50100"));
        c.validate().unwrap();
        s.voice = false;
        assert_eq!(s.engine_config().tcp_ports, "80,443");
        s.voice = true;
        s.tcp_ports = "443 x".into();
        assert!(s.engine_config().validate().is_err());
    }
}
