//! Motorla cakisabilecek programlari bulur. Hicbirine dokunmaz, yalniz soyler.
use crate::i18n::Lang;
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
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Finding {
    pub kind: Kind,
    pub name: &'static str,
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
    find(&processes())
}

fn find(processes: &[String]) -> Vec<Finding> {
    let mut out: Vec<Finding> = vec![];
    for p in processes {
        let p = p.to_lowercase();
        let name = p.rsplit(['/', '\\']).next().unwrap_or_default();
        // Kendi motorumuz: Linux/Windows'ta adi tam bu, macOS'ta yolu bizim klasorumuzde
        if name == "nfqws2" || name == "dvtws2" || name == "winws2.exe" || p.contains("unhush") {
            continue;
        }
        if let Some((_, kind, name)) = KNOWN.iter().find(|(start, ..)| name.starts_with(start)) {
            let f = Finding { kind: *kind, name };
            if !out.contains(&f) {
                out.push(f);
            }
        }
    }
    out
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn processes() -> Vec<String> {
    let dirs = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    dirs.filter_map(|d| Some(std::fs::read_to_string(d.path().join("comm")).ok()?.trim().to_owned())).collect()
}

#[cfg(any(target_os = "macos", target_os = "freebsd"))]
fn processes() -> Vec<String> {
    lines(Command::new("/bin/ps").args(["-axo", "comm="]))
}

#[cfg(windows)]
fn processes() -> Vec<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // "ad.exe","1234",...
    let first = |l: String| l.split("\",\"").next().unwrap_or_default().trim_matches('"').to_owned();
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
            Kind::Security => l.t("Web trafiğini denetliyorsa engel olabilir.", "It may interfere if it scans web traffic."),
            Kind::Network => l.t(
                "Trafiği değiştiriyor olabilir; siteler açılmıyorsa geçici olarak kapatıp dene.",
                "It may alter traffic; if sites do not open, try turning it off for a while.",
            ),
        };
        format!("{}: {why}", self.name)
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
        let found = find(&list.map(String::from));
        assert_eq!(found.iter().map(|f| f.name).collect::<Vec<_>>(), ["zapret", "GoodbyeDPI"]);
    }
}
