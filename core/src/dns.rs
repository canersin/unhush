//! Sifreli DNS (DoH). Cloudflare'e, olmazsa Google'a IP ile baglanir: engelli DNS'e hic sorulmaz.
use crate::net::{self, Tls};
use std::{
    collections::HashMap,
    io::{BufRead, BufReader, Read, Write},
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

const SERVERS: [([u8; 4], &str); 2] = [([1, 1, 1, 1], "one.one.one.one"), ([8, 8, 8, 8], "dns.google")];
const TIMEOUT: Duration = Duration::from_secs(4);

const A: u16 = 1;
const TXT: u16 = 16;
const AAAA: u16 = 28;

/// Bosta duran baglantilar: her soru icin yeniden TLS kurulmaz.
static IDLE: [Mutex<Vec<(Instant, Tls)>>; 2] = [const { Mutex::new(vec![]) }; 2];

/// Ham bir DNS sorusunu sifreli yoldan yanitlar. None: hicbir sunucuya ulasilamadi. Sunucu "su an yanitlayamiyorum"
/// derse otekine sorulur.
pub fn ask(query: &[u8]) -> Option<Vec<u8>> {
    let mut q = query.to_vec();
    q.get_mut(..2)?.fill(0); // kimlik sunucuya gitmesin; yanita geri konur
    let mut answer = first_good((0..SERVERS.len()).filter_map(|i| post(i, &q)))?;
    answer[..2].copy_from_slice(&query[..2]);
    Some(answer)
}

/// Gercek yanit veren ilk sunucu; hepsi bozuksa sonuncunun dedigi
fn first_good(answers: impl Iterator<Item = Vec<u8>>) -> Option<Vec<u8>> {
    let mut last = None;
    for a in answers.filter(|a| a.len() >= 12) {
        if !is_failure(&a) {
            return Some(a);
        }
        last = Some(a);
    }
    last
}

/// SERVFAIL ya da REFUSED: ad hakkinda bir sey soylemez, gecicidir
fn is_failure(answer: &[u8]) -> bool {
    answer.get(3).is_some_and(|f| matches!(f & 15, 2 | 5))
}

fn post(server: usize, query: &[u8]) -> Option<Vec<u8>> {
    let (ip, host) = SERVERS[server];
    let idle = || IDLE[server].lock().unwrap_or_else(|e| e.into_inner());
    // Bekleyen baglanti sunucuca kapatilmis olabilir: o zaman yenisiyle bir kez daha
    let waiting = idle().pop().filter(|(since, _)| since.elapsed() < Duration::from_secs(20)).map(|(_, c)| c);
    let (answer, connection) = waiting.and_then(|c| exchange(c, host, query)).or_else(|| exchange(net::connect(ip.into(), host, TIMEOUT)?, host, query))?;
    if let (Some(c), mut idle) = (connection, idle()) {
        if idle.len() < 8 {
            idle.push((Instant::now(), c));
        }
    }
    Some(answer)
}

/// Bir soru, bir yanit. Baglanti acik kaldiysa geri verilir.
fn exchange(mut c: Tls, host: &str, query: &[u8]) -> Option<(Vec<u8>, Option<Tls>)> {
    let head = format!(
        "POST /dns-query HTTP/1.1\r\nHost: {host}\r\nAccept: application/dns-message\r\nContent-Type: application/dns-message\r\nContent-Length: {}\r\n\r\n",
        query.len()
    );
    c.write_all(&[head.as_bytes(), query].concat()).ok()?;
    let mut r = BufReader::new(&mut c).take(64 << 10);
    let (mut line, mut length, mut keep) = (String::new(), None, true);
    r.read_line(&mut line).ok()?;
    if line.split(' ').nth(1) != Some("200") {
        return None;
    }
    loop {
        line.clear();
        r.read_line(&mut line).ok()?;
        let l = line.trim().to_lowercase();
        match l.split_once(':') {
            Some(("content-length", v)) => length = v.trim().parse::<usize>().ok(),
            Some(("connection", v)) => keep = v.trim() != "close",
            Some(_) => {}
            None if l.is_empty() => break,
            None => return None,
        }
    }
    let mut body = vec![0; length.filter(|n| *n <= 60 << 10)?];
    r.read_exact(&mut body).ok()?;
    drop(r);
    Some((body, keep.then_some(c)))
}

pub fn resolve(host: &str) -> Vec<IpAddr> {
    let (v4, v6) = std::thread::scope(|s| {
        let v6 = s.spawn(|| records(host, AAAA));
        (records(host, A), v6.join().unwrap_or_default())
    });
    let ip4 = v4.into_iter().filter_map(|d| <[u8; 4]>::try_from(d).ok()).map(IpAddr::from);
    ip4.chain(v6.into_iter().filter_map(|d| <[u8; 16]>::try_from(d).ok()).map(IpAddr::from)).collect()
}

pub fn txt(name: &str) -> Option<String> {
    let data = records(name, TXT).into_iter().next()?;
    let len = *data.first()? as usize;
    Some(String::from_utf8_lossy(data.get(1..1 + len)?).into_owned())
}

fn records(name: &str, kind: u16) -> Vec<Vec<u8>> {
    question(name, kind).and_then(|q| ask(&q)).map(|a| parse(&a, kind)).unwrap_or_default()
}

fn question(name: &str, kind: u16) -> Option<Vec<u8>> {
    let mut q = vec![0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        q.push(u8::try_from(label.len()).ok().filter(|n| (1..64).contains(n))?);
        q.extend(label.as_bytes());
    }
    q.push(0);
    q.extend(kind.to_be_bytes());
    q.extend([0, 1]);
    Some(q)
}

/// Adin bittigi yer
fn skip_name(m: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match *m.get(at)? {
            0 => return Some(at + 1),
            n if n >= 0xc0 => return Some(at + 2),
            n => at += 1 + n as usize,
        }
    }
}

fn u16_at(m: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(m.get(at..at + 2)?.try_into().ok()?))
}

/// Yanittaki `kind` turu kayitlarin verisi; bozuk yanitta okunabilenler.
fn parse(m: &[u8], kind: u16) -> Vec<Vec<u8>> {
    let mut out = vec![];
    let _ = (|| {
        let mut at = 12;
        for _ in 0..u16_at(m, 4)? {
            at = skip_name(m, at)? + 4;
        }
        for _ in 0..u16_at(m, 6)? {
            at = skip_name(m, at)?;
            let len = u16_at(m, at + 8)? as usize;
            let data = m.get(at + 10..at + 10 + len)?;
            if u16_at(m, at)? == kind {
                out.push(data.to_vec());
            }
            at += 10 + len;
        }
        Some(())
    })();
    out
}

/// Ad yok (NXDOMAIN): yerel agdaki bir cihazin adi olabilir.
fn is_missing(answer: &[u8]) -> bool {
    answer.get(3).is_some_and(|f| f & 15 == 3)
}

type Answers = HashMap<Vec<u8>, (Instant, Vec<u8>)>;

/// Bir programin DNS sorusunu yanitlar: once onbellek, sonra sifreli DNS.
/// Ulasilamazsa ya da ad yalniz yerel agda biliniyorsa `network` (agin kendi sunucusu) denenir.
pub fn answer(cache: &Cache, query: &[u8], network: impl Fn(&[u8]) -> Option<Vec<u8>>) -> Vec<u8> {
    if query.len() < 12 {
        return vec![];
    }
    if let Some(a) = cache.get(query) {
        return a;
    }
    let a = match ask(query) {
        Some(a) if !is_missing(&a) => a,
        missing => match network(query).filter(|a| missing.is_none() || !is_missing(a)).or(missing) {
            Some(a) => a,
            None => return failed(query),
        },
    };
    if !is_failure(&a) {
        cache.put(query, &a);
    }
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
pub fn fit_udp(query: &[u8], answer: Vec<u8>) -> Vec<u8> {
    let extended = query.get(10..12).is_some_and(|n| n != [0, 0]); // EDNS
    if answer.len() <= if extended { 1232 } else { 512 } {
        return answer;
    }
    let mut a = query.to_vec();
    a[2] = answer[2] | 2;
    a[3] = answer[3];
    a
}

/// `socket` ile sunucuya duz (sifresiz) sorar.
pub fn ask_plain(socket: &std::net::UdpSocket, server: IpAddr, query: &[u8]) -> Option<Vec<u8>> {
    socket.connect((server, 53)).ok()?;
    socket.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    socket.send(query).ok()?;
    let mut buf = [0; 4096];
    let n = socket.recv(&mut buf).ok()?;
    (n >= 12 && buf[..2] == query[..2]).then(|| buf[..n].to_vec())
}

/// Kisa omurlu onbellek: ayni ad ust uste sorulunca yeniden sorulmaz.
#[derive(Default)]
pub struct Cache(Mutex<Answers>);

impl Cache {
    const LIFE: Duration = Duration::from_secs(60);
    const MAX: usize = 2000;

    pub fn get(&self, query: &[u8]) -> Option<Vec<u8>> {
        let map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let (at, answer) = map.get(query.get(2..)?)?;
        (at.elapsed() < Self::LIFE).then(|| [&query[..2], &answer[2..]].concat())
    }

    pub fn put(&self, query: &[u8], answer: &[u8]) {
        let mut map = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if map.len() >= Self::MAX {
            map.retain(|_, (at, _)| at.elapsed() < Self::LIFE);
        }
        if query.len() > 2 && answer.len() > 2 && map.len() < Self::MAX {
            map.insert(query[2..].to_vec(), (Instant::now(), answer.to_vec()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_messages_and_survives_broken_ones() {
        let q = question("www.discord.com", A).unwrap();
        // Yanit: soru + CNAME + A
        let mut m = q.clone();
        m[7] = 2;
        m.extend(b"\xc0\x0c\x00\x05\x00\x01\x00\x00\x00\x3c\x00\x02\xc0\x10");
        m.extend(b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x00\x3c\x00\x04\x01\x02\x03\x04");
        assert_eq!(parse(&m, A), [[1, 2, 3, 4]]);
        for cut in 0..m.len() {
            parse(&m[..cut], A);
        }
        assert!(question("a..b", A).is_none());
    }

    #[test]
    fn long_answers_ask_for_tcp_and_failures_are_marked() {
        let q = [7, 7, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 1];
        let short = fit_udp(&q, vec![0x80; 600]);
        assert_eq!((short.len(), short[2] & 2, short[..2].to_vec()), (q.len(), 2, vec![7, 7]));
        assert_eq!(fit_udp(&q, vec![1; 512]).len(), 512);
        let f = failed(&q);
        assert_eq!((f[2] & 0x80, f[3] & 15), (0x80, 2));
        assert!(answer(&Cache::default(), &[1, 2, 3], |_| None).is_empty());
    }

    #[test]
    fn a_server_that_cannot_answer_is_skipped() {
        let with = |code: u8| vec![0, 0, 0x81, 0x80 | code, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(first_good([with(2), with(0)].into_iter()), Some(with(0)));
        assert_eq!(first_good([with(3), with(0)].into_iter()), Some(with(3)), "olmayan ad gercek bir yanittir");
        assert_eq!(first_good([vec![1], with(5)].into_iter()), Some(with(5)));
        assert_eq!(first_good(std::iter::empty()), None);
    }

    #[test]
    fn cache_answers_with_the_new_id() {
        let c = Cache::default();
        c.put(b"\x00\x01soru", b"\x00\x01yanit");
        assert_eq!(c.get(b"\x07\x07soru").as_deref(), Some(&b"\x07\x07yanit"[..]));
        assert!(c.get(b"\x07\x07baska").is_none() && c.get(b"x").is_none());
    }
}
