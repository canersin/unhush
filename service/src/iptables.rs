//! nftables olmayan Linux'ta ve root'lu Android'de ayni kurallar iptables ile kurulur.
//! Her sey kendi zincirlerimizdedir; silmek otekilerin kurallarina dokunmaz.
use crate::linux::{run_dir, MARK, QUEUE};
use std::{
    fs,
    path::Path,
    process::{Command, Stdio},
};
use unhush_core::config::{format_ports, parse_ports, EngineConfig};

const POST: &str = "unhush_post";
const PRE: &str = "unhush_pre";
const DNS: &str = "unhush_dns";
/// Uygulama secilmisse kurallar burada durur; POST yalniz kimin buraya girecegine bakar
const APPS: &str = "unhush_apps";
const FAMILIES: [&str; 2] = ["iptables", "ip6tables"];

fn find(program: &str) -> Option<String> {
    ["/system/bin", "/usr/sbin", "/sbin", "/usr/bin", "/opt/sbin"].iter().map(|d| format!("{d}/{program}")).find(|p| Path::new(p).exists())
}

pub fn available() -> bool {
    find(FAMILIES[0]).is_some()
}

/// Kullanildiysa iz birakir: kullanilmadiysa silmek icin de calistirilmaz (cekirdege bosuna modul yukletir).
pub fn used() -> bool {
    run_dir().join("iptables").exists()
}

fn mark_used() {
    let _ = fs::create_dir_all(run_dir()).and_then(|_| fs::write(run_dir().join("iptables"), ""));
}

pub fn attached() -> bool {
    run(FAMILIES[0], &format!("-t mangle -C POSTROUTING -j {POST}")).is_ok()
}

fn run(program: &str, args: &str) -> Result<(), String> {
    // Argumanlar burada, sabit metin ve cozulmus sayilardan kurulur; kabuk kullanilmaz
    let exe = find(program).ok_or_else(|| format!("{program} yok"))?;
    let out = Command::new(exe).arg("-w").args(args.split(' ')).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!("{args}: {}", String::from_utf8_lossy(&out.stderr).trim()))
    }
}

/// Yeni bir zincir acar ve yerlesik zincirin basina baglar.
fn chain(program: &str, table: &str, name: &str, hook: &str) -> Result<(), String> {
    drop_chain(program, table, name, hook);
    run(program, &format!("-t {table} -N {name}"))?;
    run(program, &format!("-t {table} -I {hook} -j {name}"))
}

fn drop_chain(program: &str, table: &str, name: &str, hook: &str) {
    let _ = run(program, &format!("-t {table} -D {hook} -j {name}"));
    let _ = run(program, &format!("-t {table} -F {name}"));
    let _ = run(program, &format!("-t {table} -X {name}"));
}

pub fn attach(config: &EngineConfig) -> Result<(), String> {
    mark_used();
    rules(FAMILIES[0], config)?;
    // IPv6 kurallari bazi cekirdeklerde yok; IPv4 yine calisir
    if rules(FAMILIES[1], config).is_err() {
        drop_both(FAMILIES[1]);
    }
    Ok(())
}

fn rules(program: &str, config: &EngineConfig) -> Result<(), String> {
    let ports = |s: &str| format_ports(&parse_ports(s).unwrap_or_default(), ",").replace('-', ":");
    let (tcp, udp) = (ports(&config.tcp_ports), ports(&config.udp_ports));
    let queue = format!("-j NFQUEUE --queue-num {QUEUE} --queue-bypass");
    let ours = format!("-m mark ! --mark {MARK:#x}/{MARK:#x}");
    // Yalniz baglantinin ilk paketleri; cekirdek saymayi bilmiyorsa hepsi (daha yavas ama dogru)
    let first = |dir: &str, n: u8| format!("-m connbytes --connbytes-dir={dir} --connbytes-mode=packets --connbytes 1:{n} ");
    let add = |name: &str, what: &str, dir: &str, n: u8| {
        let rule = |limit: &str| run(program, &format!("-t mangle -A {name} {what} {limit}{queue}"));
        rule(&first(dir, n)).or_else(|_| rule(""))
    };
    chain(program, "mangle", POST, "POSTROUTING")?;
    chain(program, "mangle", PRE, "PREROUTING")?;
    let out = if let Some((only, apps)) = config.app_filter() {
        drop_apps(program);
        run(program, &format!("-t mangle -N {APPS}"))?;
        // Kendi denemelerimiz: servis root'tur, uygulamamiz da pakettir. Ad sorularini sistem root ile sorar.
        let mut uids = uids(&fs::read_to_string(PACKAGES).map_err(|e| format!("{PACKAGES}: {e}"))?, apps, only);
        if only {
            uids.insert(0);
        }
        for uid in uids {
            run(program, &format!("-t mangle -A {POST} -m owner --uid-owner {uid} -j {}", if only { APPS } else { "RETURN" }))?;
        }
        if !only {
            run(program, &format!("-t mangle -A {POST} -j {APPS}"))?;
        }
        APPS
    } else {
        POST
    };
    add(out, &format!("! -o lo {ours} -p tcp -m multiport --dports {tcp}"), "original", 9)?;
    if config.voice {
        add(out, &format!("! -o lo {ours} -p udp -m multiport --dports {udp}"), "original", 9)?;
    }
    add(PRE, &format!("! -i lo -p tcp -m multiport --sports {tcp}"), "reply", 3)?;
    // Baglantinin kapanisi: motor izlemeyi biraksin (zapret2 belgesindeki kurallar)
    for flag in ["FIN", "RST"] {
        run(program, &format!("-t mangle -A {out} ! -o lo {ours} -p tcp -m multiport --dports {tcp} --tcp-flags {flag} {flag} {queue}"))?;
        run(program, &format!("-t mangle -A {PRE} ! -i lo -p tcp -m multiport --sports {tcp} --tcp-flags {flag} {flag} {queue}"))?;
    }
    Ok(())
}

fn drop_both(program: &str) {
    drop_chain(program, "mangle", POST, "POSTROUTING");
    drop_chain(program, "mangle", PRE, "PREROUTING");
    drop_apps(program);
}

fn drop_apps(program: &str) {
    let _ = run(program, &format!("-t mangle -F {APPS}"));
    let _ = run(program, &format!("-t mangle -X {APPS}"));
}

/// Android'in kurulu paketleri: "paket uid ..."
const PACKAGES: &str = "/data/system/packages.list";
/// GitHub ve F-Droid surumleri
const OURS: [&str; 2] = ["app.unhush", "io.github.canersin.unhush"];

/// Secilen paketlerin numaralari. Telefonun ana kullanicisidir; is profilindeki kopyalar secime girmez.
fn uids(list: &str, apps: &[String], only: bool) -> std::collections::BTreeSet<u32> {
    let wanted = |p: &str| apps.iter().any(|a| a == p) || (only && OURS.contains(&p));
    list.lines().filter_map(|l| l.split_once(' ')).filter(|(p, _)| wanted(p)).filter_map(|(_, rest)| rest.split(' ').next()?.parse().ok()).collect()
}

pub fn detach() {
    if used() {
        FAMILIES.iter().for_each(|p| drop_both(p));
    }
}

/// `local`: durmus yerel DNS programlari; onlara giden sorular da bize gelsin
pub fn secure_dns(port: Option<u16>, local: &[std::net::IpAddr]) {
    if port.is_some() {
        mark_used();
    } else if !used() {
        return;
    }
    for program in FAMILIES {
        drop_chain(program, "nat", DNS, "OUTPUT");
        let Some(port) = port else { continue };
        let set = || -> Result<(), String> {
            chain(program, "nat", DNS, "OUTPUT")?;
            for protocol in ["udp", "tcp"] {
                run(program, &format!("-t nat -A {DNS} ! -o lo -m mark ! --mark {MARK:#x}/{MARK:#x} -p {protocol} --dport 53 -j REDIRECT --to-ports {port}"))?;
                for ip in local.iter().filter(|ip| ip.is_ipv6() == program.starts_with("ip6")) {
                    run(program, &format!("-t nat -A {DNS} -o lo -d {ip} -p {protocol} --dport 53 -j REDIRECT --to-ports {port}"))?;
                }
            }
            Ok(())
        };
        if let Err(e) = set() {
            eprintln!("sifreli DNS ({program}): {e}");
            drop_chain(program, "nat", DNS, "OUTPUT");
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn package_numbers() {
        let list = "com.discord 10234 0 /data/user/0/com.discord default:x\napp.unhush 10300 0 /x\ncom.discord.beta 10400 0 /y\nio.github.canersin.unhush 10500 0 /z\nbozuk\n";
        let apps = ["com.discord".to_owned()];
        assert_eq!(super::uids(list, &apps, false).into_iter().collect::<Vec<_>>(), [10234]);
        assert_eq!(super::uids(list, &apps, true).into_iter().collect::<Vec<_>>(), [10234, 10300, 10500]);
    }
}
