//! Arama sonucunu isteyen kullanicidan toplamak ve toplananlardan yararlanmak. Sonuc yalniz "Gonder"e basinca gider;
//! giden metin ekranda gosterilenin aynisidir. Alan taraf: server/share. Ulkeyi ve saglayiciyi o ekler, IP adresini saklamaz.
use crate::{
    community::{self, Served},
    dns, net, strategy,
};
use std::net::IpAddr;

/// Toplayan adres. Bossa paylasma hic onerilmez ve hicbir sey sorulmaz.
pub const HOST: &str = "unhush-share.unhush.workers.dev";

fn servers() -> impl Iterator<Item = IpAddr> {
    dns::resolve(HOST).into_iter().filter(|ip| ip.is_ipv4()).take(2)
}

pub fn send(report: &str) -> bool {
    servers().any(|ip| net::post(ip, HOST, "/", report))
}

/// Kullanicinin bildirdigi site sorunu
pub fn send_problem(report: &str) -> bool {
    servers().any(|ip| net::post(ip, HOST, "/problem", report))
}

/// Topluluk listeleri; None: ulasilamadi
pub fn lists() -> Option<Served> {
    servers().find_map(|ip| net::get(ip, HOST, "/lists?all")).and_then(|b| community::parse(&b))
}

/// Listenin resmi (PNG). Yolu sunucu soyler: yalniz kendi resim yollarimiz istenir.
pub fn logo(path: &str) -> Option<Vec<u8>> {
    let good = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    let known = path.strip_prefix("/logo/").is_some_and(good) || path.strip_prefix("/logos/").and_then(|p| p.strip_suffix(".png")).is_some_and(good);
    known.then(|| servers().find_map(|ip| net::get(ip, HOST, path))).flatten().filter(|b| b.starts_with(b"\x89PNG"))
}

/// Bu saglayicidaki baska kullanicilarda ise yarayan yontemler. Yalniz motorun adi gider; saglayiciyi sunucu baglantidan bilir.
pub fn popular() -> Vec<&'static str> {
    if HOST.is_empty() {
        return vec![];
    }
    let engine = crate::engine_version().split(' ').next().unwrap_or_default();
    let found = servers().find_map(|ip| net::get(ip, HOST, &format!("/methods?engine={engine}")));
    found.map(|b| known(&b)).unwrap_or_default()
}

/// Sunucudan gelene guvenilmez: yalniz bizde olan yontemlerin adlari sayilir.
fn known(body: &[u8]) -> Vec<&'static str> {
    let ids: Vec<String> = serde_json::from_slice(body).unwrap_or_default();
    ids.iter().filter_map(|id| strategy::find(id)).map(|s| s.id).take(5).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_own_methods_are_accepted() {
        let first = strategy::quick()[0].id;
        assert_eq!(known(format!(r#"["--lua=x", "{first}", "yok"]"#).as_bytes()), [first]);
        assert!(known(b"<html>").is_empty() && known(br#"{"a":1}"#).is_empty());
    }

    #[test]
    fn a_logo_is_asked_only_from_our_own_paths() {
        for odd in ["", "/", "/lists", "/logo/", "/logos/../x.png", "/logo/1 HTTP/1.1\r\nX: y", "https://a.com/logo/1", "/logos/a.svg"] {
            assert_eq!(logo(odd), None, "{odd}");
        }
    }

    /// Gercek sunucuya bir deneme kaydi yollar: `cargo test -p unhush-core live_share -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live_share() {
        let report = crate::model::share_report(&Default::default(), &crate::model::Model::new(|| {}, crate::backend::Real));
        println!("{report}");
        assert!(send(&report));
        println!("ise yarayanlar: {:?}", popular());
    }
}
