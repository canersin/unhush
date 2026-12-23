//! Hazir stratejiler. Servis yalniz buradaki parametreleri calistirir; disaridan parametre metni almaz.
//! Linux ve Windows: zapret2 v1.0.9 (nfqws2/winws2). macOS: zapret v72.13 (tpws), cunku zapret2 macOS'u desteklemez.
//! `unhush-service check` hepsini motorun kendisine dogrulatir.
use std::sync::LazyLock;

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

/// Hizli liste (`STRATEGIES`) ve arkasindan derin aramaninkiler.
pub fn all() -> &'static [Strategy] {
    static ALL: LazyLock<Vec<Strategy>> = LazyLock::new(|| {
        let deep = deep().into_iter().enumerate().map(|(i, (family, needs_ips, params))| {
            // Tablo bir kez kurulur ve program boyunca yasar
            Strategy { id: format!("deep-{}", i + 1).leak(), family, params: params.leak(), needs_ips }
        });
        STRATEGIES.iter().copied().chain(deep).collect()
    });
    &ALL
}

/// zapret2'nin kendi test aracinin (blockcheck2) denedigi yollarin birlesimleri: bilinmeyen saglayicilar icin.
#[cfg(not(target_os = "macos"))]
fn deep() -> Vec<(Family, bool, String)> {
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

#[cfg(target_os = "macos")]
fn deep() -> Vec<(Family, bool, String)> {
    let mut out = vec![];
    for record in ["", "--tlsrec=midsld ", "--tlsrec=sniext+4 "] {
        for cut in
            ["--disorder --split-pos=2", "--split-pos=1,sniext+1,host+1,midsld", "--oob --disorder --split-pos=1", "--oob --disorder --split-pos=1,midsld"]
        {
            out.push((Family::Mix, false, format!("{record}{cut}")));
        }
    }
    out
}

/// Discord sesi. Ses sunucularina IP ile baglanildigi icin site listesi uygulanmaz.
pub const VOICE: &str = "--filter-l7=discord,stun --payload=discord_ip_discovery,stun --lua-desync=fake:blob=0x00000000000000000000000000000000:repeats=2";

#[cfg(not(target_os = "macos"))]
macro_rules! tls {
    ($id:literal, $family:ident, $desync:literal) => {
        Strategy { id: $id, family: Family::$family, params: concat!("--filter-l7=tls --payload=tls_client_hello ", $desync), needs_ips: false }
    };
}
#[cfg(not(target_os = "macos"))]
macro_rules! syn {
    ($id:literal, $family:ident, $desync:literal) => {
        Strategy { id: $id, family: Family::$family, params: concat!("--in-range=-s1 ", $desync), needs_ips: true }
    };
}

#[cfg(target_os = "macos")]
macro_rules! tpws {
    ($id:literal, $family:ident, $params:literal) => {
        Strategy { id: $id, family: Family::$family, params: $params, needs_ips: false }
    };
}

/// Mac'te gercek hatta tlsrec Discord ve Roblox'u acti: basta o var.
#[cfg(target_os = "macos")]
pub const STRATEGIES: &[Strategy] = &[
    tpws!("record-sni", Record, "--tlsrec=sniext"),
    tpws!("record-sni-split", Record, "--tlsrec=sniext --split-pos=1"),
    tpws!("record-sni-mid", Record, "--tlsrec=sniext --split-pos=midsld"),
    tpws!("record-sni-disorder", Record, "--tlsrec=sniext --disorder --split-pos=1,midsld"),
    tpws!("record-mid", Record, "--tlsrec=midsld --split-pos=1"),
    tpws!("split-1", Split, "--split-pos=1"),
    tpws!("split-mid", Split, "--split-pos=midsld"),
    tpws!("split-both", Split, "--split-pos=1,midsld"),
    tpws!("split-sni", Split, "--split-pos=sniext+1"),
    tpws!("disorder-1", Disorder, "--disorder --split-pos=1"),
    tpws!("disorder-mid", Disorder, "--disorder --split-pos=midsld"),
    tpws!("disorder-both", Disorder, "--disorder --split-pos=1,midsld"),
    tpws!("oob-1", Oob, "--oob --split-pos=1"),
    tpws!("oob-mid", Oob, "--oob --split-pos=midsld"),
    tpws!("oob-record", Oob, "--tlsrec=sniext+1 --oob --split-pos=1,midsld"),
];

/// Sira onemli: arama bastan baslar. Ilkler Turkiye'deki saglayicilarda ise yarayanlar.
#[cfg(not(target_os = "macos"))]
pub const STRATEGIES: &[Strategy] = &[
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(not(target_os = "macos"))]
    fn ttl_applies_to_ipv6_too() {
        let words: Vec<_> = find("fake-autottl").unwrap().arguments().collect();
        assert!(words.contains(&"--lua-desync=fake:blob=fake_default_tls:ip_autottl=-2,3-20:ip6_autottl=-2,3-20".to_owned()), "{words:?}");
    }

    #[test]
    fn ids_are_unique_and_params_are_plain_words() {
        let ids: std::collections::HashSet<_> = all().iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), all().len());
        for s in all() {
            assert!(s.params.split(' ').all(|w| w.starts_with("--") && !w.contains('@')), "{}", s.id);
        }
    }
}
