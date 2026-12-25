//! Konsol ve televizyon destegi: PC, bunlar icin ev agina acik bir HTTP proxy'si olur (servisteki `console`).
//! Burada iki tarafin da bildigi seyler var: kapi, PC'nin adresi, adimlar.
use crate::i18n::Lang;
use std::net::{Ipv4Addr, UdpSocket};

pub const PORT: u16 = 10880;

/// Bu bilgisayarin ev agindaki adresi (paket gonderilmez, yalniz yol aranir)
pub fn address() -> Option<Ipv4Addr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("1.1.1.1:443").ok()?;
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    }
}

pub fn about(l: Lang) -> &'static str {
    l.t(
        "PS5, Xbox ve proxy ayarı olan televizyonlar siteleri bu bilgisayar üzerinden açar. Bilgisayar açık kalmalı.",
        "PS5, Xbox and TVs with a proxy setting open sites through this computer. It has to stay on.",
    )
}

/// Ne kapsanmaz: bastan soylenir
pub fn limits(l: Lang) -> &'static str {
    l.t(
        "Oyunların içi ve sesli sohbet çoğunlukla proxy kullanmaz; onlar için Unhush modeme kurulmalı. Yalnız kendi ev ağında aç: aynı ağdaki herkes kullanabilir.",
        "Games themselves and voice chat mostly ignore a proxy; for those, install Unhush on the router. Turn this on only at home: anyone on the same network can use it.",
    )
}

pub fn steps(l: Lang) -> [&'static str; 3] {
    [
        l.t("PS5'te Ayarlar > Ağ > Ayarlar > İnternet Bağlantısı Kur'u aç.", "On the PS5 open Settings > Network > Settings > Set Up Internet Connection."),
        l.t(
            "Bağlı olduğun ağın üstünde Options düğmesine bas, Gelişmiş Ayarlar'a gir.",
            "Press the Options button on the network you use and open Advanced Settings.",
        ),
        l.t("Proxy Sunucusu'nu Kullan yap, yukarıdaki adresi ve portu yaz, kaydet.", "Set Proxy Server to Use, enter the address and port above, and save."),
    ]
}

/// Linux'ta acik bir guvenlik duvari baglantiyi keser. Kendimiz degistirmeyiz, komutunu veririz.
pub fn firewall(ip: Ipv4Addr) -> Option<String> {
    let [a, b, c, _] = ip.octets();
    let exists = |p: &str| std::path::Path::new(p).exists();
    let ufw = || std::fs::read_to_string("/etc/ufw/ufw.conf").is_ok_and(|t| t.lines().any(|l| l.trim() == "ENABLED=yes"));
    if !cfg!(target_os = "linux") {
        None
    } else if ufw() {
        Some(format!("sudo ufw allow proto tcp from {a}.{b}.{c}.0/24 to any port {PORT}"))
    } else if exists("/run/firewalld") || exists("/run/firewalld.pid") {
        Some(format!("sudo firewall-cmd --permanent --add-port={PORT}/tcp && sudo firewall-cmd --reload"))
    } else {
        None
    }
}

pub fn failed(error: &str, l: Lang) -> String {
    format!("{} {error}", l.t("Paylaşım açılamadı:", "Sharing could not start:"))
}
