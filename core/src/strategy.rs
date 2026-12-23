//! Hazir stratejiler. Servis yalniz buradaki parametreleri calistirir; disaridan parametre metni almaz.
//! `unhush-service check` hepsini motorun kendisine dogrulatir.
use std::sync::{
    atomic::{AtomicU8, Ordering::Relaxed},
    LazyLock,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Engine {
    /// zapret2 v1.0.9 (nfqws2/winws2): Linux, Windows, root'lu Android
    Zapret2,
    /// zapret v72.13: macOS, cunku zapret2 macOS'u desteklemez
    Tpws,
    /// ByeDPI: root'suz Android (VpnService)
    ByeDpi,
}

static ENGINE: AtomicU8 = AtomicU8::new(if cfg!(target_os = "macos") { Engine::Tpws } else { Engine::Zapret2 } as u8);

pub fn engine() -> Engine {
    [Engine::Zapret2, Engine::Tpws, Engine::ByeDpi][ENGINE.load(Relaxed) as usize]
}

/// Yalniz Android'de, program baslarken ve mod degisince cagrilir.
pub fn set_engine(e: Engine) {
    ENGINE.store(e as u8, Relaxed);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Family {
    /// Ters sira
    Disorder,
    /// TLS kaydini bolme
    Record,
    /// Sirasi disinda bayt
    Oob,
    /// Duz bolme
    Split,
    /// Sahte paket
    Fake,
    /// Sahte site adi
    FakeHost,
    /// SYN'e veri koyma
    Syn,
    /// Derin aramanin birlesimleri
    Mix,
}

#[derive(Clone, Copy)]
pub struct Strategy {
    pub id: &'static str,
    pub family: Family,
    pub params: &'static str,
    /// SYN'de, yani site adi bilinmeden baslar: site listesiyle degil IP listesiyle calisir.
    pub needs_ips: bool,
}

impl Strategy {
    /// Motora verilecek kelimeler. IPv6'nin omur alani ayri ad tasir: IPv4 icin yazilan deger ona da uygulanir.
    pub fn arguments(&self) -> impl Iterator<Item = String> {
        let both = |part: &str| match part.strip_prefix("ip_") {
            Some(rest) if rest.starts_with("ttl=") || rest.starts_with("autottl=") => format!("{part}:ip6_{rest}"),
            _ => part.to_owned(),
        };
        self.params.split(' ').map(move |word| word.split(':').map(both).collect::<Vec<_>>().join(":"))
    }

    /// Ailesindeki sirasi (1'den) ve ailenin buyuklugu; adlandirma icin.
    pub fn ordinal(&self) -> (usize, usize) {
        let same = || all().iter().filter(|s| s.family == self.family);
        (same().position(|s| s.id == self.id).unwrap_or(0) + 1, same().count())
    }
}

pub fn find(id: &str) -> Option<&'static Strategy> {
    all().iter().find(|s| s.id == id)
}

/// Hizli liste. Sira onemli: arama bastan baslar.
pub fn quick() -> &'static [Strategy] {
    match engine() {
        Engine::Zapret2 => ZAPRET2,
        Engine::Tpws => TPWS,
        Engine::ByeDpi => BYEDPI,
    }
}

/// Hizli liste ve arkasindan derin aramaninkiler.
pub fn all() -> &'static [Strategy] {
    fn table(quick: &[Strategy], deep: Vec<(Family, bool, String)>) -> Vec<Strategy> {
        let deep = deep.into_iter().enumerate().map(|(i, (family, needs_ips, params))| {
            // Tablo bir kez kurulur ve program boyunca yasar
            Strategy { id: format!("deep-{}", i + 1).leak(), family, params: params.leak(), needs_ips }
        });
        quick.iter().copied().chain(deep).collect()
    }
    static TABLES: [LazyLock<Vec<Strategy>>; 3] =
        [LazyLock::new(|| table(ZAPRET2, deep_zapret2())), LazyLock::new(|| table(TPWS, deep_tpws())), LazyLock::new(|| table(BYEDPI, deep_byedpi()))];
    &TABLES[engine() as usize]
}

/// zapret2'nin kendi test aracinin (blockcheck2) denedigi yollarin birlesimleri: bilinmeyen saglayicilar icin.
fn deep_zapret2() -> Vec<(Family, bool, String)> {
    const HELLO: &str = "--filter-l7=tls --payload=tls_client_hello";
    const FAKE: &str = "--lua-desync=fake:blob=fake_default_tls:tls_mod=rnd,dupsid,sni=www.google.com";
    let mut out = vec![];
    for trick in [
        "ip_autottl=-1,3-20",
        "ip_ttl=3",
        "ip_ttl=8",
        "tcp_md5",
        "badsum",
        "tcp_seq=1000000",
        "tcp_ts=-1000",
        "tcp_flags_unset=ACK",
        "tcp_ack=-66000:tcp_ts_up",
    ] {
        for cut in ["multisplit:pos=2", "multidisorder:pos=1,midsld"] {
            out.push((Family::Mix, false, format!("{HELLO} {FAKE}:{trick} --lua-desync={cut}")));
        }
        out.push((Family::Mix, false, format!("{HELLO} --lua-desync=fakeddisorder:pos=midsld:{trick}")));
    }
    for cut in [
        "multisplit:pos=10:seqovl=1",
        "multisplit:pos=1:seqovl=652:seqovl_pattern=fake_default_tls",
        "multidisorder:pos=1,sniext+1,host+1,midsld-2,midsld,midsld+2,endhost-1",
    ] {
        out.push((Family::Mix, false, format!("{HELLO} --lua-desync={cut}")));
    }
    for syn in ["syndata", "syndata:blob=0x1603", "syndata:blob=fake_default_tls:tls_mod=rnd,dupsid,sni=www.google.com"] {
        out.push((Family::Syn, true, format!("--lua-desync={syn}")));
        out.push((Family::Syn, true, format!("--lua-desync={syn} --payload=tls_client_hello --lua-desync=multidisorder:pos=1,midsld")));
    }
    out.push((Family::Mix, true, "--lua-desync=wssize:wsize=1:scale=6 --payload=tls_client_hello --lua-desync=multidisorder:pos=1,midsld".into()));
    out
}

fn deep_tpws() -> Vec<(Family, bool, String)> {
    let mut out = vec![];
    for record in ["", "--tlsrec=midsld ", "--tlsrec=sniext+4 "] {
        // tpws --oob ile --disorder'i yalniz Linux'ta birlikte calistirir
        for cut in ["--disorder --split-pos=2", "--split-pos=1,sniext+1,host+1,midsld", "--oob --split-pos=2", "--oob --split-pos=1,midsld"] {
            out.push((Family::Mix, false, format!("{record}{cut}")));
        }
    }
    out
}

/// Discord sesi. Ses sunucularina IP ile baglanildigi icin site listesi uygulanmaz.
pub const VOICE: &str = "--filter-l7=discord,stun --payload=discord_ip_discovery,stun --lua-desync=fake:blob=0x00000000000000000000000000000000:repeats=2";

macro_rules! tls {
    ($id:literal, $family:ident, $desync:literal) => {
        Strategy { id: $id, family: Family::$family, params: concat!("--filter-l7=tls --payload=tls_client_hello ", $desync), needs_ips: false }
    };
}
macro_rules! syn {
    ($id:literal, $family:ident, $desync:literal) => {
        Strategy { id: $id, family: Family::$family, params: concat!("--in-range=-s1 ", $desync), needs_ips: true }
    };
}

macro_rules! plain {
    ($id:literal, $family:ident, $params:literal) => {
        Strategy { id: $id, family: Family::$family, params: $params, needs_ips: false }
    };
}

/// Mac'te gercek hatta tlsrec Discord ve Roblox'u acti: basta o var.
const TPWS: &[Strategy] = &[
    plain!("record-sni", Record, "--tlsrec=sniext"),
    plain!("record-sni-split", Record, "--tlsrec=sniext --split-pos=1"),
    plain!("record-sni-mid", Record, "--tlsrec=sniext --split-pos=midsld"),
    plain!("record-sni-disorder", Record, "--tlsrec=sniext --disorder --split-pos=1,midsld"),
    plain!("record-mid", Record, "--tlsrec=midsld --split-pos=1"),
    plain!("split-1", Split, "--split-pos=1"),
    plain!("split-mid", Split, "--split-pos=midsld"),
    plain!("split-both", Split, "--split-pos=1,midsld"),
    plain!("split-sni", Split, "--split-pos=sniext+1"),
    plain!("disorder-1", Disorder, "--disorder --split-pos=1"),
    plain!("disorder-mid", Disorder, "--disorder --split-pos=midsld"),
    plain!("disorder-both", Disorder, "--disorder --split-pos=1,midsld"),
    plain!("oob-1", Oob, "--oob --split-pos=1"),
    plain!("oob-mid", Oob, "--oob --split-pos=midsld"),
    plain!("oob-record", Oob, "--tlsrec=sniext+1 --oob --split-pos=1,midsld"),
];

/// Ilkler Turkiye'deki saglayicilarda ise yarayanlar.
const ZAPRET2: &[Strategy] = &[
    tls!("disorder-ovl", Disorder, "--lua-desync=multidisorder:pos=2:seqovl=1"),
    syn!("record-sni", Record, "--lua-desync=tlsrec:pos=sniext"),
    syn!("record-mid", Record, "--lua-desync=tlsrec:pos=midsld"),
    syn!("oob-b", Oob, "--lua-desync=oob:urp=b"),
    syn!("oob-0", Oob, "--lua-desync=oob:urp=0"),
    syn!("oob-mid", Oob, "--lua-desync=oob:urp=midsld"),
    tls!("split-ttl5", Split, "--lua-desync=multisplit:blob=fake_default_tls:ip_ttl=5:pos=2:nodrop"),
    tls!("fake-zero-ttl5", Fake, "--lua-desync=fake:blob=0x00000000:ip_ttl=5"),
    tls!(
        "fake-two-md5",
        Fake,
        "--lua-desync=fake:blob=0x00000000:tcp_md5 --lua-desync=fake:blob=fake_default_tls:tcp_md5:tls_mod=rnd,dupsid --lua-desync=multisplit:pos=2"
    ),
    tls!("split-ovl679", Split, "--lua-desync=multisplit:pos=2,sniext+1:seqovl=679:seqovl_pattern=fake_default_tls:tcp_ts_up"),
    tls!("fake-md5-split", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multisplit:pos=1,midsld"),
    tls!("fake-md5-disorder", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_md5 --lua-desync=multidisorder:pos=1,midsld"),
    tls!("fake-md5-rnd", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_md5:tls_mod=rnd,dupsid:repeats=2 --lua-desync=multidisorder:pos=1,midsld"),
    tls!("fake-badsum", Fake, "--lua-desync=fake:blob=fake_default_tls:badsum --lua-desync=multisplit:pos=2"),
    tls!("fake-seq", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_seq=-3000 --lua-desync=multidisorder:pos=midsld"),
    tls!("fake-autottl", Fake, "--lua-desync=fake:blob=fake_default_tls:ip_autottl=-2,3-20 --lua-desync=multisplit:pos=1,midsld"),
    tls!("fakedsplit-md5", Fake, "--lua-desync=fakedsplit:pos=midsld:tcp_md5"),
    tls!("fakehost-md5", FakeHost, "--lua-desync=hostfakesplit:host=www.google.com:tcp_md5"),
    tls!("split-1", Split, "--lua-desync=multisplit:pos=1"),
    tls!("split-sni", Split, "--lua-desync=multisplit:pos=sniext+1"),
    tls!("disorder-mid", Disorder, "--lua-desync=multidisorder:pos=1,midsld"),
    tls!("fake-ttl4", Fake, "--lua-desync=fake:blob=fake_default_tls:ip_ttl=4 --lua-desync=multisplit:pos=1,midsld"),
    tls!("fake-ttl6", Fake, "--lua-desync=fake:blob=fake_default_tls:ip_ttl=6 --lua-desync=multidisorder:pos=1,midsld"),
    tls!("fake-ack", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_ack=-66000:tcp_ts_up --lua-desync=multisplit:pos=1,midsld"),
    tls!("fake-md5-x6", Fake, "--lua-desync=fake:blob=fake_default_tls:tcp_md5:repeats=6 --lua-desync=multidisorder:pos=1,sniext+1"),
    tls!("fake-zero-md5", Fake, "--lua-desync=fake:blob=0x00000000:tcp_md5 --lua-desync=multidisorder:pos=midsld"),
    tls!("fakedsplit-autottl", Fake, "--lua-desync=fakedsplit:pos=1:ip_autottl=-2,3-20"),
    tls!("split-ovl1", Split, "--lua-desync=multisplit:pos=1:seqovl=1"),
];

/// Konumlar site adinin basina goredir: "1+s" adin ikinci harfi. Hepsi root'suz soketle yapilabilen yontemler.
const BYEDPI: &[Strategy] = &[
    plain!("record-sni", Record, "-r 1+s"),
    plain!("disorder-1", Disorder, "-d 1"),
    plain!("oob-1", Oob, "-o 1"),
    plain!("record-disorder", Record, "-r 1+s -d 1"),
    plain!("disorder-sni", Disorder, "-d 1+s"),
    plain!("oob-sni", Oob, "-o 1+s"),
    plain!("disoob-1", Oob, "-q 1"),
    plain!("disoob-sni", Oob, "-q 1+s"),
    plain!("split-sni", Split, "-s 1+s"),
    plain!("split-many", Split, "-s 1 -s 3+s -s 6+s -s 9+s"),
    plain!("disorder-many", Disorder, "-d 1 -s 1+s -d 3+s -s 6+s -d 9+s"),
    plain!("record-oob", Record, "-r 1+s -o 1"),
    plain!("record-mid", Record, "-r 0+sm -s 1"),
    plain!("fake-ttl5", Fake, "-f 1+s -t 5"),
    plain!("fake-ttl8", Fake, "-f 1+s -t 8"),
    plain!("fake-md5", Fake, "-f 1+s -S"),
    plain!("fake-md5-rnd", Fake, "-f 1 -S -Q rand -n www.google.com"),
    plain!("split-oob", Split, "-s 1 -o 1+s"),
];

fn deep_byedpi() -> Vec<(Family, bool, String)> {
    let mut out = vec![];
    for record in ["-r 1+s", "-r 0+sm", "-r 3+s -r 6+s"] {
        for cut in ["-s 1", "-d 1", "-o 1", "-q 1", "-d 1 -d 3+s"] {
            out.push((Family::Mix, false, format!("{record} {cut}")));
        }
    }
    for limit in ["-t 3", "-t 4", "-t 6", "-t 10", "-t 12"] {
        out.push((Family::Mix, false, format!("-d 1 -f 1+s {limit} -Q rand -n www.google.com")));
    }
    for cut in ["-d 1 -o 1+s", "-o 1 -d 1+s", "-s 1 -d 1+s -o 3+s", "-q 1 -q 3+s", "-r 1+s -f 1 -S"] {
        out.push((Family::Mix, false, cut.into()));
    }
    out
}

/// Testler motoru degistirince birbirini etkilemesin.
#[cfg(test)]
pub(crate) static ENGINE_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_sound() {
        let _one = ENGINE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let before = engine();
        for e in [Engine::Zapret2, Engine::Tpws, Engine::ByeDpi] {
            set_engine(e);
            let ids: std::collections::HashSet<_> = all().iter().map(|s| s.id).collect();
            assert_eq!(ids.len(), all().len());
            for s in all() {
                let dash = if e == Engine::ByeDpi { "-" } else { "--" };
                assert!(s.params.starts_with(dash) && !s.params.contains(['@', '/', '\'', '"', ';']) && !s.params.contains("  "), "{}", s.id);
            }
        }
        set_engine(before);
    }

    #[test]
    fn ttl_applies_to_ipv6_too() {
        let words: Vec<_> = ZAPRET2.iter().find(|s| s.id == "fake-autottl").unwrap().arguments().collect();
        assert!(words.contains(&"--lua-desync=fake:blob=fake_default_tls:ip_autottl=-2,3-20:ip6_autottl=-2,3-20".to_owned()), "{words:?}");
    }
}
