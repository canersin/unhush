//! Programlarin baglandigi SOCKS5 kapisi (macOS'ta sistem proxy'si, root'suz Android'de VPN tuneli).
//! TCP'yi motora verir, UDP'yi kendisi tasir, DNS sorularini sifreli yoldan yanitlar.
use libc::{poll, pollfd, POLLIN};
use std::{
    collections::{HashMap, HashSet},
    io::{self, Read, Write},
    net::{IpAddr, Ipv4Addr, Ipv6Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket},
    os::fd::AsRawFd,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        LazyLock, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use unhush_core::{
    config::{parse_ports, EngineConfig},
    dns::{self, Cache},
};

pub static SECURE_DNS: AtomicBool = AtomicBool::new(false);
/// Agin kendi DNS sunuculari (Android bildirir): sifreli DNS kapaliyken ya da ulasilamazken kullanilir.
pub static NETWORK_DNS: Mutex<Vec<IpAddr>> = Mutex::new(vec![]);
/// Discord ses portlari; bos ise kapali
static VOICE: Mutex<Vec<(u16, u16)>> = Mutex::new(vec![]);

static CACHE: LazyLock<Cache> = LazyLock::new(Cache::default);
type Names = HashMap<String, (Instant, Vec<IpAddr>)>;
static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn set_voice(config: &EngineConfig) {
    let ports = if config.voice { parse_ports(&config.udp_ports).unwrap_or_default() } else { vec![] };
    *VOICE.lock().unwrap_or_else(|e| e.into_inner()) = ports;
}

/// Ilk cagrida dinlemeye baslar.
pub fn start(port: u16, engine: u16) -> io::Result<()> {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.get().is_none() {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        thread::spawn(move || {
            for peer in listener.incoming().flatten() {
                // Is parcacigi acilamazsa yalniz bu baglanti duser
                let _ = thread::Builder::new().stack_size(256 << 10).spawn(move || serve(peer, engine));
            }
        });
        let _ = STARTED.set(());
    }
    Ok(())
}

fn resolve(host: &str) -> Vec<IpAddr> {
    let names = || NAMES.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, ips)) = names().get(host) {
        if at.elapsed() < Duration::from_secs(60) {
            return ips.clone();
        }
    }
    let ips = dns::resolve(host);
    let mut names = names();
    if names.len() > 1000 {
        names.clear();
    }
    if !ips.is_empty() {
        names.insert(host.into(), (Instant::now(), ips.clone()));
    }
    ips
}

/// SOCKS5 adres alani: tur, adres, port
fn encode(to: SocketAddr) -> Vec<u8> {
    let mut out = match to.ip() {
        IpAddr::V4(ip) => [&[1][..], &ip.octets()].concat(),
        IpAddr::V6(ip) => [&[4][..], &ip.octets()].concat(),
    };
    out.extend(to.port().to_be_bytes());
    out
}

fn serve(mut client: TcpStream, engine: u16) -> io::Result<()> {
    client.set_read_timeout(Some(Duration::from_secs(20)))?;
    client.set_nodelay(true)?;
    let mut head = [0; 2];
    client.read_exact(&mut head)?;
    if head[0] != 5 {
        return Ok(());
    }
    client.read_exact(&mut vec![0; head[1] as usize])?;
    client.write_all(&[5, 0])?;
    let mut ask = [0; 4];
    client.read_exact(&mut ask)?;
    let mut length = [0];
    let mut address = match ask[3] {
        1 => vec![0; 4],
        4 => vec![0; 16],
        3 => {
            client.read_exact(&mut length)?;
            vec![0; length[0] as usize]
        }
        _ => return Ok(()),
    };
    client.read_exact(&mut address)?;
    let mut port = [0; 2];
    client.read_exact(&mut port)?;
    let number = u16::from_be_bytes(port);
    let to = match ask[3] {
        1 => Some(IpAddr::from(<[u8; 4]>::try_from(&address[..]).unwrap_or_default())),
        4 => Some(IpAddr::from(<[u8; 16]>::try_from(&address[..]).unwrap_or_default())),
        _ => None,
    };
    match (ask[1], to) {
        (3, _) => return carry_udp(client),
        // DNS'in TCP'si: sunucu kim olursa olsun biz yanitlariz
        (1, Some(_)) if number == 53 && cfg!(not(target_os = "macos")) => {
            client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
            return dns_over_tcp(client);
        }
        (1, _) => {}
        _ => return client.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]),
    }

    let mut tries: Vec<Vec<u8>> = to.map(|ip| encode((ip, number).into())).into_iter().collect();
    if to.is_none() && SECURE_DNS.load(SeqCst) {
        let ips = std::str::from_utf8(&address).map(resolve).unwrap_or_default();
        tries.extend(ips.iter().take(4).map(|ip| encode((*ip, number).into())));
    }
    if tries.is_empty() {
        // Yerel ad ya da sifreli DNS'e ulasilamadi: adi motor cozsun
        tries.push([&[3][..], &length, &address, &port].concat());
    }
    for ask in tries {
        if let Ok(server) = dial(engine, &ask) {
            return accept(client, server);
        }
    }
    // Motor yeniden basliyor ya da yeni ag icin araniyor: engelsiz siteler bu arada kesilmesin
    if let (Some(ip), Err(_)) = (to, TcpStream::connect(("127.0.0.1", engine))) {
        if let Ok(server) = TcpStream::connect_timeout(&(ip, number).into(), Duration::from_secs(10)) {
            return accept(client, server);
        }
    }
    client.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0])
}

fn accept(mut client: TcpStream, server: TcpStream) -> io::Result<()> {
    server.set_nodelay(true)?;
    client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
    client.set_read_timeout(None)?;
    join(client, server)
}

fn dial(engine: u16, ask: &[u8]) -> io::Result<TcpStream> {
    let mut s = TcpStream::connect(("127.0.0.1", engine))?;
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    s.write_all(&[5, 1, 0])?;
    let mut hi = [0; 2];
    s.read_exact(&mut hi)?;
    s.write_all(&[&[5, 1, 0][..], ask].concat())?;
    let mut reply = [0; 4];
    s.read_exact(&mut reply)?;
    s.read_exact(&mut vec![0; if reply[3] == 4 { 18 } else { 6 }])?;
    if reply[1] != 0 {
        return Err(io::ErrorKind::ConnectionRefused.into());
    }
    s.set_read_timeout(None)?;
    Ok(s)
}

fn join(client: TcpStream, server: TcpStream) -> io::Result<()> {
    let (mut c, mut s) = (client.try_clone()?, server.try_clone()?);
    let up = thread::Builder::new().stack_size(128 << 10).spawn(move || {
        let _ = io::copy(&mut c, &mut s);
        let _ = s.shutdown(Shutdown::Write);
    })?;
    let (mut c, mut s) = (client, server);
    let _ = io::copy(&mut s, &mut c);
    let _ = c.shutdown(Shutdown::Write);
    let _ = up.join();
    Ok(())
}

fn answer(query: &[u8]) -> Vec<u8> {
    let network = |q: &[u8]| {
        let servers = NETWORK_DNS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        servers.into_iter().find_map(|ip| dns::ask_plain(&outside(ip).ok()?, ip, q))
    };
    if !SECURE_DNS.load(SeqCst) {
        if let Some(a) = network(query) {
            return a;
        }
    }
    dns::answer(&CACHE, query, network)
}

fn dns_over_tcp(mut client: TcpStream) -> io::Result<()> {
    loop {
        let mut len = [0; 2];
        client.read_exact(&mut len)?;
        let mut query = vec![0; u16::from_be_bytes(len) as usize];
        client.read_exact(&mut query)?;
        let a = answer(&query);
        client.write_all(&[&(a.len() as u16).to_be_bytes()[..], &a].concat())?;
    }
}

fn outside(to: IpAddr) -> io::Result<UdpSocket> {
    let any: IpAddr = if to.is_ipv4() { Ipv4Addr::UNSPECIFIED.into() } else { Ipv6Addr::UNSPECIFIED.into() };
    UdpSocket::bind((any, 0))
}

/// SOCKS5 UDP: her veri paketinin basinda gidecegi adres yazar. TCP baglantisi kapaninca biter.
fn carry_udp(mut control: TcpStream) -> io::Result<()> {
    let inside = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))?;
    control.write_all(&[&[5, 0, 0][..], &encode(inside.local_addr()?)].concat())?;
    let mut out: [Option<UdpSocket>; 2] = [None, None]; // IPv4, IPv6
    let mut known = HashSet::new();
    let mut client: Option<SocketAddr> = None;
    let mut buf = vec![0; 65536];
    loop {
        let fd = |s: Option<i32>| pollfd { fd: s.unwrap_or(-1), events: POLLIN, revents: 0 }; // -1 yok sayilir
        let mut fds = [
            fd(Some(control.as_raw_fd())),
            fd(Some(inside.as_raw_fd())),
            fd(out[0].as_ref().map(|s| s.as_raw_fd())),
            fd(out[1].as_ref().map(|s| s.as_raw_fd())),
        ];
        // Guvenli: dizi yerelde ve boyu dogru
        let n = unsafe { poll(fds.as_mut_ptr(), fds.len() as _, 120_000) };
        if n == 0 {
            return Ok(()); // iki dakikadir ses yok
        }
        if n < 0 {
            match io::Error::last_os_error() {
                e if e.kind() == io::ErrorKind::Interrupted => continue,
                e => return Err(e),
            }
        }
        if fds[0].revents != 0 && control.read(&mut [0; 64]).map_or(true, |n| n == 0) {
            return Ok(());
        }
        if fds[1].revents != 0 {
            let (n, from) = inside.recv_from(&mut buf)?;
            client = Some(from);
            if let Some((to, data)) = decode(&buf[..n]) {
                if to.port() == 53 {
                    let (reply, query) = (inside.try_clone()?, data.to_vec());
                    thread::Builder::new().stack_size(512 << 10).spawn(move || {
                        let a = dns::fit_udp(&query, answer(&query));
                        let _ = reply.send_to(&[&[0, 0, 0][..], &encode(to), &a].concat(), from);
                    })?;
                } else if to.port() != 443 {
                    // 443 QUIC'tir: engeli asilamaz, dusurulunce tarayici TCP'ye gecer
                    let slot = &mut out[usize::from(to.is_ipv6())];
                    if slot.is_none() {
                        *slot = outside(to.ip()).ok();
                    }
                    if let Some(s) = slot {
                        if known.insert(to) {
                            before_voice(s, to);
                        }
                        let _ = s.send_to(data, to);
                    }
                }
            }
        }
        for (i, socket) in out.iter().enumerate() {
            if let (Some(s), true, Some(client)) = (socket, fds[2 + i].revents != 0, client) {
                if let Ok((n, from)) = s.recv_from(&mut buf) {
                    let _ = inside.send_to(&[&[0, 0, 0][..], &encode(from), &buf[..n]].concat(), client);
                }
            }
        }
    }
}

/// Ses sunucusuna ilk paketten once iki bos paket: engel akisi bunlara bakarak tanir (zapret2'deki `VOICE` ile ayni).
fn before_voice(s: &UdpSocket, to: SocketAddr) {
    if VOICE.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|(a, b)| (*a..=*b).contains(&to.port())) {
        for _ in 0..2 {
            let _ = s.send_to(&[0; 16], to);
        }
    }
}

/// Parcalanmis ya da adla gelen paket desteklenmez (tunel hep IP yollar).
fn decode(packet: &[u8]) -> Option<(SocketAddr, &[u8])> {
    let (ip, rest): (IpAddr, _) = match packet.get(..4)? {
        [_, _, 0, 1] => (<[u8; 4]>::try_from(packet.get(4..8)?).ok()?.into(), &packet[8..]),
        [_, _, 0, 4] => (<[u8; 16]>::try_from(packet.get(4..20)?).ok()?.into(), &packet[20..]),
        _ => return None,
    };
    Some(((ip, u16::from_be_bytes(rest.get(..2)?.try_into().ok()?)).into(), &rest[2..]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn associate(gate: u16) -> (TcpStream, SocketAddr) {
        let mut c = TcpStream::connect(("127.0.0.1", gate)).unwrap();
        c.write_all(&[5, 1, 0]).unwrap();
        c.read_exact(&mut [0; 2]).unwrap();
        c.write_all(&[5, 3, 0, 1, 0, 0, 0, 0, 0, 0]).unwrap();
        let mut r = [0; 10];
        c.read_exact(&mut r).unwrap();
        (c, ([127, 0, 0, 1], u16::from_be_bytes([r[8], r[9]])).into())
    }

    #[test]
    fn udp_goes_both_ways_and_voice_gets_a_head_start() {
        let free = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        start(free, 1).unwrap();
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        server.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let to = server.local_addr().unwrap();
        VOICE.lock().unwrap().push((to.port(), to.port()));
        let (_control, at) = associate(free);
        let me = UdpSocket::bind("127.0.0.1:0").unwrap();
        me.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        me.send_to(&[&[0, 0, 0][..], &encode(to), b"soru"].concat(), at).unwrap();
        let mut buf = [0; 100];
        for expected in [&[0; 16][..], &[0; 16], b"soru"] {
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], expected);
            server.send_to(b"yanit", from).unwrap();
        }
        let (n, _) = me.recv_from(&mut buf).unwrap();
        assert_eq!(decode(&buf[..n]), Some((to, &b"yanit"[..])));
    }

    #[test]
    fn broken_packets_are_ignored() {
        let whole = [&[0, 0, 0][..], &encode("[::1]:443".parse().unwrap()), b"x"].concat();
        assert_eq!(decode(&whole).unwrap().1, b"x");
        for cut in 0..21 {
            assert!(decode(&whole[..cut]).is_none());
        }
        assert!(decode(&[0, 0, 1, 1, 1, 1, 1, 1, 0, 1]).is_none());
    }
}
