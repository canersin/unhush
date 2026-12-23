//! Yeni surum var mi? Yalniz haber verir; indirip kurmaz.
use crate::{dns, net, REPOSITORY, VERSION};

/// Daha yeni bir surum varsa numarasi
pub fn newer() -> Option<String> {
    if REPOSITORY.is_empty() {
        return None;
    }
    let host = "api.github.com";
    let ip = dns::resolve(host).into_iter().find(|ip| ip.is_ipv4())?;
    let body = net::get(ip, host, &format!("/repos/{REPOSITORY}/releases/latest"))?;
    let tag = serde_json::from_slice::<serde_json::Value>(&body).ok()?.get("tag_name")?.as_str()?.trim_start_matches('v').to_owned();
    (parse(&tag)? > parse(VERSION)?).then_some(tag)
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
