//! Motorla cakisabilecek programlari bulur. Hicbirine dokunmaz, yalniz soyler.
use crate::i18n::Lang;
use std::net::IpAddr;
#[cfg(not(any(target_os = "linux", target_os = "android")))]
use std::process::Command;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Vpn,
    /// Ayni isi yapan baska bir program
    Bypass,
    /// Internet trafigini denetleyen guvenlik programi
    Security,
    /// Trafigi yoneten ag karti yazilimi
    Network,
    /// Sistemin ayarli oldugu yerel DNS programi calismiyor: hicbir ad bulunamaz
    Dns,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub kind: Kind,
    pub name: &'static str,
    /// Linux: programi baslatan systemd servisini kalici kapatan komut. Yalniz kullanici dugmeye basarsa calistirilir.
    pub stop: Option<Vec<String>>,
}

#[derive(Default)]
struct Process {
    name: String,
    stop: Option<Vec<String>>,
}

/// Surec adinin basi (kucuk harf), gorunen ad
const KNOWN: &[(&str, Kind, &str)] = &[
    ("goodbyedpi", Kind::Bypass, "GoodbyeDPI"),
    ("spoofdpi", Kind::Bypass, "SpoofDPI"),
    ("ciadpi", Kind::Bypass, "ByeDPI"),
    ("byedpi", Kind::Bypass, "ByeDPI"),
    ("darkware-zapret", Kind::Bypass, "darkware-zapret"),
    ("splitwire", Kind::Bypass, "SplitWire"),
    ("proxifyre", Kind::Bypass, "ProxiFyre"),
    ("nfqws", Kind::Bypass, "zapret"),
    ("winws", Kind::Bypass, "zapret"),
    ("tpws", Kind::Bypass, "zapret"),
    ("warp-svc", Kind::Vpn, "Cloudflare WARP"),
    ("cloudflarewarp", Kind::Vpn, "Cloudflare WARP"),
    ("openvpn", Kind::Vpn, "OpenVPN"),
    ("wireguard", Kind::Vpn, "WireGuard"),
    ("nordvpn", Kind::Vpn, "NordVPN"),
    ("protonvpn", Kind::Vpn, "Proton VPN"),
    ("expressvpn", Kind::Vpn, "ExpressVPN"),
    ("surfshark", Kind::Vpn, "Surfshark"),
    ("mullvad", Kind::Vpn, "Mullvad"),
    ("adguard", Kind::Security, "AdGuard"),
    ("avp.exe", Kind::Security, "Kaspersky"),
    ("ekrn", Kind::Security, "ESET"),
    ("bdservicehost", Kind::Security, "Bitdefender"),
    ("avastsvc", Kind::Security, "Avast"),
    ("avgsvc", Kind::Security, "AVG"),
    ("killernetworkservice", Kind::Network, "Killer Network Service"),
];

/// Calisan cakisabilir programlar. Uygulamanin kendi motoru sayilmaz.
pub fn conflicts() -> Vec<Finding> {
    let mut found = find(&processes());
    // VPN servisi bagli degilken de calisir: tunel yoksa sonucu etkilemez
    if cfg!(target_os = "linux") && !tunnel(std::path::Path::new("/sys/class/net")) {
        found.retain(|f| f.kind != Kind::Vpn);
    }
    if dead_dns() {
        found.insert(0, Finding { kind: Kind::Dns, name: "DNS", stop: None });
    }
    found
}

/// Sistem bu bilgisayardaki bir DNS programina (dnscrypt-proxy, dnsmasq...) ayarli ama orada dinleyen yok mu.
/// Unhush bu sorulara karisamaz: disari hic cikmazlar. Yanit gecikmesi sayilmaz, internet yavas olabilir.
pub fn dead_dns() -> bool {
    let stopped = stopped_dns();
    !stopped.is_empty() && stopped.iter().all(|ip| nobody_answers((*ip, 53).into()))
}

/// Sistemin sordugu ama 53. kapisinda dinleyen olmayan yerel DNS adresleri. Arada systemd-resolved olabilir:
/// o calisir, ama kendi sordugu program durmustur.
#[cfg(target_os = "linux")]
pub fn stopped_dns() -> Vec<IpAddr> {
    let read = |f: &str| std::fs::read_to_string(f).unwrap_or_default();
    stopped(&read("/etc/resolv.conf"), &read("/run/systemd/resolve/resolv.conf"), &(read("/proc/net/udp") + &read("/proc/net/udp6")))
}

#[cfg(not(target_os = "linux"))]
pub fn stopped_dns() -> Vec<IpAddr> {
    vec![]
}

#[cfg(any(target_os = "linux", test))]
fn stopped(conf: &str, behind_resolved: &str, sockets: &str) -> Vec<IpAddr> {
    let stub = |ip: &IpAddr| [IpAddr::from([127, 0, 0, 53]), IpAddr::from([127, 0, 0, 54])].contains(ip);
    let mut servers = local_servers(conf);
    if servers.iter().any(stub) && servers.iter().any(|ip| listens(sockets, *ip)) {
        servers = local_servers(behind_resolved);
    }
    if servers.iter().any(|ip| listens(sockets, *ip)) {
        servers.clear(); // biri yanit veriyor
    }
    servers
}

/// `/proc/net/udp`: "  12: 0100007F:0035 00000000:0000 07 ..."; adres islemcinin bayt sirasiyla yazilir
#[cfg(any(target_os = "linux", test))]
fn listens(sockets: &str, ip: IpAddr) -> bool {
    let hex = |bytes: &[u8]| bytes.as_chunks::<4>().0.iter().map(|w| format!("{:08X}", u32::from_ne_bytes(*w))).collect::<String>();
    let own = match ip {
        IpAddr::V4(ip) => hex(&ip.octets()),
        IpAddr::V6(ip) => hex(&ip.octets()),
    };
    let mut locals = sockets.lines().filter_map(|l| l.split_whitespace().nth(1)?.strip_suffix(":0035"));
    locals.any(|a| a == own || a.bytes().all(|b| b == b'0'))
}

/// Butun sunucular bu bilgisayardaysa onlar, yoksa bos
#[cfg(any(target_os = "linux", test))]
fn local_servers(conf: &str) -> Vec<IpAddr> {
    let words = conf.lines().filter_map(|l| l.trim().strip_prefix("nameserver")).filter_map(|s| s.split_whitespace().next());
    let all: Vec<IpAddr> = words.filter_map(|ip| ip.parse().ok()).collect();
    if all.iter().all(|ip| ip.is_loopback()) {
        all
    } else {
        vec![]
    }
}

fn nobody_answers(at: std::net::SocketAddr) -> bool {
    let any = if at.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
    let ask = || {
        let s = std::net::UdpSocket::bind(any)?;
        s.connect(at)?;
        s.set_read_timeout(Some(std::time::Duration::from_millis(500)))?;
        s.send(b"\0\x01\x01\0\0\x01\0\0\0\0\0\0\x07example\x03com\0\0\x01\0\x01")?;
        s.recv(&mut [0; 512])
    };
    ask().is_err_and(|e| e.kind() == std::io::ErrorKind::ConnectionRefused)
}

/// Acik bir VPN karti var mi: `tun` ya da WireGuard. Sanal makinelerin `tap` kartlari ve yalniz kendi agini tasiyan
/// Tailscale sayilmaz.
fn tunnel(cards: &std::path::Path) -> bool {
    let wireguard = |dir: &std::path::Path| std::fs::read_to_string(dir.join("uevent")).is_ok_and(|t| t.contains("DEVTYPE=wireguard"));
    std::fs::read_dir(cards).into_iter().flatten().flatten().any(|c| {
        let tun = std::fs::read_to_string(c.path().join("tun_flags")).ok().and_then(|f| u32::from_str_radix(f.trim().trim_start_matches("0x"), 16).ok());
        !c.file_name().to_string_lossy().starts_with("tailscale") && (tun.is_some_and(|f| f & 1 != 0) || wireguard(&c.path()))
    })
}

/// "0::/system.slice/zapret.service" -> bu servisi kalici kapatan komut
#[cfg(any(target_os = "linux", target_os = "android", test))]
fn stop_command(cgroup: &str) -> Option<Vec<String>> {
    let path = cgroup.lines().find_map(|l| l.strip_prefix("0::"))?;
    let unit = path.rsplit('/').find(|p| p.ends_with(".service"))?;
    // Root olarak calisacak: secenek gibi okunabilecek ad kabul edilmez
    let plain = !unit.starts_with('-') && unit.chars().all(|c| c.is_ascii_alphanumeric() || "-_.@:".contains(c));
    let command = |args: &[&str]| Some(args.iter().map(|a| a.to_string()).collect());
    match path {
        _ if !plain || unit.starts_with("app-") || unit.starts_with("user@") => None, // oturumdaki uygulama, servis degil
        p if p.starts_with("/system.slice/") => command(&["systemctl", "disable", "--now", unit]),
        p if p.contains("/user@") => command(&["systemctl", "--user", "disable", "--now", unit]),
        _ => None,
    }
}

fn find(processes: &[Process]) -> Vec<Finding> {
    let mut out: Vec<Finding> = vec![];
    for p in processes {
        let stop = p.stop.clone();
        let p = p.name.to_lowercase();
        let name = p.rsplit(['/', '\\']).next().unwrap_or_default();
        // Kendi motorumuz: Linux/Windows'ta adi tam bu, macOS'ta yolu bizim klasorumuzde
        if name == "nfqws2" || name == "dvtws2" || name == "winws2.exe" || p.contains("unhush") {
            continue;
        }
        if let Some((_, kind, name)) = KNOWN.iter().find(|(start, ..)| name.starts_with(start)) {
            let f = Finding { kind: *kind, name, stop };
            if !out.iter().any(|o| o.name == f.name) {
                out.push(f);
            }
        }
    }
    out
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn processes() -> Vec<Process> {
    let dirs = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let read = |d: &std::fs::DirEntry, f: &str| std::fs::read_to_string(d.path().join(f)).ok();
    dirs.filter_map(|d| Some(Process { name: read(&d, "comm")?.trim().to_owned(), stop: read(&d, "cgroup").and_then(|c| stop_command(&c)) })).collect()
}

#[cfg(any(target_os = "macos", target_os = "freebsd"))]
fn processes() -> Vec<Process> {
    lines(Command::new("/bin/ps").args(["-axo", "comm="])).into_iter().map(|name| Process { name, stop: None }).collect()
}

#[cfg(windows)]
fn processes() -> Vec<Process> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // "ad.exe","1234",...
    let first = |l: String| Process { name: l.split("\",\"").next().unwrap_or_default().trim_matches('"').to_owned(), stop: None };
    lines(Command::new("tasklist").args(["/fo", "csv", "/nh"]).creation_flags(CREATE_NO_WINDOW)).into_iter().map(first).collect()
}

#[cfg(not(any(target_os = "linux", target_os = "android")))]
fn lines(c: &mut Command) -> Vec<String> {
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| l.trim().to_owned()).collect()).unwrap_or_default()
}

impl Finding {
    pub fn text(&self, l: Lang) -> String {
        let why = match self.kind {
            Kind::Vpn => l.t(
                "VPN bağlıysa sonuçlar yanıltıcı olur; aramadan önce kapat.",
                "If the VPN is connected, results are misleading; turn it off before searching.",
            ),
            Kind::Bypass => l.t("Aynı işi yapıyor ve çakışabilir; ikisinden birini kapat.", "It does the same job and may conflict; close one of the two."),
            Kind::Dns => l.t(
                "bilgisayarın kendi DNS programına ayarlı ama o program çalışmıyor; hiçbir adres bulunamaz. dnscrypt-proxy gibi bir programı kapattıysan yeniden aç.",
                "your system is set to use a local DNS program that is not running, so no address can be found. If you stopped one such as dnscrypt-proxy, start it again.",
            ),
            Kind::Security => l.t("Web trafiğini denetliyorsa engel olabilir.", "It may interfere if it scans web traffic."),
            Kind::Network => l.t(
                "Trafiği değiştiriyor olabilir; siteler açılmıyorsa geçici olarak kapatıp dene.",
                "It may alter traffic; if sites do not open, try turning it off for a while.",
            ),
        };
        let stop = self.stop.as_ref().map(|c| {
            let how = l.t(
                "Şu an çalışıyor. Yalnız durdurursan bilgisayar açılınca geri gelir; kalıcı kapatmak için:",
                "It is running now. If you only stop it, it comes back at the next boot; to turn it off for good:",
            );
            format!(" {how} {}", crate::system::manual(c))
        });
        format!("{}: {why}{}", self.name, stop.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_others_but_not_ourselves() {
        let list = [
            "/Applications/Unhush.app/Contents/Resources/engine/tpws",
            "nfqws2",
            "winws2.exe",
            "WINWS.exe",
            "GoodbyeDPI.exe",
            "goodbyedpi",
            "/opt/zapret/tpws",
            "bash",
        ];
        let found = find(&list.map(|n| Process { name: n.into(), stop: None }));
        assert_eq!(found.iter().map(|f| f.name).collect::<Vec<_>>(), ["zapret", "GoodbyeDPI"]);
    }

    #[test]
    fn notices_a_stopped_local_dns() {
        assert_eq!(local_servers("# x\nnameserver 127.0.0.1\noptions edns0\nnameserver ::1\n").len(), 2);
        assert!(local_servers("nameserver 127.0.0.1\nnameserver 192.168.1.1\n").is_empty() && local_servers("").is_empty());
        let s = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
        let at = s.local_addr().unwrap();
        assert!(!nobody_answers(at), "dinleyen var, yalniz yavas");
        drop(s);
        assert!(!cfg!(target_os = "linux") || nobody_answers(at));
    }

    #[test]
    fn finds_the_stopped_program_in_a_chain() {
        let row = |at: &str| format!("  sl  local_address rem_address\n  12: {at}:0035 00000000:0000 07 0 0\n");
        let (one, stub) = ("nameserver 127.0.0.1\n", "nameserver 127.0.0.53\nsearch x.ts.net\n");
        let (at_one, at_stub) = (row("0100007F"), row("3500007F"));
        let me = [IpAddr::from([127, 0, 0, 1])];
        assert_eq!(stopped(one, "", ""), me);
        assert!(stopped(one, "", &at_one).is_empty() && stopped(one, "", &row("00000000")).is_empty());
        // libvirt'in kendi karti (192.168.122.1) sayilmaz
        assert_eq!(stopped(one, "", &row("017AA8C0")), me);
        // systemd-resolved calisiyor, arkasindaki dnscrypt-proxy durmus
        assert_eq!(stopped(stub, one, &at_stub), me);
        assert!(stopped(stub, one, &(at_stub.clone() + &at_one)).is_empty());
        assert!(stopped(stub, "nameserver 192.168.1.1\n", &at_stub).is_empty());
        assert!(listens(&row("00000000000000000000000001000000"), "::1".parse().unwrap()));
    }

    #[test]
    fn says_how_to_turn_a_service_off() {
        assert_eq!(stop_command("0::/system.slice/zapret.service\n").unwrap().join(" "), "systemctl disable --now zapret.service");
        assert_eq!(
            stop_command("0::/user.slice/user-1000.slice/user@1000.service/app.slice/byedpi.service").unwrap().join(" "),
            "systemctl --user disable --now byedpi.service"
        );
        for other in [
            "",
            "0::/",
            "0::/user.slice/user-1000.slice/session-2.scope",
            "0::/system.slice/a b;c.service",
            "0::/system.slice/--root=x.service",
            "0::/user.slice/user-1000.slice/user@1000.service/app.slice/app-warp@1.service",
        ] {
            assert_eq!(stop_command(other), None, "{other}");
        }
    }
}
