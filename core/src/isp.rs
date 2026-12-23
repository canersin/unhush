//! Internet saglayicisi. Engeli koyan saglayici oldugu icin ise yarayan ayar ona gore hatirlanir.
use crate::{dns, net};
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Isp {
    /// Saglayicinin internetteki numarasi (AS)
    pub asn: u32,
    pub name: String,
}

/// Dis IP'yi Cloudflare'den ogrenir, sahibini Team Cymru'nun DNS kayitlarindan bulur. IP'nin yalniz /24'u sorulur.
pub fn current() -> Option<Isp> {
    let trace = net::get([1, 1, 1, 1].into(), "one.one.one.one", "/cdn-cgi/trace")?;
    let trace = String::from_utf8_lossy(&trace).into_owned();
    let ip: Ipv4Addr = trace.lines().find_map(|l| l.strip_prefix("ip="))?.parse().ok()?;
    let [a, b, c, _] = ip.octets();
    let origin = field(&dns::txt(&format!("{c}.{b}.{a}.origin.asn.cymru.com"))?, 0)?;
    // Bir adres araligini iki saglayici duyurabilir: "123 456"
    let asn: u32 = origin.split(' ').next()?.parse().ok()?;
    let name = dns::txt(&format!("AS{asn}.asn.cymru.com")).and_then(|t| field(&t, 4)).unwrap_or_else(|| format!("AS{asn}"));
    Some(Isp { asn, name })
}

/// "9121 | 192.0.2.0/24 | TR | ripencc | 2005-11-29"
fn field(text: &str, index: usize) -> Option<String> {
    Some(text.split('|').nth(index)?.trim().to_owned()).filter(|f| !f.is_empty())
}
