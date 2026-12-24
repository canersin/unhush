//! Yeni surum var mi? Windows ve Android'de kullanici isterse kurulum dosyasini indirir, ozetini dogrular ve kurulumu
//! sisteme birakir; oteki sistemlerde yalniz indirme sayfasi vardir.
use crate::{dns, net, settings::Settings, REPOSITORY, VERSION};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

/// Uygulamanin icinden indirilebilen dosya
pub const FILE: Option<&str> = if cfg!(windows) {
    Some("unhush-setup.exe")
} else if cfg!(target_os = "android") {
    Some("unhush-android.apk")
} else {
    None
};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Download {
    Idle,
    /// Yuzde
    Loading(u8),
    /// Dogrulandi, kurulabilir
    Ready(PathBuf),
    Failed,
}

static DOWNLOAD: Mutex<Download> = Mutex::new(Download::Idle);

fn put(d: Download) {
    *DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner()) = d;
}

pub fn download_state() -> Download {
    DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn folder() -> Option<PathBuf> {
    Some(Settings::dir()?.join("update"))
}

/// Onceki guncellemeden kalan dosyayi siler. Yalniz uygulamanin penceresi acilirken cagrilir.
pub fn clean() {
    if let Some(d) = folder() {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// Arka planda indirir. `changed` her adimda cagrilir.
pub fn download(changed: impl Fn() + Send + 'static) {
    let mut now = DOWNLOAD.lock().unwrap_or_else(|e| e.into_inner());
    if matches!(*now, Download::Loading(_) | Download::Ready(_)) {
        return;
    }
    *now = Download::Loading(0);
    drop(now);
    std::thread::spawn(move || {
        let step = |percent| {
            if download_state() != Download::Loading(percent) {
                put(Download::Loading(percent));
                changed();
            }
        };
        put(fetch(step).map_or(Download::Failed, Download::Ready));
        changed();
    });
}

fn fetch(step: impl Fn(u8)) -> Option<PathBuf> {
    let asset = asset(&latest()?, FILE?)?;
    let bytes = net::download(&asset.url, asset.size, |n| {
        step((n * 100 / asset.size.max(1)).min(99) as u8);
        true
    })?;
    if ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref() != asset.sha256 {
        return None;
    }
    let dir = folder()?;
    std::fs::create_dir_all(&dir).ok()?;
    let file = dir.join(FILE?);
    std::fs::write(&file, bytes).ok()?;
    Some(file)
}

struct Asset {
    url: String,
    size: u64,
    sha256: Vec<u8>,
}

/// Ozeti olmayan dosya indirilmez.
fn asset(release: &Value, name: &str) -> Option<Asset> {
    let a = release.get("assets")?.as_array()?.iter().find(|a| a["name"] == name)?;
    let hex = a["digest"].as_str()?.strip_prefix("sha256:")?;
    let sha256: Vec<u8> = (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()).collect::<Option<_>>()?;
    let size = a["size"].as_u64().filter(|n| *n <= 200 << 20)?;
    (sha256.len() == 32).then_some(Asset { url: a["browser_download_url"].as_str()?.into(), size, sha256 })
}

/// Kullanicinin indirecegi sayfa
pub fn page() -> String {
    format!("https://github.com/{REPOSITORY}/releases/latest")
}

/// Yeni surum cikana kadar gunde birkac kez bakar, bulunca bir kez haber verir.
pub fn watch(found: impl FnOnce(String) + Send + 'static) {
    if !wanted() {
        return;
    }
    std::thread::spawn(move || {
        let mut soon = Duration::from_secs(60);
        loop {
            let release = latest();
            if let Some(v) = release.as_ref().and_then(version) {
                return found(v);
            }
            // Bilgisayar yeni acildi, ag henuz gelmemis olabilir
            std::thread::sleep(if release.is_some() { Duration::from_secs(6 * 3600) } else { soon });
            soon = (soon * 2).min(Duration::from_secs(3600));
        }
    });
}

/// Daha yeni bir surum varsa numarasi
pub fn newer() -> Option<String> {
    if !wanted() {
        return None;
    }
    version(&latest()?)
}

fn wanted() -> bool {
    !REPOSITORY.is_empty() && !from_pacman()
}

fn latest() -> Option<Value> {
    let host = "api.github.com";
    let ip = dns::resolve(host).into_iter().find(|ip| ip.is_ipv4())?;
    serde_json::from_slice(&net::get(ip, host, &format!("/repos/{REPOSITORY}/releases/latest"))?).ok()
}

/// Bizden yeniyse numarasi
fn version(release: &Value) -> Option<String> {
    let tag = release.get("tag_name")?.as_str()?.trim_start_matches('v').to_owned();
    (parse(&tag)? > parse(VERSION)?).then_some(tag)
}

/// Pacman kurduysa guncellemeyi de o yapar
fn from_pacman() -> bool {
    let ours = std::env::current_exe().is_ok_and(|p| p.starts_with("/usr/lib/unhush"));
    let has = |dir: &Path| std::fs::read_dir(dir).is_ok_and(|d| d.flatten().any(|e| e.file_name().to_string_lossy().starts_with("unhush-")));
    ours && has(Path::new("/var/lib/pacman/local"))
}

fn parse(v: &str) -> Option<[u32; 3]> {
    let n: Vec<u32> = v.split('.').map(|p| p.parse().ok()).collect::<Option<_>>()?;
    n.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(parse("0.10.0") > parse("0.9.3"));
        assert!(parse("1.0").is_none() && parse("1.0.0-beta").is_none());
        assert!(parse(VERSION).is_some());
    }

    #[test]
    fn a_file_without_a_digest_is_refused() {
        let release =
            |digest: &str| serde_json::json!({ "assets": [{ "name": "x.exe", "size": 5, "digest": digest, "browser_download_url": "https://github.com/x" }] });
        let good = format!("sha256:{}", "0f".repeat(32));
        assert_eq!(asset(&release(&good), "x.exe").unwrap().sha256, [15; 32]);
        for bad in ["", "sha256:", "sha256:zz", "md5:0f0f", &good[..40]] {
            assert!(asset(&release(bad), "x.exe").is_none(), "{bad}");
        }
        assert!(asset(&release(&good), "y.exe").is_none());
    }

    /// Gercek internete cikar: `cargo test -p unhush-core live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_download() {
        let a = asset(&latest().unwrap(), "unhush-router-armv7.tar.gz").unwrap();
        let bytes = net::download(&a.url, a.size, |_| true).unwrap();
        assert_eq!(ring::digest::digest(&ring::digest::SHA256, &bytes).as_ref(), a.sha256);
        println!("{} bayt, ozet dogru", bytes.len());
    }
}
