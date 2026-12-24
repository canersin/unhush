//! Calisan ayari baskasina ya da baska cihaza tasimak. Kod tek satirdir: sohbette bozulmadan yapistirilir, dosyada da ayni metin durur.
use crate::{config::ListMode, settings::Settings, strategy};
use serde::{Deserialize, Serialize};

const PREFIX: &str = "UNHUSH1:";
const MAX: usize = 200_000;
pub const FILE: &str = "unhush-settings.txt";

/// Yalniz engelle ilgili ayarlar. Dil, tema ve uygulama secimi cihaza ozeldir, tasinmaz.
#[derive(Serialize, Deserialize)]
struct Portable {
    strategy: String,
    list_mode: ListMode,
    sites: Vec<String>,
    except: Vec<String>,
    voice: bool,
    dns: bool,
    adapt: bool,
    tcp_ports: String,
    udp_ports: String,
    timeout: u32,
}

pub fn export(s: &Settings) -> String {
    let p = Portable {
        strategy: s.strategy().id.into(),
        list_mode: s.list_mode,
        sites: s.sites.clone(),
        except: s.except.clone(),
        voice: s.voice,
        dns: s.dns,
        adapt: s.adapt,
        tcp_ports: s.tcp_ports.clone(),
        udp_ports: s.udp_ports.clone(),
        timeout: s.timeout,
    };
    PREFIX.to_owned() + &base64(&serde_json::to_vec(&p).unwrap_or_default())
}

/// `text` icindeki kodu `now` ayarlarina uygular; kod baska yazilarin arasinda olabilir. None: kod yok ya da gecersiz.
/// Yontem bu cihazin motorunda yoksa (Android'in VPN modu gibi) eldeki kalir: `same_method` ile anlasilir.
pub fn import(text: &str, now: &Settings) -> Option<Settings> {
    let (s, _) = read(text, now)?;
    Some(s)
}

/// Koddaki yontem bu cihazda da var mi
pub fn same_method(text: &str, now: &Settings) -> bool {
    read(text, now).is_some_and(|(_, same)| same)
}

fn read(text: &str, now: &Settings) -> Option<(Settings, bool)> {
    let code = text.get(..MAX).unwrap_or(text).split_once(PREFIX)?.1;
    // Uzun kod sohbette satirlara bolunmus olabilir
    let code: String = code.chars().take(MAX).filter(|c| !c.is_whitespace()).take_while(|c| c.is_ascii_alphanumeric() || "+/=".contains(*c)).collect();
    let p: Portable = serde_json::from_slice(&unbase64(&code)?).ok()?;
    let method = strategy::find(&p.strategy);
    let s = Settings {
        strategy: method.map_or_else(|| now.strategy().id.into(), |m| m.id.into()),
        list_mode: p.list_mode,
        sites: p.sites,
        except: p.except,
        lists: vec![],
        voice: p.voice,
        dns: p.dns,
        adapt: p.adapt,
        tcp_ports: p.tcp_ports,
        udp_ports: p.udp_ports,
        timeout: p.timeout.clamp(1, 30),
        ..now.clone()
    };
    s.engine_config().validate().ok()?;
    Some((s, method.is_some()))
}

const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

fn base64(bytes: &[u8]) -> String {
    let mut out = String::new();
    for c in bytes.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        out.extend((0..=c.len()).map(|i| char::from(DIGITS[(n >> (18 - 6 * i)) as usize & 63])));
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = vec![];
    for c in text.trim_end_matches('=').as_bytes().chunks(4) {
        let n = c.iter().try_fold(0u32, |n, b| Some(n << 6 | DIGITS.iter().position(|d| d == b)? as u32))? << (6 * (4 - c.len()));
        out.extend(&n.to_be_bytes()[1..c.len().max(1)]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_the_trip() {
        let _one = crate::strategy::ENGINE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let from = Settings {
            sites: vec!["example.com".into()],
            strategy: strategy::quick()[2].id.into(),
            dns: false,
            theme_palette: "Ocean".into(),
            ..Settings::default()
        };
        let code = export(&from);
        assert!(!code.contains(char::is_whitespace));
        let mine = Settings { apps: vec!["firefox".into()], ..Settings::default() };
        // Sohbetten kopyalanan: cevresinde yazi, icinde satir sonu
        let (a, b) = code.split_at(60);
        let got = import(&format!("al kanka:\n{a}\n  {b}\n"), &mine).unwrap();
        assert_eq!((got.sites, got.strategy, got.dns), (from.sites, from.strategy, false));
        assert_eq!((got.theme_palette, got.apps), (mine.theme_palette.clone(), mine.apps.clone()), "cihaza ozel ayarlar kalir");
    }

    #[test]
    fn broken_or_harmful_codes_are_refused() {
        let _one = crate::strategy::ENGINE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let me = Settings::default();
        let make = |f: fn(&mut Settings)| {
            let mut s = Settings::default();
            f(&mut s);
            export(&s)
        };
        for bad in ["", "UNHUSH1:", "UNHUSH1:abc", "UNHUSH1:bm90IGpzb24", "merhaba"] {
            assert!(import(bad, &me).is_none(), "{bad}");
        }
        assert!(import(&make(|s| s.sites = vec!["a.com\n--exec".into()]), &me).is_none());
        assert!(import(&make(|s| s.tcp_ports = "443 --x".into()), &me).is_none());
        let code = PREFIX.to_owned() + &base64(serde_json::to_string(&serde_json::json!({"strategy":"baska","list_mode":"Only","sites":["a.com"],"except":[],"voice":true,"dns":true,"adapt":true,"tcp_ports":"443","udp_ports":"50000-50100","timeout":900})).unwrap().as_bytes());
        let got = import(&code, &me).unwrap();
        assert_eq!((got.strategy.as_str(), got.timeout), (me.strategy().id, 30));
        assert!(!same_method(&code, &me));
    }

    #[test]
    fn base64_is_the_usual_one() {
        for (plain, code) in [("", ""), ("f", "Zg"), ("fo", "Zm8"), ("foo", "Zm9v"), ("foob", "Zm9vYg"), ("fooba", "Zm9vYmE")] {
            assert_eq!(base64(plain.as_bytes()), code);
            assert_eq!(unbase64(code).unwrap(), plain.as_bytes());
        }
        assert_eq!(unbase64("Zg==").unwrap(), b"f");
    }
}
