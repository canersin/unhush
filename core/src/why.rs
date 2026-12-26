//! "Neden acilmiyor?": butun kontrolleri bir kez yapar, tek bir neden ve varsa tek dugmelik cozumunu soyler.
use crate::{
    diagnose::{Finding, Kind},
    i18n::Lang,
    net::Site,
    proto::Status,
    system,
};

/// Kontrollerin sonucu
#[derive(Default)]
pub struct Facts {
    pub online: bool,
    /// None: servise ulasilamiyor
    pub status: Option<Status>,
    pub sites: Vec<Site>,
    pub conflicts: Vec<Finding>,
    /// Sistemde eksik olan sey
    pub missing: Option<system::Check>,
    /// Acilmayanlarin hicbirine baglanti bile kurulamiyor
    pub ip_closed: bool,
    pub dns: bool,
    /// Son arama bir sey bulamadi; true: derin olani da
    pub searched: Option<bool>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Cause {
    /// Siteler buradan aciliyor
    Fine,
    Offline,
    NoService,
    Missing(system::Check),
    DeadDns,
    Other(Finding),
    Crashed,
    Off,
    WrongDns,
    /// Sifreli DNS acik ama eski adres hatirlaniyor
    OldDns,
    IpBlocked,
    /// Bu yontem yetmiyor; `searched`: once ne arandi
    Method {
        searched: Option<bool>,
    },
    Unknown,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Fix {
    /// Eksigin kurulacagi yer
    Setup,
    Start,
    /// Sifreli DNS'i ac ve calistir
    SecureDns,
    Find {
        deep: bool,
    },
    /// Baska bir programin servisini kalici kapat
    Stop(Vec<String>),
}

pub fn cause(f: &Facts) -> Cause {
    let running = f.status.as_ref().is_some_and(|s| s.running);
    let of = |kinds: &[Kind]| f.conflicts.iter().find(|c| kinds.contains(&c.kind)).cloned();
    if !f.online {
        return Cause::Offline;
    }
    let Some(status) = &f.status else { return Cause::NoService };
    if of(&[Kind::Dns]).is_some() && !(running && f.dns) {
        return Cause::DeadDns;
    }
    if !f.sites.is_empty() && f.sites.iter().all(|s| *s == Site::Open) {
        return Cause::Fine;
    }
    if let (false, Some(c)) = (running, &f.missing) {
        return Cause::Missing(c.clone());
    }
    if let Some(other) = of(&[Kind::Bypass]) {
        return Cause::Other(other);
    }
    if status.crashed.is_some() {
        return Cause::Crashed;
    }
    if !running {
        return Cause::Off;
    }
    if f.sites.contains(&Site::Dns) {
        return if f.dns { Cause::OldDns } else { Cause::WrongDns };
    }
    // Yalniz Linux'ta VPN'in gercekten bagli oldugu biliniyor; otekilerde servisi bos duruyor olabilir
    let vpn = of(&[Kind::Vpn]);
    if let (true, Some(vpn)) = (cfg!(target_os = "linux"), &vpn) {
        return Cause::Other(vpn.clone());
    }
    if f.ip_closed {
        return Cause::IpBlocked;
    }
    match f.searched {
        Some(true) => vpn.or(of(&[Kind::Security, Kind::Network])).map_or(Cause::Unknown, Cause::Other),
        searched => Cause::Method { searched },
    }
}

impl Cause {
    pub fn fix(&self) -> Option<Fix> {
        match self {
            Cause::NoService | Cause::Missing(_) => system::SUPPORTED.then_some(Fix::Setup),
            Cause::DeadDns | Cause::WrongDns => Some(Fix::SecureDns),
            Cause::Other(f) => f.stop.clone().map(Fix::Stop),
            Cause::Crashed => Some(Fix::Find { deep: false }),
            Cause::Off => Some(Fix::Start),
            Cause::Method { searched } => Some(Fix::Find { deep: searched.is_some() }),
            Cause::Fine | Cause::Offline | Cause::OldDns | Cause::IpBlocked | Cause::Unknown => None,
        }
    }

    /// Neden ve duzeltilirse ne olacagi, teknik kelime olmadan
    pub fn text(&self, l: Lang) -> String {
        match self {
            Cause::Fine => l.t(
                "Siteler buradan açılıyor. Tarayıcıda ya da uygulamada hâlâ açılmıyorsa onu tamamen kapatıp yeniden aç.",
                "The sites open from here. If your browser or app still cannot open them, close it completely and start it again.",
            ),
            Cause::Offline => l.t("İnternet bağlantın yok. Önce modemini ya da Wi-Fi'ı kontrol et.", "You have no internet connection. Check your router or Wi-Fi first."),
            Cause::NoService => l.t("Siteleri açan arka plan servisi çalışmıyor.", "The background service that opens sites is not running."),
            Cause::Missing(c) => return format!("{}: {}", c.title(l), c.message(l)),
            Cause::DeadDns => l.t(
                "Bilgisayarın site adreslerini sorduğu DNS programı durmuş, hiçbir adres bulunamıyor. Unhush onun yerine geçebilir.",
                "The DNS program your computer asks for site addresses has stopped, so no address can be found. Unhush can stand in for it.",
            ),
            Cause::Other(f) => return f.text(l),
            Cause::Crashed => l.t("Motor bu ayarla kapanıyor. Başka bir ayar aranmalı.", "The engine keeps stopping with this setup. Another one is needed."),
            Cause::Off => l.t("Unhush kapalı.", "Unhush is off."),
            Cause::WrongDns => l.t(
                "Sağlayıcın sitelere yanlış adres veriyor ve şifreli DNS kapalı.",
                "Your provider gives out wrong addresses for these sites, and encrypted DNS is off.",
            ),
            Cause::OldDns => l.t(
                "Eski, yanlış adres hâlâ hatırlanıyor. Tarayıcıyı ya da uygulamayı tamamen kapatıp yeniden aç; düzelmezse bilgisayarı yeniden başlat.",
                "The old, wrong address is still remembered. Close your browser or app completely and start it again; if that does not help, restart the device.",
            ),
            Cause::IpBlocked => l.t(
                "Açılmayan sitelere hiç bağlanılamıyor. Ya sağlayıcın adreslerini kapatmış ya da site şu an çalışmıyor. Adres engelini yalnızca VPN aşar.",
                "The sites that do not open cannot be reached at all. Either your provider blocks their addresses or the site is down. Only a VPN gets around an address block.",
            ),
            Cause::Method { searched: None } => {
                l.t("Kullanılan ayar bu sağlayıcıda yetmiyor. Uygun olanı aranmalı.", "The current setup is not enough on this provider. A better one is needed.")
            }
            Cause::Method { searched: Some(_) } => {
                l.t("Hızlı listede işe yarayan yok. Derin arama birkaç dakika sürer.", "Nothing on the quick list worked. The deep search takes a few minutes.")
            }
            Cause::Unknown => l.t(
                "Bilinen bir neden bulunamadı ve hiçbir yöntem işe yaramadı. Gelişmiş sayfasından sorunu bildirebilirsin.",
                "No known cause was found and no method worked. You can report the problem from the Advanced page.",
            ),
        }
        .into()
    }
}

impl Fix {
    pub fn label(&self, l: Lang) -> &'static str {
        match self {
            Fix::Setup => l.t("Eksikleri göster", "Show what is missing"),
            Fix::Start => l.t("Aç", "Turn on"),
            Fix::SecureDns => l.t("Düzelt", "Fix it"),
            Fix::Find { deep: false } => l.t("Uygun ayarı bul", "Find a setup"),
            Fix::Find { deep: true } => l.t("Derin ara", "Deep search"),
            Fix::Stop(_) => l.t("Kapat ve bir daha açma", "Turn it off for good"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(kind: Kind) -> Finding {
        Finding { kind, name: "x", stop: None }
    }

    fn on() -> Facts {
        Facts {
            online: true,
            dns: true,
            status: Some(Status { running: true, ..Status::default() }),
            sites: vec![Site::Open, Site::Blocked],
            ..Facts::default()
        }
    }

    #[test]
    fn names_the_first_thing_to_fix() {
        let off = || Facts { status: Some(Status::default()), ..on() };
        assert_eq!(cause(&Facts { online: false, ..on() }), Cause::Offline);
        assert_eq!(cause(&Facts { status: None, ..on() }), Cause::NoService);
        assert_eq!(cause(&Facts { sites: vec![Site::Open], ..off() }), Cause::Fine);
        assert_eq!(cause(&off()), Cause::Off);
        // Durmus DNS: Unhush sifreli DNS ile acikken zaten yerine gecer
        assert_eq!(cause(&Facts { conflicts: vec![finding(Kind::Dns)], ..off() }), Cause::DeadDns);
        assert_eq!(cause(&Facts { conflicts: vec![finding(Kind::Dns)], dns: false, ..on() }), Cause::DeadDns);
        assert_eq!(cause(&Facts { conflicts: vec![finding(Kind::Dns)], ..on() }), Cause::Method { searched: None });
        // Baska zapret, Unhush'i acmadan once soylenir
        assert_eq!(cause(&Facts { conflicts: vec![finding(Kind::Bypass)], ..off() }), Cause::Other(finding(Kind::Bypass)));
        assert_eq!(cause(&Facts { sites: vec![Site::Dns], dns: false, ..on() }), Cause::WrongDns);
        assert_eq!(cause(&Facts { sites: vec![Site::Dns], ..on() }), Cause::OldDns);
        assert_eq!(cause(&Facts { ip_closed: true, ..on() }), Cause::IpBlocked);
    }

    #[test]
    fn search_goes_deeper_and_then_gives_up() {
        let after = |searched| cause(&Facts { searched, ..on() });
        assert_eq!(after(None).fix(), Some(Fix::Find { deep: false }));
        assert_eq!(after(Some(false)).fix(), Some(Fix::Find { deep: true }));
        assert_eq!(after(Some(true)), Cause::Unknown);
        assert_eq!(cause(&Facts { searched: Some(true), conflicts: vec![finding(Kind::Security)], ..on() }), Cause::Other(finding(Kind::Security)));
    }
}
