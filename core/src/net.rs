//! Bir sitenin acilip acilmadigini gercek TLS baglantisiyla dener; engelli DNS'e karsi sifreli DNS ile IP bulur.
use crate::dns;
use rustls::{pki_types::ServerName, ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::sync::{
    atomic::{AtomicU16, Ordering::Relaxed},
    Arc, OnceLock,
};
use std::thread;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Site {
    Open,
    /// Yanlis IP veriliyor ya da ad bulunamiyor; dogru IP ile acilir
    Dns,
    /// Baglanti kuruluyor ya da kurulamiyor, site acilmiyor
    Blocked,
}

/// Site nasil kapaniyor: saglayicinin engelleme bicimini gosterir
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    /// TCP bile kurulamadi
    NoConnection,
    /// Baglanti kuruldu, karsidan "kes" geldi
    Reset,
    /// Baglanti kuruldu, sonra hicbir sey gelmedi
    NoAnswer,
    /// Baglanti duzgunce kapatildi ama yanit yok
    Closed,
    /// Yanit geldi ama siteden degil: sertifika tutmuyor ya da TLS degil
    WrongAnswer,
}

impl Failure {
    fn of(e: &io::Error) -> Self {
        use io::ErrorKind::*;
        match e.kind() {
            ConnectionReset | ConnectionAborted | BrokenPipe => Self::Reset,
            WouldBlock | TimedOut => Self::NoAnswer,
            InvalidData | InvalidInput => Self::WrongAnswer,
            _ => Self::Closed,
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            Self::NoConnection => "no connection",
            Self::Reset => "reset",
            Self::NoAnswer => "no answer",
            Self::Closed => "closed",
            Self::WrongAnswer => "wrong answer",
        }
    }
}

/// Kucuk ClientHello tek pakete sigar; tarayicilarinki (kuantum anahtari yuzunden) iki pakete tasar.
/// Ikisi DPI'da ve stratejilerde farkli davranir, o yuzden ikisi de denenir.
#[derive(Clone, Copy)]
enum Hello {
    Small,
    Browser,
}

fn tls(hello: Hello) -> Arc<ClientConfig> {
    static CONFIGS: [OnceLock<Arc<ClientConfig>>; 2] = [const { OnceLock::new() }; 2];
    CONFIGS[hello as usize]
        .get_or_init(|| {
            let roots = RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
            // ring'de kuantum anahtari yok; tarayici boyutunu ALPN ile dolduruyoruz (Hello::Browser)
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let mut c = ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("ring")
                .with_root_certificates(roots)
                .with_no_client_auth();
            c.resumption = rustls::client::Resumption::disabled(); // her deneme bastan, ad acikta
            c.alpn_protocols = vec![b"http/1.1".to_vec()];
            if let Hello::Browser = hello {
                c.alpn_protocols.extend((0..7).map(|i| vec![b'a' + i; 200]));
            }
            Arc::new(c)
        })
        .clone()
}

pub type Tls = StreamOwned<ClientConnection, TcpStream>;

/// `ip`:443'e baglanir; sertifika ilk yazmada `host` icin dogrulanir.
pub fn connect(ip: IpAddr, host: &str, timeout: Duration) -> Option<Tls> {
    open_tls(ip, host, Hello::Small, timeout, Via::System)
}

/// Baglantinin nereden gecirilecegi
#[derive(Clone, Copy)]
pub enum Via {
    /// Oldugu gibi; motor aciksa sistemin kurallariyla ona ugrar
    System,
    /// Yerel SOCKS kapisi
    Proxy(u16),
    /// Ayni anda calisan deneme motorlarindan biri, 1'den baslar
    Lane(u8),
}

/// Aramada ayni anda en cok bu kadar yontem denenir
pub const LANES: u8 = if cfg!(target_os = "linux") {
    8
} else if cfg!(any(target_os = "android", windows)) {
    4
} else {
    1
};

/// Her yontemin motoru ayri surectir: modem gibi zayif cihazlarda cekirdek sayisi kadar
pub fn lanes() -> u8 {
    thread::available_parallelism().map_or(1, |n| n.get().min(LANES.into()) as u8)
}

/// Bir deneme motorunun baglantilari yerel kapilarindan taninir. Araliklar, sistemin kendi dagittigi kapilarin (32768+)
/// altindadir: arama surerken oteki programlarin baglantilarina dokunulmaz.
pub fn lane_ports(lane: u8) -> std::ops::RangeInclusive<u16> {
    let first = 20000 + 1500 * (u16::from(lane) - 1);
    first..=first + 1499
}

/// `lane`in araligindan sirayla bir kapi secer: ayni kapi hemen yeniden kullanilirsa ag onu eski baglantiyla karistirabilir.
fn dial_from(lane: u8, to: &SocketAddr, timeout: Duration) -> io::Result<TcpStream> {
    static NEXT: AtomicU16 = AtomicU16::new(0);
    let ports = lane_ports(lane);
    let mut last = io::ErrorKind::AddrInUse.into();
    for _ in 0..20 {
        // Adim adim uzaga: Windows arka arkaya yuzlerce kapiyi baska bir ise (Hyper-V) ayirmis olabilir
        let step = u32::from(NEXT.fetch_add(1, Relaxed)) * 37 % ports.len() as u32;
        let port = ports.start() + step as u16;
        let s = socket2::Socket::new(socket2::Domain::for_address(*to), socket2::Type::STREAM, None)?;
        // Windows'ta bu secenek baskasinin kullandigi kapiya da baglanir
        s.set_reuse_address(cfg!(unix))?;
        let any = if to.is_ipv4() { IpAddr::from([0u8; 4]) } else { IpAddr::from([0u8; 16]) };
        match s.bind(&SocketAddr::new(any, port).into()).and_then(|()| s.connect_timeout(&(*to).into(), timeout)) {
            Ok(()) => return Ok(s.into()),
            Err(e) if matches!(e.kind(), io::ErrorKind::AddrInUse | io::ErrorKind::AddrNotAvailable | io::ErrorKind::PermissionDenied) => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Uygulama secilmisken de Unhush'in kendi denemeleri motordan gecmelidir. Linux'ta kural onlari bu oncelikten tanir:
/// yalniz cekirdegin icindedir, pakete yazilmaz, yetki istemez ve baska bir seyin varsayilani degildir.
pub const OWN_PRIORITY: i32 = 5;

#[cfg(target_os = "linux")]
pub fn dial(to: &SocketAddr, timeout: Duration) -> std::io::Result<TcpStream> {
    let s = socket2::Socket::new(socket2::Domain::for_address(*to), socket2::Type::STREAM, None)?;
    let priority = OWN_PRIORITY;
    unsafe {
        let (value, size) = (&raw const priority, size_of::<i32>() as libc::socklen_t);
        libc::setsockopt(std::os::fd::AsRawFd::as_raw_fd(&s), libc::SOL_SOCKET, libc::SO_PRIORITY, value.cast(), size);
    }
    s.connect_timeout(&(*to).into(), timeout)?;
    Ok(s.into())
}

#[cfg(not(target_os = "linux"))]
pub fn dial(to: &SocketAddr, timeout: Duration) -> std::io::Result<TcpStream> {
    TcpStream::connect_timeout(to, timeout)
}

fn open_tls(ip: IpAddr, host: &str, hello: Hello, timeout: Duration, via: Via) -> Option<Tls> {
    let tcp = match via {
        Via::Proxy(port) => socks(port, SocketAddr::new(ip, 443), timeout)?,
        Via::System => dial(&SocketAddr::new(ip, 443), timeout).ok()?,
        Via::Lane(lane) => dial_from(lane, &SocketAddr::new(ip, 443), timeout).ok()?,
    };
    tcp.set_read_timeout(Some(timeout)).ok()?;
    tcp.set_write_timeout(Some(timeout)).ok()?;
    tcp.set_nodelay(true).ok()?;
    let name = ServerName::try_from(host.to_owned()).ok()?;
    Some(StreamOwned::new(ClientConnection::new(tls(hello), name).ok()?, tcp))
}

/// Istegi yollar, en cok `max` bayt okur.
fn request(ip: IpAddr, host: &str, path: &str, hello: Hello, timeout: Duration, max: u64, via: Via) -> Result<Vec<u8>, Failure> {
    let s = open_tls(ip, host, hello, timeout, via).ok_or(Failure::NoConnection)?;
    exchange(s, &format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Mozilla/5.0\r\nAccept: */*\r\nConnection: close\r\n\r\n"), max)
}

fn exchange(mut s: Tls, text: &str, max: u64) -> Result<Vec<u8>, Failure> {
    // Karsi taraf yanitin bir parcasini yollayip susarsa rustls hata vermez: burada, yazarken ve okurken ayri ayri beklenirdi
    s.conn.complete_io(&mut s.sock).map_err(|e| Failure::of(&e))?;
    if s.conn.is_handshaking() {
        return Err(Failure::NoAnswer);
    }
    s.write_all(text.as_bytes()).map_err(|e| Failure::of(&e))?;
    let mut out = vec![];
    // Sunucu TLS'i duzgun kapatmayabilir: okunan yeterlidir
    let end = s.take(max).read_to_end(&mut out);
    match end {
        _ if out.starts_with(b"HTTP/") => Ok(out),
        Err(e) => Err(Failure::of(&e)),
        Ok(0) => Err(Failure::Closed),
        Ok(_) => Err(Failure::WrongAnswer),
    }
}

/// 127.0.0.1:`port` SOCKS5 kapisindan `to`
pub fn socks(port: u16, to: SocketAddr, timeout: Duration) -> Option<TcpStream> {
    let mut s = TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), timeout).ok()?;
    s.set_read_timeout(Some(timeout)).ok()?;
    s.write_all(&[5, 1, 0]).ok()?;
    let mut hi = [0; 2];
    s.read_exact(&mut hi).ok()?;
    let mut ask = vec![5, 1, 0];
    match to.ip() {
        IpAddr::V4(ip) => ask.extend([&[1][..], &ip.octets()].concat()),
        IpAddr::V6(ip) => ask.extend([&[4][..], &ip.octets()].concat()),
    }
    ask.extend(to.port().to_be_bytes());
    s.write_all(&ask).ok()?;
    let mut reply = [0; 4];
    s.read_exact(&mut reply).ok()?;
    let mut bound = vec![0; if reply[3] == 4 { 18 } else { 6 }];
    s.read_exact(&mut bound).ok()?;
    (hi == [5, 0] && reply[1] == 0).then_some(s)
}

fn opens(ip: IpAddr, host: &str, timeout: Duration, via: Via) -> Result<(), Failure> {
    thread::scope(|s| {
        let small = s.spawn(|| request(ip, host, "/", Hello::Small, timeout, 16, via));
        request(ip, host, "/", Hello::Browser, timeout, 16, via)?;
        small.join().unwrap_or(Err(Failure::Closed)).map(drop)
    })
}

/// Yanitin govdesi; yalniz 200'de.
pub fn get(ip: IpAddr, host: &str, path: &str) -> Option<Vec<u8>> {
    body(&request(ip, host, path, Hello::Small, Duration::from_secs(4), 256 << 10, Via::System).ok()?)
}

/// GitHub'daki bir dosyayi indirir. Yonlendirme yalniz GitHub'in dosya sunucularina izlenir.
/// `progress`: inen bayt; false donerse birakilir.
pub fn download(url: &str, size: u64, progress: impl Fn(u64) -> bool) -> Option<Vec<u8>> {
    let mut url = url.to_owned();
    for _ in 0..4 {
        let (host, path) = github(&url)?;
        let text = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Unhush\r\nAccept: */*\r\nConnection: close\r\n\r\n");
        let ips: Vec<IpAddr> = dns::resolve(host).into_iter().filter(|ip| ip.is_ipv4()).take(3).collect();
        let mut s = ips.iter().find_map(|ip| {
            let mut s = connect(*ip, host, Duration::from_secs(15))?;
            s.write_all(text.as_bytes()).ok()?;
            Some(s)
        })?;
        let mut out = vec![];
        let mut part = vec![0; 64 << 10];
        // Baslik icin biraz fazlasi
        while out.len() as u64 <= size + (64 << 10) {
            match s.read(&mut part) {
                Ok(0) | Err(_) => break,
                Ok(n) => out.extend_from_slice(&part[..n]),
            }
            if !progress(out.len() as u64) {
                return None;
            }
        }
        match redirect(&out) {
            Some(next) => url = next,
            None => return body(&out).filter(|b| b.len() as u64 == size),
        }
    }
    None
}

/// "https://sunucu/yol", yalniz GitHub'in sunuculari
fn github(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let ours = host == "github.com" || host.ends_with(".githubusercontent.com");
    let plain = |s: &str| s.bytes().all(|b| b.is_ascii_graphic());
    (ours && plain(host) && plain(path)).then_some((host, path))
}

fn redirect(response: &[u8]) -> Option<String> {
    let end = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = std::str::from_utf8(&response[..end]).ok()?;
    if !matches!(head.split(' ').nth(1)?, "301" | "302" | "307" | "308") {
        return None;
    }
    head.lines().find_map(|l| l.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("location")).map(|(_, v)| v.trim().to_owned()))
}

/// JSON yollar; sunucu 200 derse true.
pub fn post(ip: IpAddr, host: &str, path: &str, json: &str) -> bool {
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {host}\r\nUser-Agent: Unhush\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        json.len()
    );
    connect(ip, host, Duration::from_secs(8)).and_then(|s| exchange(s, &(head + json), 64 << 10).ok()).is_some_and(|r| body(&r).is_some())
}

fn body(response: &[u8]) -> Option<Vec<u8>> {
    let end = response.windows(4).position(|w| w == b"\r\n\r\n")?;
    let head = String::from_utf8_lossy(&response[..end]).to_lowercase();
    if head.split(' ').nth(1) != Some("200") {
        return None;
    }
    let mut rest = &response[end + 4..];
    if !head.contains("transfer-encoding: chunked") {
        return Some(rest.to_vec());
    }
    let mut out = vec![];
    loop {
        let line = rest.windows(2).position(|w| w == b"\r\n")?;
        let size = usize::from_str_radix(std::str::from_utf8(&rest[..line]).ok()?.split(';').next()?.trim(), 16).ok()?;
        if size == 0 {
            return Some(out);
        }
        out.extend(rest.get(line + 2..)?.get(..size)?);
        rest = rest.get(line + 2 + size + 2..)?;
    }
}

/// Site listesindeki adreslerin (ve `www.` hallerinin) IP'leri.
pub fn resolve_all(domains: &[String], extra: &[&str]) -> Vec<IpAddr> {
    let listed = |h: &str| domains.iter().any(|d| h == d || h.strip_suffix(d.as_str()).is_some_and(|p| p.ends_with('.')));
    let mut hosts: Vec<String> = domains.iter().flat_map(|d| [d.clone(), format!("www.{d}")]).collect();
    hosts.extend(extra.iter().filter(|h| listed(h)).map(|h| h.to_string()));
    let mut ips: Vec<IpAddr> = vec![];
    for group in hosts.chunks(24) {
        thread::scope(|s| {
            let jobs: Vec<_> = group.iter().map(|h| s.spawn(|| dns::resolve(h))).collect();
            ips.extend(jobs.into_iter().filter_map(|j| j.join().ok()).flatten());
        });
    }
    ips.sort();
    ips.dedup();
    ips
}

pub fn resolve_system(host: &str) -> Vec<IpAddr> {
    (host, 443).to_socket_addrs().map(|a| a.map(|a| a.ip()).collect()).unwrap_or_default()
}

/// Bu bilgisayarin IPv6 interneti var mi (paket gonderilmez, yalniz yol aranir)
pub fn has_ipv6() -> bool {
    UdpSocket::bind("[::]:0").and_then(|s| s.connect("[2606:4700:4700::1111]:443")).is_ok()
}

/// Bagli olunan agin izi: baska aga gecince degisir. None: ag yok.
pub fn network() -> Option<String> {
    let local = |bind: &str, to: &str| UdpSocket::bind(bind).and_then(|s| s.connect(to).and_then(|_| s.local_addr())).ok().map(|a| a.ip());
    let v4 = local("0.0.0.0:0", "1.1.1.1:443");
    // IPv6 adresinin sonu gizlilik icin surekli degisir: yalniz agin payi
    let v6 = local("[::]:0", "[2606:4700:4700::1111]:443").and_then(|ip| match ip {
        IpAddr::V6(ip) => Some(format!("{:x?}", &ip.segments()[..4])),
        IpAddr::V4(_) => None,
    });
    (v4.is_some() || v6.is_some()).then(|| format!("{v4:?} {v6:?}"))
}

/// Tarayicinin kullanacagi adresler: ilk IPv4 ve varsa ilk IPv6. Tarayici ikisini de deneyebilir, ikisi de acilmali.
pub fn used_by_browser(ips: &[IpAddr]) -> Vec<IpAddr> {
    let v6 = has_ipv6();
    ips.iter().find(|ip| ip.is_ipv4()).into_iter().chain(ips.iter().find(|ip| ip.is_ipv6() && v6)).copied().collect()
}

fn all_open(ips: &[IpAddr], host: &str, timeout: Duration, via: Via) -> Result<(), Failure> {
    let ips = used_by_browser(ips);
    if ips.is_empty() {
        return Err(Failure::NoConnection);
    }
    thread::scope(|s| {
        let jobs: Vec<_> = ips.iter().map(|ip| s.spawn(move || opens(*ip, host, timeout, via))).collect();
        jobs.into_iter().try_for_each(|j| j.join().unwrap_or(Err(Failure::Closed)))
    })
}

/// Kullanicinin tarayicisinin gorecegi sonuc.
/// `proxy`: macOS'ta calisan motorun kapisi. `dns`: adlari o kapi sifreli DNS ile cozuyor.
pub fn check(host: &str, timeout: Duration, proxy: Option<u16>, dns: bool) -> Site {
    let via = proxy.map_or(Via::System, Via::Proxy);
    let used = if proxy.is_some() && dns { dns::resolve(host) } else { resolve_system(host) };
    if all_open(&used, host, timeout, via).is_ok() {
        return Site::Open;
    }
    let right = dns::resolve(host);
    if right.is_empty() || used.iter().any(|ip| is_one_of(*ip, &right)) {
        return Site::Blocked;
    }
    if all_open(&right, host, timeout, via).is_ok() {
        Site::Dns
    } else {
        Site::Blocked
    }
}

/// Buyuk siteler her sorguda baska IP verir: ayni /16'daki (IPv6'da /32'deki) adres dogru sayilir.
fn is_one_of(ip: IpAddr, right: &[IpAddr]) -> bool {
    right.iter().any(|r| match (ip, r) {
        (IpAddr::V4(a), IpAddr::V4(b)) => a.octets()[..2] == b.octets()[..2],
        (IpAddr::V6(a), IpAddr::V6(b)) => a.octets()[..4] == b.octets()[..4],
        _ => false,
    })
}

/// TCP kurulabiliyor mu: kurulamiyorsa IP engeli vardir, paket yontemleri bunu asamaz.
pub fn reachable(ip: IpAddr, timeout: Duration) -> bool {
    TcpStream::connect_timeout(&SocketAddr::new(ip, 443), timeout).is_ok()
}

/// Engeli asma yontemini dener: DNS'e takilmamak icin dogrudan dogru IP'ye.
pub fn check_at(host: &str, ips: &[IpAddr], timeout: Duration, via: Via) -> Result<(), Failure> {
    all_open(ips, host, timeout, via)
}

/// Calisan motorun arkasindan internet hala var mi: [baglanti, ad cozme]. En cok `timeout` surer.
pub fn alive(timeout: Duration) -> [bool; 2] {
    let (tx, results) = std::sync::mpsc::channel();
    let via = crate::proto::proxy_port().map_or(Via::System, Via::Proxy);
    for (ip, host) in [([1, 1, 1, 1], "one.one.one.one"), ([8, 8, 8, 8], "dns.google")] {
        let tx = tx.clone();
        thread::spawn(move || tx.send((0, request(ip.into(), host, "/", Hello::Small, timeout, 16, via).is_ok())));
    }
    thread::spawn(move || tx.send((1, !resolve_system("one.one.one.one").is_empty())));
    let until = std::time::Instant::now() + timeout;
    let mut good = [false; 2];
    while good != [true; 2] {
        match results.recv_timeout(until.saturating_duration_since(std::time::Instant::now())) {
            Ok((what, ok)) => good[what] |= ok,
            Err(_) => break,
        }
    }
    good
}

/// Engellenmeyen iki adresle internet var mi
pub fn online() -> bool {
    let up = |ip: [u8; 4], h: &str| request(ip.into(), h, "/", Hello::Small, Duration::from_secs(5), 16, Via::System).is_ok();
    up([1, 1, 1, 1], "one.one.one.one") || up([8, 8, 8, 8], "dns.google")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_addresses_are_not_a_dns_block() {
        let right = [IpAddr::from([162, 159, 128, 233])];
        assert!(is_one_of([162, 159, 137, 232].into(), &right));
        assert!(!is_one_of([195, 175, 254, 2].into(), &right));
    }

    #[test]
    fn reads_plain_and_chunked_bodies() {
        assert_eq!(body(b"HTTP/1.1 200 OK\r\nA: b\r\n\r\nabc").unwrap(), b"abc");
        assert_eq!(body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n").unwrap(), b"abcde");
        assert!(body(b"HTTP/1.1 404 X\r\n\r\nabc").is_none());
        assert!(body(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\nff\r\nab").is_none());
    }

    #[test]
    fn downloads_stay_on_github() {
        assert_eq!(github("https://github.com/a/b?c=1"), Some(("github.com", "/a/b?c=1")));
        assert!(github("https://release-assets.githubusercontent.com/x").is_some());
        for bad in [
            "http://github.com/a",
            "https://github.com.evil.example/a",
            "https://evil.example/github.com",
            "https://xgithubusercontent.com/a",
            "https://github.com/a b",
        ] {
            assert!(github(bad).is_none(), "{bad}");
        }
        assert_eq!(redirect(b"HTTP/1.1 302 Found\r\nLocation: https://x/y\r\n\r\n").unwrap(), "https://x/y");
        assert!(redirect(b"HTTP/1.1 200 OK\r\nLocation: https://x/y\r\n\r\n").is_none());
    }

    /// Gercek internete cikar: `cargo test -p unhush-core live -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn live() {
        assert!(online());
        for h in ["discord.com", "www.roblox.com", "cdn.discordapp.com", "example.com"] {
            let ips = dns::resolve(h);
            println!("{h}: {ips:?} {:?}", check(h, Duration::from_secs(5), None, false));
            assert!(!ips.is_empty());
        }
        println!("saglayici: {:?}, ipv6: {}", crate::isp::current(), has_ipv6());
        println!("yanlis sertifika: {:?}", check_at("discord.com", &[[8, 8, 8, 8].into()], Duration::from_secs(5), Via::System));
        println!("{} ip", resolve_all(&["discord.com".into(), "roblox.com".into()], &["apis.roblox.com"]).len());
    }
}
