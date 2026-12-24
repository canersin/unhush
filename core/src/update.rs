//! Yeni surum var mi? Yalniz haber verir; indirip kurmaz.
use crate::{dns, net, REPOSITORY, VERSION};
use std::{path::Path, time::Duration};

/// Kullanicinin indirecegi sayfa
pub fn page() -> String {
    format!("https://github.com/{REPOSITORY}/releases/latest")
}

/// Yeni surum cikana kadar gunde birkac kez bakar, bulunca bir kez haber verir.
pub fn watch(found: impl FnOnce(String) + Send + 'static) {
    std::thread::spawn(move || loop {
        if let Some(v) = newer() {
            return found(v);
        }
        std::thread::sleep(Duration::from_secs(6 * 3600));
    });
}

/// Daha yeni bir surum varsa numarasi
pub fn newer() -> Option<String> {
    if REPOSITORY.is_empty() || from_pacman() {
        return None;
    }
    let host = "api.github.com";
    let ip = dns::resolve(host).into_iter().find(|ip| ip.is_ipv4())?;
    let body = net::get(ip, host, &format!("/repos/{REPOSITORY}/releases/latest"))?;
    let tag = serde_json::from_slice::<serde_json::Value>(&body).ok()?.get("tag_name")?.as_str()?.trim_start_matches('v').to_owned();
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
}
