//! Linux: bu bilgisayarin DNS sorulari (port 53) buraya yonlendirilir ve sifreli yoldan yanitlanir.
//! Sifreli DNS'e ulasilamazsa ya da ad yalniz yerel agda biliniyorsa agin kendi sunucusuna sorulur.
use crate::platform::MARK;
use std::{
    fs, io,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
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
                let _ = socket.send_to(&fit(&query, answer(&query)), from);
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
    if query.len() < 12 {
        return vec![];
    }
    if let Some(a) = CACHE.get(query) {
        return a;
    }
    let secure = dns::ask(query);
    let a = match secure {
        Some(a) if !dns::is_missing(&a) => a,
        missing => match ask_network(query).filter(|a| missing.is_none() || !dns::is_missing(a)).or(missing) {
            Some(a) => a,
            None => return failed(query),
        },
    };
    CACHE.put(query, &a);
    a
}

/// SERVFAIL
fn failed(query: &[u8]) -> Vec<u8> {
    let mut a = query.to_vec();
    a[2] |= 0x80;
    a[3] = a[3] & 0xf0 | 2;
    a
}

/// UDP'ye sigmayan yanit yerine "TCP ile sor" isareti
fn fit(query: &[u8], answer: Vec<u8>) -> Vec<u8> {
    let extended = query.get(10..12).is_some_and(|n| n != [0, 0]); // EDNS
    if answer.len() <= if extended { 1232 } else { 512 } {
        return answer;
    }
    let mut a = query.to_vec();
    a[2] = answer[2] | 2;
    a[3] = answer[3];
    a
}

/// Agin kendi DNS sunuculari
fn network_servers() -> Vec<IpAddr> {
    let files = ["/run/systemd/resolve/resolv.conf", "/run/NetworkManager/no-stub-resolv.conf", "/etc/resolv.conf"];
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
        s.connect(SocketAddr::new(ip, 53)).ok()?;
        s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
        s.send(query).ok()?;
        let mut buf = [0; 4096];
        let n = s.recv(&mut buf).ok()?;
        (n >= 12 && buf[..2] == query[..2]).then(|| buf[..n].to_vec())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_answers_ask_for_tcp_and_failures_are_marked() {
        let q = [7, 7, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1];
        let short = fit(&q, vec![0x80; 600]);
        assert_eq!((short.len(), short[2] & 2, short[..2].to_vec()), (q.len(), 2, vec![7, 7]));
        assert_eq!(fit(&q, vec![1; 512]).len(), 512);
        let f = failed(&q);
        assert_eq!((f[2] & 0x80, f[3] & 15), (0x80, 2));
        assert!(answer(&[1, 2, 3]).is_empty());
    }
}
