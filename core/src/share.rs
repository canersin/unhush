//! Arama sonucunu isteyen kullanicidan toplamak. Yalniz "Gonder"e basinca calisir; giden metin ekranda gosterilenin aynisidir.
//! Alan taraf: server/share. Ulkeyi ve saglayiciyi o ekler, IP adresini saklamaz.
use crate::{dns, net};

/// Toplayan adres. Bossa paylasma hic onerilmez.
pub const HOST: &str = "";

pub fn send(report: &str) -> bool {
    dns::resolve(HOST).into_iter().filter(|ip| ip.is_ipv4()).take(2).any(|ip| net::post(ip, HOST, "/", report))
}
