//! Stratejilerin ve hatalarin insanca adlari.
use crate::i18n::Lang;
use crate::{
    backend::Outcome,
    config::ConfigError,
    proto::ServiceError,
    strategy::{Family, Strategy},
    system::RootError,
};

pub fn strategy(s: &Strategy, l: Lang) -> String {
    let name = match s.family {
        Family::Disorder => l.t("Ters sıra", "Reverse order"),
        Family::Record => l.t("Kaydı böl", "Split record"),
        Family::Oob => l.t("Araya bayt koy", "Insert a byte"),
        Family::Split => l.t("Parçala", "Split"),
        Family::Fake => l.t("Sahte paket", "Decoy packet"),
        Family::FakeHost => l.t("Sahte ad", "Decoy name"),
        Family::Syn => l.t("Erken veri", "Early data"),
        Family::Mix => l.t("Karışık", "Mixed"),
    };
    match s.ordinal() {
        (_, 1) => name.to_owned(),
        (n, _) => format!("{name} {n}"),
    }
}

pub fn description(s: &Strategy, l: Lang) -> &'static str {
    match s.family {
        Family::Disorder => l.t("Parçaları karışık sırayla yollar.", "Sends the pieces out of order."),
        Family::Record => l.t("Site adını iki parçaya ayırır.", "Splits the site name in two."),
        Family::Oob => l.t("Sunucunun yok saydığı bir bayt ekler.", "Adds one byte the server ignores."),
        Family::Split => l.t("İlk isteği küçük parçalara böler.", "Cuts the first request into small pieces."),
        Family::Fake => l.t("Önden sahte bir istek yollar.", "Sends a decoy request first."),
        Family::Syn => l.t("İlk pakete veri koyar.", "Puts data in the first packet."),
        Family::Mix => l.t("Derin aramada bulunan karışık yöntem.", "A mixed method found by the deep search."),
        Family::FakeHost => l.t("Araya sahte bir site adı koyar.", "Mixes in a decoy site name."),
    }
}

pub fn error(e: &ServiceError, l: Lang) -> String {
    let with = |text: &str, detail: &str| if detail.is_empty() { text.to_owned() } else { format!("{text}\n{detail}") };
    match e {
        ServiceError::Config(ConfigError::EmptyList) => {
            l.t("Site listesi boş. Siteler sayfasından en az bir site ekle.", "The site list is empty. Add at least one site on the Sites page.").into()
        }
        ServiceError::Config(ConfigError::BadPorts) => {
            l.t("Port ayarı geçersiz. Gelişmiş sayfasından düzelt.", "The port setting is invalid. Fix it on the Advanced page.").into()
        }
        ServiceError::Config(ConfigError::BadSite) => l.t("Listede geçersiz bir site var.", "There is an invalid site on the list.").into(),
        ServiceError::Config(ConfigError::BadApp) => l.t("Listede geçersiz bir uygulama adı var.", "There is an invalid app name on the list.").into(),
        ServiceError::Config(ConfigError::TooLong) => l.t("Site listesi çok uzun.", "The site list is too long.").into(),
        ServiceError::Config(ConfigError::UnknownStrategy) | ServiceError::BadRequest => {
            l.t("Uygulama ile servis farklı sürüm. Uygulamayı yeniden kur.", "The app and its service are different versions. Reinstall the app.").into()
        }
        ServiceError::EngineMissing(path) => {
            with(l.t("Motor dosyası bulunamadı. Uygulamayı yeniden kur.", "The engine file is missing. Reinstall the app."), path)
        }
        ServiceError::Rules(d) => with(l.t("Ağ ayarı uygulanamadı.", "The network setting could not be applied."), d),
        ServiceError::Engine(d) => with(l.t("Motor başlatılamadı.", "The engine could not start."), d),
        ServiceError::Superseded => l.t("Yeni bir istek geldiği için bırakıldı.", "Dropped because of a newer request.").into(),
        ServiceError::Io(d) => with(l.t("Serviste bir hata oldu.", "The service hit an error."), d),
    }
}

/// Yetki isteyen isin neden olmadigi; gerekirse kullanicinin calistiracagi komut
pub fn root_error(e: &RootError, l: Lang) -> String {
    match e {
        RootError::Manual(command) => {
            format!(
                "{}\n{command}",
                l.t("İzin penceresi açılamadı. Şu komutu terminalde çalıştır:", "The permission window could not be opened. Run this in a terminal:")
            )
        }
        RootError::Cancelled => l.t("İzin verilmedi, bir şey değişmedi.", "Permission was not given; nothing changed.").into(),
        RootError::Failed(d) => format!("{}\n{d}", l.t("Yapılamadı.", "It did not work.")),
    }
}

/// Aramanin sonucu: baslik ve ne yapilabilecegi
pub fn outcome(o: Outcome, deep: bool, l: Lang) -> (&'static str, &'static str) {
    match o {
        Outcome::Found => (l.t("Bulundu", "Found it"), ""),
        Outcome::NoneWorked if deep => (
            l.t("Hiçbiri işe yaramadı", "None of them worked"),
            l.t("Açık VPN ya da benzer bir program varsa kapatıp yeniden dene.", "If a VPN or a similar program is running, close it and try again."),
        ),
        Outcome::NoneWorked => (
            l.t("Hızlı listede işe yarayan yok", "Nothing on the quick list worked"),
            l.t("Derin arama daha çok yöntem dener, birkaç dakika sürer.", "The deep search tries more methods and takes a few minutes."),
        ),
        Outcome::NotNeeded => (
            l.t("Siteler zaten açılıyor", "The sites already open"),
            l.t(
                "Bu ağda engel görünmüyor ya da VPN gibi başka bir program açık.",
                "There is no block on this network, or another program such as a VPN is on.",
            ),
        ),
        Outcome::IpBlocked => (
            l.t("Sitelerin adresi tamamen kapalı", "The sites' addresses are fully blocked"),
            l.t("Bu engel yalnızca VPN ile aşılabilir.", "Only a VPN can get around this kind of block."),
        ),
        Outcome::Offline => (l.t("İnternet yok", "No internet"), l.t("Bağlantını kontrol edip yeniden dene.", "Check your connection and try again.")),
        Outcome::Cancelled => (l.t("Arama bırakıldı", "Search stopped"), l.t("Arama tamamlanmadı.", "The search did not finish.")),
    }
}
