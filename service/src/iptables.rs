//! Root'lu Android: cogu telefonda nftables komutu yoktur, ayni kurallar iptables ile kurulur.
//! Her sey kendi zincirlerimizdedir; silmek otekilerin kurallarina dokunmaz.
use crate::linux::{MARK, QUEUE};
use std::process::{Command, Stdio};
use unhush_core::config::{format_ports, parse_ports, EngineConfig};

const POST: &str = "unhush_post";
const PRE: &str = "unhush_pre";
const DNS: &str = "unhush_dns";
const FAMILIES: [&str; 2] = ["/system/bin/iptables", "/system/bin/ip6tables"];

fn run(program: &str, args: &str) -> Result<(), String> {
    // Argumanlar burada, sabit metin ve cozulmus sayilardan kurulur; kabuk kullanilmaz
    let out = Command::new(program).arg("-w").args(args.split(' ')).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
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
    add(POST, &format!("! -o lo {ours} -p tcp -m multiport --dports {tcp}"), "original", 9)?;
    if config.voice {
        add(POST, &format!("! -o lo {ours} -p udp -m multiport --dports {udp}"), "original", 9)?;
    }
    add(PRE, &format!("! -i lo -p tcp -m multiport --sports {tcp}"), "reply", 3)
}

fn drop_both(program: &str) {
    drop_chain(program, "mangle", POST, "POSTROUTING");
    drop_chain(program, "mangle", PRE, "PREROUTING");
}

pub fn detach() {
    FAMILIES.iter().for_each(|p| drop_both(p));
}

pub fn secure_dns(port: Option<u16>) {
    for program in FAMILIES {
        drop_chain(program, "nat", DNS, "OUTPUT");
        let Some(port) = port else { continue };
        let set = || -> Result<(), String> {
            chain(program, "nat", DNS, "OUTPUT")?;
            for protocol in ["udp", "tcp"] {
                run(program, &format!("-t nat -A {DNS} ! -o lo -m mark ! --mark {MARK:#x}/{MARK:#x} -p {protocol} --dport 53 -j REDIRECT --to-ports {port}"))?;
            }
            Ok(())
        };
        if let Err(e) = set() {
            eprintln!("sifreli DNS ({program}): {e}");
            drop_chain(program, "nat", DNS, "OUTPUT");
        }
    }
}
