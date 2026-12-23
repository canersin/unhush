//! macOS: programlarin baglandigi SOCKS kapisi. Site adini sifreli DNS ile cozer, baglantiyi motora (tpws) IP ile verir.
//! Boylece sistemin DNS ayarina dokunmadan yanlis adres sorunu asilir.
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        LazyLock, Mutex, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use unhush_core::dns;

pub static SECURE_DNS: AtomicBool = AtomicBool::new(false);

type Names = HashMap<String, (Instant, Vec<IpAddr>)>;
static NAMES: LazyLock<Mutex<Names>> = LazyLock::new(Mutex::default);

/// Ilk cagrida dinlemeye baslar.
pub fn start(port: u16, engine: u16) -> io::Result<()> {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.get().is_none() {
        let listener = TcpListener::bind(("127.0.0.1", port))?;
        thread::spawn(move || {
            for peer in listener.incoming().flatten() {
                thread::spawn(move || serve(peer, engine));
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
    let raw = [&ask[..], if ask[3] == 3 { &length[..] } else { &[] }, &address, &port].concat();

    let mut tries = vec![];
    if ask[3] == 3 && ask[1] == 1 && SECURE_DNS.load(SeqCst) {
        let ips = std::str::from_utf8(&address).map(resolve).unwrap_or_default();
        tries.extend(ips.iter().take(4).map(|ip| match ip {
            IpAddr::V4(ip) => [&[5, 1, 0, 1][..], &ip.octets(), &port].concat(),
            IpAddr::V6(ip) => [&[5, 1, 0, 4][..], &ip.octets(), &port].concat(),
        }));
    }
    if tries.is_empty() {
        tries.push(raw); // yerel ad ya da sifreli DNS'e ulasilamadi: adi motor cozsun
    }
    for ask in tries {
        if let Ok(server) = dial(engine, &ask) {
            client.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])?;
            client.set_read_timeout(None)?;
            return join(client, server);
        }
    }
    client.write_all(&[5, 4, 0, 1, 0, 0, 0, 0, 0, 0])
}

fn dial(engine: u16, ask: &[u8]) -> io::Result<TcpStream> {
    let mut s = TcpStream::connect(("127.0.0.1", engine))?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(15)))?;
    s.write_all(&[5, 1, 0])?;
    let mut hi = [0; 2];
    s.read_exact(&mut hi)?;
    s.write_all(ask)?;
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
    let up = thread::spawn(move || {
        let _ = io::copy(&mut c, &mut s);
        let _ = s.shutdown(Shutdown::Write);
    });
    let (mut c, mut s) = (client, server);
    let _ = io::copy(&mut s, &mut c);
    let _ = c.shutdown(Shutdown::Write);
    let _ = up.join();
    Ok(())
}
