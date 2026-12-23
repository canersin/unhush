//! Sistemin kendi DNS'i ve baglantisiyla siteleri dener: baska bir uygulamanin gordugu budur.  probe [SITE...]
use std::{
    net::{ToSocketAddrs, UdpSocket},
    time::{Duration, Instant},
};
use unhush_core::net;

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let hosts = if given.is_empty() { ["discord.com", "www.roblox.com", "example.com"].map(String::from).to_vec() } else { given };
    for h in hosts {
        let t = Instant::now();
        let ips: Vec<_> = (h.as_str(), 443).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect()).unwrap_or_default();
        let dns = t.elapsed().as_millis();
        println!("{h}: {} dns={dns}ms toplam={}ms {ips:?}", net::check_at(&h, &ips, Duration::from_secs(6), None), t.elapsed().as_millis());
    }
    // Ses gibi UDP trafigi: bir saat sunucusuna sor
    let udp = || -> std::io::Result<usize> {
        let s = UdpSocket::bind("0.0.0.0:0")?;
        s.set_read_timeout(Some(Duration::from_secs(4)))?;
        let mut packet = [0u8; 48];
        packet[0] = 0x1b;
        s.send_to(&packet, "time.cloudflare.com:123")?;
        s.recv(&mut packet)
    };
    println!("udp: {:?}", udp());
}
