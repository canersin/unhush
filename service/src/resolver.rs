//! Linux: bu bilgisayarin DNS sorulari (port 53) buraya yonlendirilir ve sifreli yoldan yanitlanir.
//! Sifreli DNS'e ulasilamazsa ya da ad yalniz yerel agda biliniyorsa agin kendi sunucusuna sorulur.
use crate::platform::MARK;
use std::{
    fs, io,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, TcpListener, TcpStream, UdpSocket},
    os::fd::AsRawFd,
    sync::{
        atomic::{AtomicUsize, Ordering::SeqCst},
        LazyLock, OnceLock,
    },
    thread,
    time::Duration,
};
use unhush_core::dns::{self, Cache};

static CACHE: LazyLock<Cache> = LazyLock::new(Cache::default);
static BUSY: AtomicUsize = AtomicUsize::new(0);
const MAX_BUSY: usize = 200;

/// Ilk cagrida dinlemeye baslar; dinlenen port hep aynidir.
pub fn port() -> io::Result<u16> {
    static PORT: OnceLock<u16> = OnceLock::new();
    if let Some(p) = PORT.get() {
        return Ok(*p);
    }
    let v4 = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = v4.local_addr()?.port();
    serve_tcp(TcpListener::bind((Ipv4Addr::LOCALHOST, port))?);
    serve_udp(v4);
    // IPv6 kapali olabilir
    if let (Ok(u), Ok(t)) = (UdpSocket::bind((Ipv6Addr::LOCALHOST, port)), TcpListener::bind((Ipv6Addr::LOCALHOST, port))) {
        serve_udp(u);
        serve_tcp(t);
    }
    Ok(*PORT.get_or_init(|| port))
}

/// Ayni anda sinirli sayida is; fazlasi dusurulur (soran yeniden sorar).
fn spawn(work: impl FnOnce() + Send + 'static) {
    if BUSY.fetch_add(1, SeqCst) >= MAX_BUSY {
        BUSY.fetch_sub(1, SeqCst);
        return;
    }
    thread::spawn(move || {
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
        BUSY.fetch_sub(1, SeqCst);
    });
}

fn serve_udp(socket: UdpSocket) {
    thread::spawn(move || {
        let mut buf = [0; 4096];
        loop {
            let Ok((n, from)) = socket.recv_from(&mut buf) else { continue };
            let (query, Ok(socket)) = (buf[..n].to_vec(), socket.try_clone()) else { continue };
            spawn(move || {
                let _ = socket.send_to(&dns::fit_udp(&query, answer(&query)), from);
            });
        }
    });
}

fn serve_tcp(listener: TcpListener) {
    thread::spawn(move || {
        for peer in listener.incoming().flatten() {
            spawn(move || {
                let _ = talk(peer);
            });
        }
    });
}

/// TCP'de her mesajin onunde iki baytlik uzunluk vardir; baglantida birden cok soru gelebilir.
fn talk(mut peer: TcpStream) -> io::Result<()> {
    peer.set_read_timeout(Some(Duration::from_secs(10)))?;
    peer.set_write_timeout(Some(Duration::from_secs(10)))?;
    loop {
        let mut len = [0; 2];
        peer.read_exact(&mut len)?;
        let mut query = vec![0; u16::from_be_bytes(len) as usize];
        peer.read_exact(&mut query)?;
        let a = answer(&query);
        peer.write_all(&[&(a.len() as u16).to_be_bytes()[..], &a].concat())?;
    }
}

fn answer(query: &[u8]) -> Vec<u8> {
    dns::answer(&CACHE, query, ask_network)
}

/// Agin kendi DNS sunuculari
fn network_servers() -> Vec<IpAddr> {
    // Sonuncu OpenWrt'nin saglayicidan aldigi sunucular; /etc/resolv.conf orada modemin kendisini gosterir
    let files = ["/run/systemd/resolve/resolv.conf", "/run/NetworkManager/no-stub-resolv.conf", "/etc/resolv.conf", "/tmp/resolv.conf.d/resolv.conf.auto"];
    let texts = files.iter().filter_map(|f| fs::read_to_string(f).ok());
    let mut out: Vec<IpAddr> = vec![];
    for t in texts {
        let found = t.lines().filter_map(|l| l.trim().strip_prefix("nameserver")?.trim().parse::<IpAddr>().ok()).filter(|ip| !ip.is_loopback());
        found.for_each(|ip| {
            if !out.contains(&ip) {
                out.push(ip)
            }
        });
    }
    if cfg!(target_os = "android") {
        // "DnsAddresses: [ /192.168.1.1,/fe80::1 ]"
        let text = std::process::Command::new("/system/bin/dumpsys").arg("connectivity").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned());
        let text = text.unwrap_or_default();
        let list = text.split("DnsAddresses: [").nth(1).and_then(|t| t.split(']').next()).unwrap_or_default();
        out = list.split(',').filter_map(|a| a.trim().trim_start_matches('/').parse().ok()).collect();
    }
    out.truncate(2);
    out
}

fn ask_network(query: &[u8]) -> Option<Vec<u8>> {
    network_servers().into_iter().find_map(|ip| {
        let any: IpAddr = if ip.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
        let s = UdpSocket::bind((any, 0)).ok()?;
        let mark = MARK;
        // Isaretli paket yeniden buraya yonlendirilmez
        let r = unsafe { libc::setsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_MARK, (&raw const mark).cast(), size_of::<u32>() as u32) };
        if r != 0 {
            return None;
        }
        dns::ask_plain(&s, ip, query)
    })
}
