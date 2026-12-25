//! Konsol ve televizyonlar icin HTTP proxy'si. Baglantilari bu bilgisayar actigi icin motor onlari da duzeltir.
//! Ev agina aciktir: yalniz yerel adreslerden baglanani dinler ve yalniz internetteki adreslere baglanir. Bu bilgisayarin
//! ve agdaki oteki cihazlarin kapilari buradan acilamaz.
use socket2::{SockRef, TcpKeepalive};
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, LazyLock, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};
use unhush_core::{console::PORT, dns, net, proto::proxy_port};

pub static SECURE_DNS: AtomicBool = AtomicBool::new(false);

const MAX_OPEN: usize = 300;
const MAX_HEAD: usize = 32 << 10;
const SEEN: Duration = Duration::from_secs(120);

pub struct Console {
    shared: Arc<Shared>,
    at: SocketAddr,
}

#[derive(Default)]
struct Shared {
    closed: AtomicBool,
    open: Mutex<Open>,
}

#[derive(Default)]
struct Open {
    next: u64,
    /// Kapatilinca kesilecek baglantilar
    streams: HashMap<u64, TcpStream>,
    seen: HashMap<IpAddr, Instant>,
}

impl Shared {
    fn open(&self) -> MutexGuard<'_, Open> {
        self.open.lock().unwrap_or_else(|e| e.into_inner())
    }
}

type Allowed = fn(IpAddr) -> bool;

impl Console {
    pub fn open() -> io::Result<Self> {
        let c = Self::listen((Ipv4Addr::UNSPECIFIED, PORT).into(), on_internet)?;
        #[cfg(windows)]
        firewall(true);
        Ok(c)
    }

    fn listen(at: SocketAddr, allowed: Allowed) -> io::Result<Self> {
        let listener = TcpListener::bind(at)?;
        let at = SocketAddr::from(([127, 0, 0, 1], listener.local_addr()?.port()));
        let shared = Arc::new(Shared::default());
        let mine = shared.clone();
        thread::spawn(move || {
            for peer in listener.incoming() {
                if mine.closed.load(SeqCst) {
                    break;
                }
                match peer {
                    Ok(peer) => admit(peer, &mine, allowed),
                    Err(_) => thread::sleep(Duration::from_millis(100)), // tanimlayici kalmamis olabilir
                }
            }
        });
        Ok(Self { shared, at })
    }

    /// Su an ya da az once kullanan cihazlar
    pub fn seen(&self) -> Vec<String> {
        let mut open = self.shared.open();
        let live: Vec<_> = open.streams.values().filter_map(|s| s.peer_addr().ok()).map(|a| a.ip()).collect();
        open.seen.extend(live.into_iter().map(|ip| (ip, Instant::now())));
        open.seen.retain(|_, at| at.elapsed() < SEEN);
        let mut all: Vec<_> = open.seen.keys().filter(|ip| !ip.is_loopback()).map(|ip| ip.to_string()).collect();
        all.sort();
        all
    }
}

impl Drop for Console {
    fn drop(&mut self) {
        self.shared.closed.store(true, SeqCst);
        let _ = TcpStream::connect_timeout(&self.at, Duration::from_secs(1)); // dinleyen uyansin
        self.shared.open().streams.values().for_each(|s| drop(s.shutdown(Shutdown::Both)));
        #[cfg(windows)]
        firewall(false);
    }
}

fn admit(peer: TcpStream, shared: &Arc<Shared>, allowed: Allowed) {
    let Ok(from) = peer.peer_addr().map(|a| a.ip()) else { return };
    let Ok(copy) = peer.try_clone() else { return };
    if !at_home(from) {
        return;
    }
    let id = {
        let mut open = shared.open();
        if open.streams.len() >= MAX_OPEN {
            return;
        }
        open.next += 1;
        let id = open.next;
        open.streams.insert(id, copy);
        open.seen.insert(from, Instant::now());
        id
    };
    let mine = shared.clone();
    let started = thread::Builder::new().stack_size(512 << 10).spawn(move || {
        let _ = serve(peer, allowed);
        mine.open().streams.remove(&id);
    });
    if started.is_err() {
        shared.open().streams.remove(&id);
    }
}

fn at_home(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local() || ip.is_loopback(),
        IpAddr::V6(_) => false,
    }
}

/// Yerel, ozel ya da ayrilmis olmayan adres
fn on_internet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => {
            let [a, b, ..] = ip.octets();
            let shared = a == 100 && (64..128).contains(&b);
            !(ip.is_private() || ip.is_loopback() || ip.is_link_local() || a == 0 || a >= 224 || shared)
        }
        // 2000::/3; icinde IPv4 adresi tasiyan 2002::/16 ve 2001:0::/32 haric
        IpAddr::V6(ip) => {
            let s = ip.segments();
            s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && s[..2] != [0x2001, 0]
        }
    }
}

/// Istegin nereye gidecegi ve oraya once ne yazilacagi. `tunnel`: CONNECT
#[derive(Debug, PartialEq)]
struct Ask {
    host: String,
    port: u16,
    tunnel: bool,
    head: Vec<u8>,
}

fn authority(text: &str, default: Option<u16>) -> Option<(String, u16)> {
    let (host, port) = match text.strip_prefix('[') {
        Some(v6) => {
            let (host, rest) = v6.split_once(']')?;
            (host, rest.strip_prefix(':'))
        }
        None => text.split_once(':').map_or((text, None), |(h, p)| (h, Some(p))),
    };
    let port = port.map_or(default, |p| p.parse().ok()).filter(|p| *p > 0)?;
    (!host.is_empty() && host.len() < 254).then(|| (host.to_owned(), port))
}

/// Sunucuya yalniz bu cihazla aramizdaki basliklar gitmez. Baglanti her istekte yenilenir: sonraki istek baska bir siteye olabilir.
fn parse(head: &str) -> Option<Ask> {
    let mut lines = head.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, target, version) = (first.next()?, first.next()?, first.next()?);
    if first.next().is_some() || !version.starts_with("HTTP/1.") {
        return None;
    }
    if method == "CONNECT" {
        let (host, port) = authority(target, None)?;
        return Some(Ask { host, port, tunnel: true, head: vec![] });
    }
    let scheme = target.get(..7).filter(|s| s.eq_ignore_ascii_case("http://"))?;
    let rest = &target[scheme.len()..];
    let (site, path) = rest.split_at(rest.find(['/', '?']).unwrap_or(rest.len()));
    let (host, port) = authority(site, Some(80))?;
    let slash = if path.starts_with('/') { "" } else { "/" };
    let mut out = format!("{method} {slash}{path} {version}\r\n");
    for line in lines.filter(|l| !l.is_empty()) {
        let name = line.split(':').next()?.to_ascii_lowercase();
        if !["connection", "keep-alive", "proxy-connection", "proxy-authorization"].contains(&name.as_str()) {
            out += line;
            out += "\r\n";
        }
    }
    out += "Connection: close\r\n\r\n";
    Some(Ask { host, port, tunnel: false, head: out.into_bytes() })
}

/// Istegin basligi ve ardindan gelmis olan baytlar
fn read_head(client: &mut TcpStream) -> io::Result<(Vec<u8>, Vec<u8>)> {
    let until = Instant::now() + Duration::from_secs(20);
    let mut got = vec![];
    let mut buf = [0; 4096];
    loop {
        if let Some(end) = got.windows(4).position(|w| w == b"\r\n\r\n") {
            let rest = got.split_off(end + 4);
            return Ok((got, rest));
        }
        let left = until.saturating_duration_since(Instant::now());
        if got.len() > MAX_HEAD || left.is_zero() {
            return Err(io::ErrorKind::InvalidData.into());
        }
        client.set_read_timeout(Some(left))?;
        match client.read(&mut buf)? {
            0 => return Err(io::ErrorKind::UnexpectedEof.into()),
            n => got.extend(&buf[..n]),
        }
    }
}

fn refuse(client: &mut TcpStream, status: &str) -> io::Result<()> {
    let body = "Unhush: this address is a proxy. Enter it in your console's or TV's proxy settings.\n";
    // Tek yazista: parca parca giderse cihaz yarim yanit gorur
    let all = format!("HTTP/1.1 {status}\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    client.write_all(all.as_bytes())?;
    client.shutdown(Shutdown::Write)
}

fn serve(mut client: TcpStream, allowed: Allowed) -> io::Result<()> {
    client.set_nodelay(true)?;
    // Fisi cekilen cihazin baglantilari sonsuza dek acik kalmasin
    let alive = TcpKeepalive::new().with_time(Duration::from_secs(60)).with_interval(Duration::from_secs(20));
    SockRef::from(&client).set_tcp_keepalive(&alive)?;
    let (head, early) = read_head(&mut client)?;
    let Some(ask) = std::str::from_utf8(&head).ok().and_then(parse) else { return refuse(&mut client, "400 Bad Request") };
    // 25: PC'den istenmeyen posta yollanmasin
    let ips: Vec<IpAddr> = if ask.port == 25 { vec![] } else { resolve(&ask.host).into_iter().filter(|ip| allowed(*ip)).collect() };
    if ips.is_empty() {
        return refuse(&mut client, "403 Forbidden");
    }
    let Some(mut server) = ips.iter().take(4).find_map(|ip| dial((*ip, ask.port).into())) else {
        return refuse(&mut client, "502 Bad Gateway");
    };
    server.set_nodelay(true)?;
    SockRef::from(&server).set_tcp_keepalive(&alive)?;
    client.set_read_timeout(None)?;
    if ask.tunnel {
        client.write_all(b"HTTP/1.1 200 Connection established\r\n\r\n")?;
    }
    server.write_all(&[ask.head, early].concat())?;
    join(client, server)
}

/// Motor aciksa (macOS'ta) onun kapisindan, degilse dogrudan. Oteki sistemlerde motor baglantiyi kendisi yakalar.
fn dial(to: SocketAddr) -> Option<TcpStream> {
    let wait = Duration::from_secs(8);
    let s = proxy_port().and_then(|gate| net::socks(gate, to, wait)).or_else(|| net::dial(&to, wait).ok())?;
    s.set_read_timeout(None).ok()?;
    // Adres bu bilgisayarin kendisi cikti: kapilari disariya kapali olabilir
    let own = s.peer_addr().ok()?.ip() == s.local_addr().ok()?.ip() && !to.ip().is_loopback();
    (!own).then_some(s)
}

fn resolve(host: &str) -> Vec<IpAddr> {
    type Names = HashMap<String, (Instant, Vec<IpAddr>)>;
    static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);
    if let Ok(ip) = host.parse() {
        return vec![ip];
    }
    let secure = SECURE_DNS.load(SeqCst);
    let key = format!("{secure} {}", host.to_ascii_lowercase());
    let names = || NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, ips)) = names().get(&key) {
        if at.elapsed() < Duration::from_secs(60) {
            return ips.clone();
        }
    }
    let mut ips = if secure { dns::resolve(host) } else { vec![] };
    if ips.is_empty() {
        ips = net::resolve_system(host);
    }
    ips.sort_by_key(|ip| ip.is_ipv6());
    let mut names = names();
    if names.len() > 1000 {
        names.clear();
    }
    if !ips.is_empty() {
        names.insert(key, (Instant::now(), ips.clone()));
    }
    ips
}

fn join(client: TcpStream, server: TcpStream) -> io::Result<()> {
    let (mut c, mut s) = (client.try_clone()?, server.try_clone()?);
    let up = thread::Builder::new().stack_size(128 << 10).spawn(move || {
        // Yarim kapanma aktarilir; hata varsa oteki yon de bekletilmez
        let end = if io::copy(&mut c, &mut s).is_ok() { Shutdown::Write } else { Shutdown::Both };
        let _ = s.shutdown(end);
    })?;
    let (mut c, mut s) = (client, server);
    let end = if io::copy(&mut s, &mut c).is_ok() { Shutdown::Write } else { Shutdown::Both };
    let _ = c.shutdown(end);
    let _ = up.join();
    Ok(())
}

/// Windows servisler icin izin sormaz, gelen baglantiyi sessizce keser. Kural yalniz ayni agdan ve yalniz bu programadir.
#[cfg(windows)]
pub fn firewall(on: bool) {
    use std::process::Command;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let netsh = std::path::PathBuf::from(root).join(r"System32\netsh.exe");
    let run = |args: &[&str]| {
        let mut c = Command::new(&netsh);
        crate::platform::before_spawn(&mut c);
        let _ = c.args(["advfirewall", "firewall"]).args(args).output();
    };
    run(&["delete", "rule", "name=Unhush console"]);
    if let (true, Ok(exe)) = (on, std::env::current_exe()) {
        let (program, port) = (format!("program={}", exe.display()), format!("localport={PORT}"));
        run(&["add", "rule", "name=Unhush console", "dir=in", "action=allow", "protocol=TCP", &port, "remoteip=localsubnet", "profile=any", &program]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console(allowed: Allowed) -> Console {
        Console::listen(([127, 0, 0, 1], 0).into(), allowed).unwrap()
    }

    fn talk(c: &Console, text: &str) -> TcpStream {
        let mut s = TcpStream::connect(c.at).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        s.write_all(text.as_bytes()).unwrap();
        s
    }

    fn all(mut s: TcpStream) -> String {
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        out
    }

    #[test]
    fn requests_are_understood_and_cleaned() {
        let a = parse(
            "GET http://a.com:81/x?y=http://z HTTP/1.1\r\nHost: a.com:81\r\nProxy-Connection: keep-alive\r\nConnection: keep-alive\r\nRange: bytes=0-\r\n\r\n",
        )
        .unwrap();
        assert_eq!((a.host.as_str(), a.port, a.tunnel), ("a.com", 81, false));
        assert_eq!(String::from_utf8(a.head).unwrap(), "GET /x?y=http://z HTTP/1.1\r\nHost: a.com:81\r\nRange: bytes=0-\r\nConnection: close\r\n\r\n");
        assert!(parse("GET HTTP://a.com?q HTTP/1.1\r\n\r\n").unwrap().head.starts_with(b"GET /?q HTTP/1.1\r\n"));
        let a = parse("CONNECT [2001:db8::1]:443 HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
        assert_eq!((a.host.as_str(), a.port, a.tunnel), ("2001:db8::1", 443, true));
        for bad in [
            "",
            "GET / HTTP/1.1",
            "CONNECT a.com HTTP/1.1",
            "CONNECT a.com:0 HTTP/1.1",
            "CONNECT :443 HTTP/1.1",
            "GET http:// HTTP/1.1",
            "GET ftp://a/ HTTP/1.1",
            "GET çççç HTTP/1.1",
            "CONNECT a:443 HTTP/2 x",
        ] {
            assert_eq!(parse(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_the_internet_is_reachable() {
        for no in [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "172.20.0.1",
            "169.254.1.1",
            "100.64.0.1",
            "0.0.0.0",
            "224.0.0.1",
            "255.255.255.255",
            "::1",
            "::ffff:127.0.0.1",
            "fe80::1",
            "fd00::1",
            "2002:7f00:1::",
            "2001:0:1::",
            "::",
        ] {
            assert!(!on_internet(no.parse().unwrap()), "{no}");
        }
        for yes in ["1.1.1.1", "100.128.0.1", "172.32.0.1", "2606:4700::1111"] {
            assert!(on_internet(yes.parse().unwrap()), "{yes}");
        }
        assert!(at_home("192.168.1.5".parse().unwrap()) && !at_home("8.8.8.8".parse().unwrap()));

        let secret = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = secret.local_addr().unwrap().port();
        let c = console(on_internet);
        for host in ["127.0.0.1", "localhost"] {
            assert!(all(talk(&c, &format!("CONNECT {host}:{port} HTTP/1.1\r\n\r\n"))).starts_with("HTTP/1.1 403"));
            assert!(all(talk(&c, &format!("GET http://{host}:{port}/ HTTP/1.1\r\n\r\n"))).starts_with("HTTP/1.1 403"));
        }
        assert!(all(talk(&c, "GET / HTTP/1.1\r\n\r\n")).starts_with("HTTP/1.1 400"));
    }

    #[test]
    fn carries_both_ways_and_closing_cuts_everything() {
        let site = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = site.local_addr().unwrap().port();
        thread::spawn(move || {
            for mut s in site.incoming().flatten() {
                thread::spawn(move || {
                    let mut buf = [0; 1000];
                    while let Ok(n @ 1..) = s.read(&mut buf) {
                        s.write_all(&buf[..n]).unwrap();
                    }
                });
            }
        });
        let c = console(|_| true);
        // Yanit beklenmeden yollanan baytlar da gider
        let s = talk(&c, &format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\nerken"));
        s.shutdown(Shutdown::Write).unwrap();
        assert!(all(s).ends_with("\r\n\r\nerken"));
        let s = talk(&c, &format!("POST http://127.0.0.1:{port}/a HTTP/1.1\r\nContent-Length: 2\r\n\r\nok"));
        s.shutdown(Shutdown::Write).unwrap();
        assert_eq!(all(s), "POST /a HTTP/1.1\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok");

        let mut s = talk(&c, &format!("CONNECT 127.0.0.1:{port} HTTP/1.1\r\n\r\n"));
        let mut buf = [0; 100];
        assert!(s.read(&mut buf).unwrap() > 0);
        assert!(c.seen().is_empty()); // bu bilgisayarin kendisi cihaz sayilmaz
        let at = c.at;
        drop(c);
        assert_eq!(s.read(&mut buf).unwrap_or(0), 0);
        thread::sleep(Duration::from_millis(200));
        assert!(TcpStream::connect(at).is_err());
    }
}
