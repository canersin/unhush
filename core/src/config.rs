//! Servise gonderilen ayar. Servis `validate` disinda hicbir alana guvenmez.
use crate::{
    apps,
    strategy::{self, Strategy},
};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ListMode {
    Only,
    Except,
}

/// Hangi uygulamalarin baglantilari
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum AppMode {
    #[default]
    All,
    Only,
    Except,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct EngineConfig {
    /// `strategy::all` icindeki bir kimlik
    pub strategy: String,
    pub list_mode: ListMode,
    pub sites: Vec<String>,
    pub except: Vec<String>,
    /// `sites` adreslerinin IP'leri; yalniz `needs_ips` stratejileri kullanir.
    pub ips: Vec<IpAddr>,
    pub voice: bool,
    /// Sifreli DNS
    pub dns: bool,
    /// Ag degisince kendini ayarla
    pub adapt: bool,
    pub tcp_ports: String,
    pub udp_ports: String,
    #[serde(default)]
    pub app_mode: AppMode,
    /// Adlar `apps` modulundeki gibi
    #[serde(default)]
    pub apps: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum ConfigError {
    UnknownStrategy,
    EmptyList,
    BadSite,
    BadPorts,
    BadApp,
    TooLong,
}

const MAX_ENTRIES: usize = 5000;
const MAX_APPS: usize = 200;

/// Alt alan adlari cok ve degisken oldugu icin bu servislerin kendi IP araliklari eklenir.
const KNOWN_NETS: &[(&str, &str)] = &[("discord.com", "162.159.128.0/20"), ("roblox.com", "128.116.0.0/17")];

impl EngineConfig {
    pub fn validate(&self) -> Result<&'static Strategy, ConfigError> {
        let s = strategy::find(&self.strategy).ok_or(ConfigError::UnknownStrategy)?;
        if self.sites.len().max(self.except.len()).max(self.ips.len()) > MAX_ENTRIES || self.apps.len() > MAX_APPS {
            return Err(ConfigError::TooLong);
        }
        // Yalniz zaten sade yazilmis adlar gecer: parse_domain'in ciktisi kendisidir
        if !self.sites.iter().chain(&self.except).all(|d| parse_domain(d).as_ref() == Some(d)) {
            return Err(ConfigError::BadSite);
        }
        if parse_ports(&self.tcp_ports).is_none() || parse_ports(&self.udp_ports).is_none() {
            return Err(ConfigError::BadPorts);
        }
        if !self.apps.iter().all(|a| apps::valid(a)) {
            return Err(ConfigError::BadApp);
        }
        // Bos liste motorda "her site" demektir
        if self.sites.is_empty() && (self.list_mode == ListMode::Only || s.needs_ips) {
            return Err(ConfigError::EmptyList);
        }
        Ok(s)
    }

    /// Uygulama secimi varsa: (yalniz bunlar mi, adlar). Bos liste secim sayilmaz.
    pub fn app_filter(&self) -> Option<(bool, &[String])> {
        (self.app_mode != AppMode::All && !self.apps.is_empty()).then_some((self.app_mode == AppMode::Only, &self.apps))
    }

    /// Motorun IP listesi. Bos liste "her adres" demek oldugu icin en az bir satir vardir.
    pub fn ip_lines(&self) -> Vec<String> {
        let mut out: Vec<String> = KNOWN_NETS.iter().filter(|(d, _)| self.sites.iter().any(|s| s == d)).map(|(_, n)| n.to_string()).collect();
        out.extend(self.ips.iter().map(|ip| ip.to_string()));
        if out.is_empty() {
            out.push("192.0.2.1".into()); // belge adresi: hicbir seyle eslesmez
        }
        out
    }
}

/// Yazilan adresten alan adini cikarir ("https://www.Discord.com/app" -> "discord.com"); gecersizse None.
pub fn parse_domain(input: &str) -> Option<String> {
    let s = input.trim().to_lowercase();
    let s = s.split_once("://").map_or(s.as_str(), |(_, r)| r);
    let s = s.split(['/', '?', '#', ':']).next()?.trim_end_matches('.');
    let s = s.strip_prefix("www.").unwrap_or(s);
    let label =
        |l: &str| !l.is_empty() && l.len() <= 63 && !l.starts_with('-') && !l.ends_with('-') && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let ok = s.len() <= 253 && s.contains('.') && s.split('.').all(label) && !s.split('.').next_back()?.bytes().all(|b| b.is_ascii_digit());
    ok.then(|| s.to_owned())
}

/// "443" ya da "80,443,50000-50100"
pub fn parse_ports(s: &str) -> Option<Vec<(u16, u16)>> {
    let port = |x: &str| x.bytes().all(|b| b.is_ascii_digit()).then(|| x.parse::<u16>().ok()).flatten().filter(|p| *p > 0);
    let one = |part: &str| match part.split_once('-') {
        None => port(part).map(|p| (p, p)),
        Some((a, b)) => Some((port(a)?, port(b)?)).filter(|(a, b)| a <= b),
    };
    s.split(',').map(one).collect()
}

/// Iki port listesi bir arada, sirali ve cakismasiz: nft kesisen araliklari kabul etmez. Bozuk liste oldugu gibi kalir, `validate` yakalar.
pub fn join_ports(own: &str, more: &str) -> String {
    let (Some(mut all), Some(more)) = (parse_ports(own), parse_ports(more)) else { return own.into() };
    all.extend(more);
    all.sort_unstable();
    all.dedup_by(|next, kept| {
        let joined = next.0 <= kept.1;
        if joined {
            kept.1 = kept.1.max(next.1);
        }
        joined
    });
    format_ports(&all, ",")
}

pub fn format_ports(ports: &[(u16, u16)], sep: &str) -> String {
    ports.iter().map(|(a, b)| if a == b { a.to_string() } else { format!("{a}-{b}") }).collect::<Vec<_>>().join(sep)
}

#[cfg(test)]
pub(crate) fn sample() -> EngineConfig {
    EngineConfig {
        strategy: "record-sni".into(),
        list_mode: ListMode::Only,
        sites: vec!["discord.com".into()],
        except: vec!["gov.tr".into()],
        ips: vec![[1, 2, 3, 4].into()],
        voice: true,
        dns: false,
        adapt: false,
        tcp_ports: "443".into(),
        udp_ports: "50000-50100".into(),
        app_mode: AppMode::Except,
        apps: vec!["discord".into()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domains() {
        assert_eq!(parse_domain(" https://www.Discord.com/app?x=1 ").as_deref(), Some("discord.com"));
        assert_eq!(parse_domain("sub.example.co.uk:443").as_deref(), Some("sub.example.co.uk"));
        for bad in ["", "discord", "a b.com", "-a.com", "a..com", "1.2.3.4", "x.com;rm -rf", "$(id).com", "--new.com", "a.com\nb.com"] {
            assert_eq!(parse_domain(bad), None, "{bad}");
        }
    }

    #[test]
    fn ports() {
        assert_eq!(format_ports(&parse_ports("80,443,50000-50100").unwrap(), ", "), "80, 443, 50000-50100");
        assert_eq!(join_ports("443", "2053,443"), "443,2053");
        assert_eq!(join_ports("50000-65535,80", "19294-19344,50000-50100"), "80,19294-19344,50000-65535");
        assert_eq!(join_ports("1-10,5", "8-12"), "1-12");
        assert_eq!(join_ports("443 accept", "2053"), "443 accept");
        for bad in ["", "0", "70000", "5-1", "80,", "a", "1-2-3", "443 --new", "+443", "443 }"] {
            assert!(parse_ports(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_known_and_clean_values_pass() {
        assert!(sample().validate().is_ok());
        let bad = |f: fn(&mut EngineConfig), e| {
            let mut c = sample();
            f(&mut c);
            assert_eq!(c.validate().err(), Some(e));
        };
        bad(|c| c.strategy = "--lua-init=@/tmp/x".into(), ConfigError::UnknownStrategy);
        bad(|c| c.sites = vec!["A.com".into()], ConfigError::BadSite);
        bad(|c| c.except = vec!["a.com\n--new".into()], ConfigError::BadSite);
        bad(|c| c.tcp_ports = "443 accept".into(), ConfigError::BadPorts);
        bad(|c| c.sites.clear(), ConfigError::EmptyList);
        bad(|c| c.apps = vec!["a\" } accept".into()], ConfigError::BadApp);
    }

    #[test]
    fn ip_list_is_never_empty() {
        let mut c = sample();
        assert_eq!(c.ip_lines(), ["162.159.128.0/20", "1.2.3.4"]);
        c.sites = vec!["example.com".into()];
        c.ips.clear();
        assert_eq!(c.ip_lines(), ["192.0.2.1"]);
    }
}
