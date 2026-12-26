//! Her sayfayi her genislikte ve iki dilde cizer; pencereden tasan denetim ya da yazi olursa kalir.
//! UNHUSH_SHOTS=klasor verilirse ekran goruntulerini oraya yazar.
use eframe::egui::{self, vec2};
use egui_kittest::{
    kittest::{NodeT, Queryable},
    Harness,
};
use std::{
    io,
    net::{IpAddr, Ipv4Addr},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use unhush_app::{
    app::{App, Page},
    i18n::Lang,
    model::*,
};
use unhush_core::{
    backend::{Tried, World},
    community,
    diagnose::{Finding, Kind},
    net::{Failure, Site},
    presets::Target,
    proto::{Request, Response, ServiceError, Status},
    system::{Check, Item, RootError, State},
};

/// Sahte servis ve ag: `works` stratejileri engeli asar.
#[derive(Clone, Default)]
struct Fake {
    works: &'static [&'static str],
    /// Site motorsuz da aciliyor
    free: bool,
    no_service: bool,
    ip_blocked: bool,
    /// Acik duran baska bir zapret
    other: Arc<Mutex<bool>>,
    status: Arc<Mutex<Status>>,
    calls: Arc<Mutex<Vec<Request>>>,
}

impl Fake {
    fn open(&self) -> bool {
        self.free || self.status.lock().unwrap().strategy.as_deref().is_some_and(|s| self.works.contains(&s))
    }
}

impl World for Fake {
    fn call(&self, request: &Request) -> io::Result<Response> {
        if self.no_service {
            return Err(io::ErrorKind::NotFound.into());
        }
        let mut s = self.status.lock().unwrap();
        match request {
            Request::Status => return Ok(Ok(s.clone())),
            Request::Start(c) | Request::Try(c) | Request::TryMany(c, _) => {
                if let Err(e) = c.validate() {
                    return Ok(Err(ServiceError::Config(e)));
                }
                s.running = true;
                s.strategy = Some(c.strategy.clone());
            }
            Request::Stop => {
                s.running = false;
                s.strategy = None;
            }
            Request::Autostart(on) => s.autostart = *on,
            Request::Console(on) => s.console = *on,
            Request::NetworkChanged => {}
        }
        self.calls.lock().unwrap().push(request.clone());
        Ok(Ok(s.clone()))
    }
    fn share(&self, report: &str) -> bool {
        report.contains("NoneWorked")
    }
    fn send_problem(&self, report: &str) -> bool {
        report.contains("example.com")
    }
    fn lists(&self) -> Option<community::Served> {
        community::sample()
    }
    fn online(&self) -> bool {
        true
    }
    fn resolve(&self, _: &str) -> Vec<IpAddr> {
        vec![Ipv4Addr::LOCALHOST.into()]
    }
    fn resolve_all(&self, _: &[String]) -> Vec<IpAddr> {
        self.resolve("")
    }
    fn reachable(&self, _: IpAddr, _: Duration) -> bool {
        !self.ip_blocked
    }
    fn popular(&self) -> Vec<&'static str> {
        vec![]
    }
    fn dead_dns(&self) -> bool {
        false
    }
    fn missing(&self, _: bool) -> Option<Check> {
        None
    }
    fn stop_program(&self, command: &[String]) -> Result<(), RootError> {
        assert_eq!(command, stop_zapret());
        *self.other.lock().unwrap() = false;
        Ok(())
    }
    fn conflicts(&self) -> Vec<Finding> {
        if *self.other.lock().unwrap() {
            return vec![Finding { kind: Kind::Bypass, name: "zapret", stop: Some(stop_zapret()) }];
        }
        vec![Finding { kind: Kind::Vpn, name: "Test VPN", stop: None }]
    }
    fn check(&self, _: &str, _: Duration, _: bool, _: bool) -> Site {
        if self.open() {
            Site::Open
        } else {
            Site::Blocked
        }
    }
    fn check_at(&self, _: &str, _: &[IpAddr], _: Duration, _: Option<u8>) -> Result<(), Failure> {
        self.open().then_some(()).ok_or(Failure::Reset)
    }
}

fn stop_zapret() -> Vec<String> {
    ["systemctl", "disable", "--now", "zapret.service"].map(String::from).to_vec()
}

fn harness<'a>(size: (f32, f32), lang: Lang) -> Harness<'a, App> {
    with(Fake::default(), size, lang)
}

/// Servisin ilk yaniti geldikten sonra doner.
fn with<'a>(world: Fake, size: (f32, f32), lang: Lang) -> Harness<'a, App> {
    let app = App::new(&egui::Context::default(), Settings { lang, ..Settings::default() }, false, world);
    let mut h = Harness::builder()
        .with_size(vec2(size.0, size.1))
        .with_max_steps(400)
        .with_context_setup(unhush_app::theme::install)
        .build_ui_state(|ui, app: &mut App| app.show(ui), app);
    until(&mut h, |a| a.model.reachable.is_some() && !a.model.busy());
    h
}

fn until(h: &mut Harness<App>, done: impl Fn(&App) -> bool) {
    let start = Instant::now();
    while !done(h.state()) {
        assert!(start.elapsed() < Duration::from_secs(10), "beklenen durum gelmedi");
        std::thread::sleep(Duration::from_millis(3));
        h.step();
    }
}

fn assert_fits(h: &Harness<App>, w: f32, what: &str) {
    let mut n = 0;
    for node in h.root().children_recursive() {
        let label = node.accesskit_node().label().or(node.accesskit_node().value()).unwrap_or_default();
        if label.is_empty() {
            continue;
        }
        let r = node.rect();
        n += 1;
        assert!(r.left() >= -0.5 && r.right() <= w + 0.5, "{what}: '{label}' taşıyor {r:?}");
    }
    assert!(n > 5, "{what}: sayfa boş");
}

fn shot(h: &mut Harness<App>, name: &str) {
    if let Ok(dir) = std::env::var("UNHUSH_SHOTS") {
        h.render().unwrap().save(format!("{dir}/{name}.png")).unwrap();
    }
}

fn missing_checks() -> Vec<Check> {
    let check = |item, state, fix: &[&str]| Check {
        item,
        state,
        detail: "ayrinti".into(),
        fix: (!fix.is_empty()).then(|| fix.iter().map(|s| s.to_string()).collect()),
    };
    // Kendi derlenmis bir telefon cekirdegi: uzun secenek adlari da sigmali
    let kernel = "Linux 7.2.10\nnftables: CONFIG_NFT_QUEUE=m\niptables: CONFIG_NETFILTER_XT_MATCH_MULTIPORT=m, CONFIG_IP_NF_MANGLE=m";
    vec![
        check(Item::Service, State::Missing, &["/yok/unhush-service", "install"]),
        check(Item::Init, State::Ok, &[]),
        check(Item::Firewall, State::Missing, &["/yok/apt-get", "install", "-y", "nftables"]),
        Check { detail: kernel.into(), ..check(Item::Kernel, State::Missing, &[]) },
        Check { detail: "CONFIG_NETFILTER_XT_MATCH_CONNBYTES=m".into(), ..check(Item::Slow, State::Warn, &[]) },
    ]
}

/// Kur'a basmak hemen calistirmaz: once ne degisecegi gosterilir.
#[test]
fn installing_shows_the_changes_first() {
    let mut h = with(Fake { no_service: true, ..Fake::default() }, (640.0, 1400.0), Lang::Tr);
    h.state_mut().page = Page::System;
    h.state_mut().system.checks = missing_checks();
    h.run();
    h.get_by_label("Kur").click();
    h.run();
    assert!(h.state().system.confirm.is_some());
    h.get_by_label("Kurulunca ne değişecek?");
    h.get_by_label("Vazgeç").click();
    h.run();
    assert!(h.state().system.confirm.is_none() && h.state().system.error.is_none());
}

fn every_page_fits(size: (f32, f32)) {
    {
        for lang in [Lang::Tr, Lang::En] {
            for page in Page::ALL {
                {
                    let mut h = with(Fake { no_service: page == Page::System, ..Fake::default() }, size, lang);
                    let app = h.state_mut();
                    app.page = page;
                    app.settings.sites.push(format!("{}.example.com", "cok-uzun-bir-alan-adi".repeat(3)));
                    if page == Page::Strategies {
                        let results = quick()[..9].iter().enumerate().map(|(i, s)| Tried { id: s.id, opened: (i % 4) as u8, of: 3, missed: 0 }).collect();
                        app.model.finder = Some(Finder { results, outcome: Some(Outcome::NoneWorked), ..Finder::default() });
                        app.model.conflicts = vec![Finding { kind: Kind::Bypass, name: "zapret", stop: Some(stop_zapret()) }];
                    }
                    if page == Page::Console {
                        app.model.console = true;
                        app.model.console_seen = vec!["192.168.1.34".into()];
                    }
                    if page == Page::System {
                        app.system.checks = missing_checks();
                        app.system.confirm = Some(vec!["/usr/lib/unhush/unhush-service".into(), "install".into()]);
                        app.system.error = Some(RootError::Manual("sudo /usr/lib/unhush/unhush-service install".into()));
                    }
                    if page == Page::Home && lang == Lang::Tr {
                        app.model.power = Power::On;
                        let uzun = "cok-uzun-bir-alan-adi".repeat(3) + ".example.com";
                        app.model.sites = app.settings.targets().into_iter().zip([SiteState::Open, SiteState::Dns, SiteState::Blocked]).collect();
                        app.model.sites.push((Target { name: uzun.clone(), host: uzun }, SiteState::Open));
                    }
                    h.run();
                    let what = format!("{page:?}-{lang:?}-{}", size.0);
                    assert_fits(&h, size.0, &what);
                    shot(&mut h, &what);
                }
            }
        }
    }
}

/// Her boy ayri test: kosut calisir, kalan boy adindan anlasilir.
macro_rules! at_size {
    ($name:ident, $w:expr, $h:expr) => {
        mod $name {
            #[test]
            fn pages() {
                super::every_page_fits(($w, $h));
            }
        }
    };
}
at_size!(phone, 360.0, 720.0);
at_size!(phone_with_keyboard, 360.0, 380.0);
at_size!(phone_on_its_side, 720.0, 340.0);
at_size!(smallest, 400.0, 480.0);
at_size!(medium, 640.0, 560.0);
at_size!(normal, 1100.0, 700.0);
at_size!(full_hd, 1920.0, 1000.0);

#[test]
fn one_button_turns_it_on() {
    let fake = Fake { works: &["disorder-ovl"], ..Fake::default() };
    let mut h = with(fake.clone(), (1100.0, 700.0), Lang::Tr);
    h.get_by_label("Başlat").click();
    until(&mut h, |a| a.model.power == Power::On && !a.model.busy());
    assert!(h.state().model.sites.iter().all(|(_, s)| *s == SiteState::Open));
    // Calisirken strateji degisince kendiliginden uygulanir
    h.state_mut().settings.strategy = "oob-b".into();
    until(&mut h, |a| a.model.any(SiteState::Blocked));
    let Some(Request::Start(c)) = fake.calls.lock().unwrap().last().cloned() else { panic!() };
    assert_eq!((c.strategy.as_str(), c.ips.len()), ("oob-b", usize::from(cfg!(not(target_os = "macos")))));
    until(&mut h, |a| !a.model.busy());
    h.get_by_label("Durdur").click();
    until(&mut h, |a| a.model.power == Power::Off && !a.model.busy());
    assert!(!fake.status.lock().unwrap().running);
}

#[test]
fn finder_picks_what_works() {
    let fake = Fake { works: &["oob-mid"], ..Fake::default() };
    let mut h = with(fake.clone(), (1100.0, 700.0), Lang::Tr);
    h.get_by_label("Bana uygun ayarı bul").click();
    until(&mut h, |a| finished(a).is_some() && !a.model.busy());
    let app = h.state();
    assert_eq!((app.settings.strategy.as_str(), app.model.power), ("oob-mid", Power::On));
    // Ariza ayiklamasi: denemeler gecici, yalniz sonuncu kalici baslatma
    let calls = fake.calls.lock().unwrap();
    assert_eq!(calls.iter().filter(|c| matches!(c, Request::Start(_))).count(), 1);
    assert!(matches!(calls.last(), Some(Request::Start(c)) if c.strategy == "oob-mid"));
}

/// Arkadasin durumu: baska bir zapret acik kalmis, Unhush'inki de yetmiyor.
#[test]
fn why_fixes_one_thing_after_another() {
    let fake = Fake { works: &["oob-mid"], other: Arc::new(Mutex::new(true)), ..Fake::default() };
    let mut h = with(fake.clone(), (640.0, 900.0), Lang::Tr);
    let ask = |h: &mut Harness<App>, button: &str| {
        h.run();
        assert_fits(h, 640.0, button);
        h.get_by_label(button).click();
        h.step();
        until(h, |a| !a.model.busy());
        h.run();
    };
    h.get_by_label("Başlat").click();
    until(&mut h, |a| a.model.power == Power::On && !a.model.busy());
    ask(&mut h, "Nedenini bul");
    h.get_by_label_contains("zapret");
    shot(&mut h, "why-other");
    ask(&mut h, "Kapat ve bir daha açma");
    assert!(!*fake.other.lock().unwrap());
    // "Test VPN" yalniz Linux'ta kesin bilinir; orada once o soylenir
    if cfg!(target_os = "linux") {
        assert!(h.query_by_label_contains("Test VPN").is_some() && h.state().model.fix_offered().is_none());
    } else {
        ask(&mut h, "Uygun ayarı bul");
        assert_eq!(h.state().settings.strategy, "oob-mid");
    }
}

fn finished(a: &App) -> Option<Outcome> {
    a.model.finder.as_ref()?.outcome
}

#[test]
fn finder_reports_failure_free_network_and_cancel() {
    let mut h = with(Fake::default(), (1100.0, 700.0), Lang::Tr);
    h.state_mut().page = Page::Strategies;
    h.run();
    h.get_by_label("Aramaya başla").click();
    until(&mut h, |a| finished(a).is_some() && !a.model.busy());
    assert_eq!((finished(h.state()), h.state().model.power), (Some(Outcome::NoneWorked), Power::Off));
    h.get_by_label_contains("Test VPN");
    // Hizli liste yetmeyince derin arama onerilir
    h.get_by_label("Derin ara").click();
    until(&mut h, |a| a.model.finder.as_ref().is_some_and(|f| f.deep) && finished(a).is_some() && !a.model.busy());
    let f = h.state().model.finder.as_ref().unwrap();
    assert!(f.deep && f.results.len() == f.total() && f.results.iter().all(|t| t.id.starts_with("deep-")));

    for (fake, outcome) in [(Fake { free: true, ..Fake::default() }, Outcome::NotNeeded), (Fake { ip_blocked: true, ..Fake::default() }, Outcome::IpBlocked)] {
        let mut h = with(fake, (1100.0, 700.0), Lang::Tr);
        let app = h.state_mut();
        app.model.find(&app.settings, false);
        until(&mut h, |a| !a.model.busy());
        assert_eq!(finished(h.state()), Some(outcome));
    }

    let fake = Fake::default();
    let mut h = with(fake.clone(), (1100.0, 700.0), Lang::Tr);
    let app = h.state_mut();
    app.model.find(&app.settings, false);
    app.model.cancel_find();
    until(&mut h, |a| !a.model.busy());
    assert!(h.state().model.finder.is_none() && !fake.status.lock().unwrap().running);
}

#[test]
fn without_service_nothing_can_be_pressed() {
    for size in [(400.0, 480.0), (1100.0, 700.0)] {
        let mut h = with(Fake { no_service: true, ..Fake::default() }, size, Lang::Tr);
        h.run();
        assert_fits(&h, size.0, "servis yok");
        h.get_by_label("Başlat").click();
        h.run();
        assert_eq!(h.state().model.power, Power::Off);
        shot(&mut h, &format!("no-service-{}", size.0));
    }
}

#[test]
fn empty_list_is_explained() {
    let mut h = harness((400.0, 480.0), Lang::En);
    h.state_mut().settings.sites.clear();
    h.get_by_label("Start").click();
    until(&mut h, |a| a.model.error.is_some() && !a.model.busy());
    h.run();
    assert_fits(&h, 400.0, "hata");
    h.get_by_label_contains("The site list is empty");
}

#[test]
fn every_tab_opens_its_page() {
    let mut h = harness((400.0, 480.0), Lang::Tr);
    h.run();
    // Bu ikisi sekme degil, Gelismis ve Ayarlar sayfalarindan acilir
    for page in Page::ALL.into_iter().filter(|p| !matches!(p, Page::System | Page::Console)) {
        h.get_by_label(page.title(Lang::Tr)).click();
        h.run();
        assert_eq!(h.state().page, page);
        h.state_mut().page = Page::Home; // Ana sayfada sekme adi sayfa basligiyla cakismaz
        h.run();
    }
}

#[test]
fn console_sharing_is_one_switch() {
    let mut h = harness((640.0, 900.0), Lang::Tr);
    until(&mut h, |a| a.model.reachable.is_some() && !a.model.busy());
    h.state_mut().page = Page::Console;
    h.run();
    assert!(h.query_by_label("Port").is_none());
    h.get_by_role_and_label(egui::accesskit::Role::Switch, "Konsol ve TV'lerle paylaş").click();
    until(&mut h, |a| a.model.console);
    h.run();
    assert!(!h.state().model.busy());
    h.get_by_role_and_label(egui::accesskit::Role::Switch, "Konsol ve TV'lerle paylaş").click();
    until(&mut h, |a| !a.model.console);
}

#[test]
fn picking_a_color_recolors_the_app() {
    use unhush_app::theme::{pal, MonetPaletteKind};
    let mut h = harness((1100.0, 700.0), Lang::En);
    h.state_mut().page = Page::Appearance;
    h.run();
    assert_eq!(pal().accent, MonetPaletteKind::Midnight.swatch_color());
    h.get_by_label("Ocean Blue").click();
    h.run();
    assert_eq!(pal().accent, MonetPaletteKind::Ocean.swatch_color());
    assert_eq!(h.state().settings.theme_palette, "Ocean");
    // Kendi rengi: aksan secilen renge yakin tonda olur
    h.state_mut().settings.theme_custom_color = "#00C853".into();
    h.get_by_label("Use").scroll_to_me();
    h.run();
    shot(&mut h, "appearance-bottom");
    h.get_by_label("Use").click();
    h.run();
    let a = pal().accent;
    assert!(a.g() > a.r() && a.g() > a.b(), "{a:?}");
}

/// UNHUSH_SHOTS ile: ana sayfayi her hazir renkte cizer.
#[test]
fn every_palette_draws() {
    for kind in unhush_app::theme::MonetPaletteKind::ALL {
        let mut h = harness((640.0, 560.0), Lang::Tr);
        h.state_mut().settings.set_palette(kind);
        h.state_mut().model.power = Power::On;
        h.run();
        shot(&mut h, &format!("palette-{kind:?}"));
    }
}

#[test]
fn custom_color_row_fits_when_narrow() {
    for lang in [Lang::Tr, Lang::En] {
        let mut h = harness((400.0, 480.0), lang);
        h.state_mut().page = Page::Appearance;
        h.run();
        h.get_by_label(lang.t("Kullan", "Use")).scroll_to_me();
        h.run();
        assert_fits(&h, 400.0, "kendi rengin");
        shot(&mut h, &format!("custom-{lang:?}-400"));
    }
}

/// Servis yeni aga gore yontemi degistirince arayuz onu benimser, eskisini geri dayatmaz.
#[test]
fn adapted_strategy_is_adopted() {
    let fake = Fake { works: &["disorder-ovl", "oob-b"], ..Fake::default() };
    let mut h = with(fake.clone(), (1100.0, 700.0), Lang::En);
    h.get_by_label("Start").click();
    until(&mut h, |a| a.model.power == Power::On && !a.model.busy());
    let starts = || fake.calls.lock().unwrap().iter().filter(|c| matches!(c, Request::Start(_))).count();
    fake.status.lock().unwrap().strategy = Some("oob-b".into());
    until(&mut h, |a| a.settings.strategy == "oob-b");
    std::thread::sleep(Duration::from_millis(100));
    h.step();
    assert_eq!(starts(), 1);
}

#[test]
fn groups_are_added_and_removed_with_one_click() {
    let mut h = harness((1100.0, 700.0), Lang::En);
    h.state_mut().page = Page::Sites;
    h.run();
    h.get_by_label("YouTube").click();
    h.run();
    assert!(h.state().settings.sites.iter().any(|s| s == "googlevideo.com"));
    assert!(h.state().model.sites.iter().any(|(t, _)| t.host == "www.youtube.com"));
    h.get_by_label("YouTube").click();
    h.run();
    assert!(!h.state().settings.sites.iter().any(|s| s == "googlevideo.com"));
}

#[test]
fn community_lists_are_added_to_the_own_list() {
    let mut h = harness((760.0, 3000.0), Lang::En);
    h.state_mut().settings.sites = vec!["mine.com".into(), "discord.com".into()];
    h.state_mut().page = Page::Sites;
    until(&mut h, |a| matches!(a.model.lists, Lists::Ready(_)) && !a.model.busy());
    h.run();
    assert!(h.query_by_label("Blocked in Russia").is_none(), "baska ulkenin listesi");
    h.state_mut().page = Page::Community;
    h.run();
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Country").click();
    h.run();
    shot(&mut h, "community-country");
    h.get_by_label("All countries").click();
    h.run();
    assert_eq!(h.state().settings.country.as_deref(), Some(""));
    h.state_mut().page = Page::Sites;
    h.run();
    h.get_by_label("Add (11)").click();
    h.run();
    let sites = &h.state().settings.sites;
    assert!(sites.contains(&"wattpad.com".to_owned()) && sites.ends_with(&["mine.com".to_owned(), "discord.com".to_owned()]));
    shot(&mut h, "community-added");
    // Ortak siteler kalir: Rusya listesinde de olan Discord, Turkiye listesi kapaninca silinmez
    // Alisveris listesi de 19 site; Rusya en altta
    h.get_all_by_label("Add (19)").last().unwrap().click();
    h.run();
    h.get_all_by_label("Remove").next().unwrap().click();
    h.run();
    let sites = &h.state().settings.sites;
    assert!(!sites.contains(&"wattpad.com".to_owned()) && sites.contains(&"discord.gg".to_owned()));
    shot(&mut h, "community-removed");
    h.get_by_label("Remove").click();
    h.run();
    assert_eq!(h.state().settings.sites, ["mine.com", "discord.com"]);

    // Baglantiyla gelen: hemen eklenir, tek dokunusla kaldirilir
    h.state_mut().page = Page::Home;
    *h.state().link.lock().unwrap() = Some("unhush:only:Oyunlar,new.com,mine.com".into());
    h.run();
    assert_eq!(h.state().page, Page::Sites, "siteden gelen baglanti sayfayi acar");
    assert_eq!(h.state().settings.sites, ["new.com", "mine.com", "discord.com"], "sormadan eklenir");
    shot(&mut h, "community-arrived");
    h.get_by_label("Remove").click();
    h.run();
    assert_eq!(h.state().settings.sites, ["mine.com", "discord.com"]);
    // Blacklist'e ait liste whitelist modunda da dogru yere gider
    *h.state().link.lock().unwrap() = Some("unhush:except:sahibinden,sahibinden.com,shbdn.com;Discord,discord.com".into());
    h.run();
    let s = &h.state().settings;
    assert_eq!((s.sites.len(), s.except.as_slice()), (2, &["discord.com", "sahibinden.com", "shbdn.com"].map(String::from)[..]));
    assert_eq!(s.lists[0].id, "sahibinden", "sunucudaki listenin kendisi");
    shot(&mut h, "community-blacklist");
    h.get_by_label("Switch to blacklist mode").click();
    h.run();
    assert_eq!(h.state().settings.list_mode, ListMode::Except);
    h.get_all_by_label("Remove").next().unwrap().click();
    h.run();
    assert!(h.state().settings.except.is_empty() && h.state().settings.lists.is_empty());

    h.state_mut().problem_site = "https://www.example.com/x".into();
    h.run();
    h.get_by_label("Won't open").click();
    h.step();
    until(&mut h, |a| a.model.problem == Share::Sent);
    h.run();
    h.get_by_label("Sent, thank you!");
}

#[test]
fn many_apps_are_picked_and_added_to_either_list() {
    for (width, lang) in [(400.0, Lang::Tr), (1100.0, Lang::En)] {
        let mut h = harness((width, 900.0), lang);
        h.state_mut().settings.sites.clear();
        h.state_mut().page = Page::Community;
        until(&mut h, |a| matches!(a.model.lists, Lists::Ready(_)) && !a.model.busy());
        h.run();
        for id in ["discord", "youtube", "linkedin", "wikipedia", "kick"] {
            let file = format!("{}/../server/share/public/logos/{id}.png", env!("CARGO_MANIFEST_DIR"));
            h.state().community.picture(&format!("/logos/{id}.png"), &std::fs::read(file).unwrap());
        }
        for (mode, label) in
            [(ListMode::Except, lang.t("Blacklist için", "For the blacklist")), (ListMode::Only, lang.t("Whitelist için", "For the whitelist"))]
        {
            h.get_by_label(label).click();
            h.run();
            assert_eq!(h.query_by_label("Discord").is_some(), mode == ListMode::Only);
            assert_fits(&h, width, "topluluk onerisi");
        }
        h.get_by_label("Discord").click();
        h.run();
        h.get_by_label("Roblox").click();
        h.run();
        shot(&mut h, &format!("community-page-{width}"));
        h.get_by_label(lang.t("Blacklist'e ekle", "Add to blacklist")).click();
        h.run();
        let s = &h.state().settings;
        assert!(s.sites.is_empty() && s.except.contains(&"discord.com".into()) && s.except.contains(&"roblox.com".into()));
        assert_eq!((h.state().page, s.lists.len()), (Page::Sites, 2));
    }
}

#[test]
fn problem_report_has_no_private_data() {
    let mut h = harness((1100.0, 700.0), Lang::En);
    h.state_mut().settings.sites.insert(0, "gizli-site.com".into());
    h.run();
    let report = problem_report(&h.state().settings, &h.state().model);
    assert!(report.contains("disorder-ovl") && !report.contains("gizli-site"), "{report}");
}

/// Hareketler biter ve sonunda duran sayfa birakir; kapaliyken sayfa hemen yerindedir.
/// UNHUSH_SHOTS ile kareleri de yazar.
#[test]
fn motion_settles_and_can_be_turned_off() {
    let mut h = Harness::builder().with_size(vec2(760.0, 640.0)).with_step_dt(1.0 / 60.0).with_context_setup(unhush_app::theme::install).build_ui_state(
        |ui, app: &mut App| app.show(ui),
        App::new(&egui::Context::default(), Settings { lang: Lang::Tr, ..Settings::default() }, false, Fake { free: true, ..Fake::default() }),
    );
    until(&mut h, |a| a.model.reachable.is_some() && !a.model.busy());
    (0..90).for_each(|_| h.step());
    h.state_mut().model.power = Power::On;
    for i in 0..5 {
        shot(&mut h, &format!("motion-power-{i}"));
        (0..5).for_each(|_| h.step());
    }
    h.get_by_label("Ayarlar").click();
    h.step();
    for i in 0..6 {
        shot(&mut h, &format!("motion-page-{i}"));
        (0..5).for_each(|_| h.step());
    }
    (0..120).for_each(|_| h.step());
    h.get_by_label("Unhush").click();
    (0..120).for_each(|_| h.step());
    assert_eq!(h.state().page, Page::Home, "logo ana sayfaya donmeli");
    h.state_mut().model.power = Power::Off; // acikken isilti hep surer
    (0..60).for_each(|_| h.step());
    let still = |h: &Harness<App>| h.output().viewport_output.values().all(|v| v.repaint_delay > Duration::ZERO);
    assert!(still(&h), "hareket bitmedi");

    h.state_mut().settings.motion = false;
    h.step();
    h.state_mut().page = Page::Advanced;
    let mut steps = 0;
    while !still(&h) || steps < 5 {
        steps += 1;
        assert!(steps < 60, "kapaliyken de suruyor: {:?}", h.ctx.repaint_causes());
        h.step();
    }
}

/// UNHUSH_SHOTS ile: README'deki goruntuler (docs/screenshots) ve animasyonun kareleri.
#[test]
fn readme_pictures() {
    if std::env::var("UNHUSH_SHOTS").is_err() {
        return;
    }
    let mut h = Harness::builder().with_size(vec2(900.0, 660.0)).with_step_dt(1.0 / 30.0).with_context_setup(unhush_app::theme::install).build_ui_state(
        |ui, app: &mut App| app.show(ui),
        App::new(&egui::Context::default(), Settings { lang: Lang::En, ..Settings::default() }, false, Fake { works: &["record-sni"], ..Fake::default() }),
    );
    h.state_mut().settings.set_palette(unhush_app::theme::MonetPaletteKind::TokyoNight);
    until(&mut h, |a| a.model.reachable.is_some() && !a.model.busy());
    let rest = |h: &mut Harness<App>| (0..60).for_each(|_| h.step());
    rest(&mut h);
    h.state_mut().page = Page::Strategies;
    rest(&mut h);
    h.get_by_label("Start search").click();
    h.step();
    until(&mut h, |a| a.model.finder.as_ref().is_some_and(|f| f.outcome.is_some()) && !a.model.busy());
    rest(&mut h);
    shot(&mut h, "readme-methods");
    for (page, name) in [(Page::Sites, "sites"), (Page::Appearance, "appearance")] {
        h.state_mut().page = page;
        rest(&mut h);
        shot(&mut h, &format!("readme-{name}"));
    }
    h.state_mut().page = Page::Home;
    rest(&mut h);
    shot(&mut h, "readme-home");
    // Animasyon: kapat, ac, sayfa degistir
    h.state_mut().model.power = Power::Off;
    rest(&mut h);
    let mut n = 0;
    let mut film = |h: &mut Harness<App>, frames: u32| {
        for _ in 0..frames {
            shot(h, &format!("film-{n:03}"));
            n += 1;
            h.step();
        }
    };
    film(&mut h, 12);
    h.state_mut().model.power = Power::On;
    film(&mut h, 36);
    for label in ["Sites", "Settings", "Home"] {
        h.get_by_label(label).click();
        film(&mut h, 26);
    }
}

#[test]
fn apps_can_be_picked() {
    use unhush_core::{apps::AppInfo, config::AppMode};
    if !unhush_core::apps::supported() {
        return;
    }
    for (width, lang) in [(400.0, Lang::Tr), (1100.0, Lang::En)] {
        let mut h = harness((width, 3200.0), lang);
        let app = |id: &str, name: &str| AppInfo { id: id.into(), name: name.into(), also: vec![] };
        *h.state_mut().apps.lock().unwrap() = Some(vec![app("com.discordapp.Discord", "Discord"), app("firefox", "Firefox"), app("steam-app570", "Dota 2")]);
        h.state_mut().page = Page::Sites;
        (0..30).for_each(|_| h.step());
        assert!(h.query_by_label("Firefox").is_none(), "secim kapaliyken liste gorunmez");
        h.get_by_label(lang.t("Yalnız bu uygulamalar", "Only these apps")).click();
        (0..30).for_each(|_| h.step());
        h.get_by_label("Firefox").click();
        (0..30).for_each(|_| h.step());
        let c = h.state().settings.engine_config();
        assert_eq!((c.app_mode, c.apps), (AppMode::Only, vec!["firefox".to_owned()]));
        assert_fits(&h, width, "uygulamalar");
        shot(&mut h, &format!("apps-{lang:?}-{width}"));
        h.get_by_label("Firefox").click();
        (0..30).for_each(|_| h.step());
        assert_eq!(h.state().settings.engine_config().app_mode, AppMode::All, "bos secim hepsi demektir");
    }
}

#[test]
fn result_is_sent_with_one_button() {
    for (width, lang) in [(400.0, Lang::Tr), (1100.0, Lang::En)] {
        let mut h = harness((width, 900.0), lang);
        h.state_mut().page = Page::Strategies;
        h.state_mut().model.share_open = true;
        h.state_mut().update.set("9.9.9".into()).unwrap();
        for (outcome, end) in [(Outcome::Found, Share::Failed), (Outcome::NoneWorked, Share::Sent)] {
            h.state_mut().model.finder = Some(Finder { outcome: Some(outcome), ..Finder::default() });
            (0..30).for_each(|_| h.step());
            shot(&mut h, &format!("share-{lang:?}-{outcome:?}"));
            h.get_by_label(lang.t("Gönder", "Send")).click();
            until(&mut h, |a| a.model.share == end);
            (0..30).for_each(|_| h.step());
            assert_fits(&h, width, "paylasma");
        }
        assert!(h.query_by_label(lang.t("Gönder", "Send")).is_none());
        h.state_mut().model.share = Share::Ask;
        (0..30).for_each(|_| h.step());
        h.get_by_label(lang.t("Bir daha sorma", "Don't ask again")).click();
        (0..30).for_each(|_| h.step());
        assert!(!h.state().settings.ask_share && h.query_by_label(lang.t("Gönder", "Send")).is_none());
        h.state_mut().page = Page::Home;
        (0..60).for_each(|_| h.step());
        h.get_by_label(lang.t("İndir", "Download"));
        shot(&mut h, &format!("update-{lang:?}"));
    }
}

#[test]
fn settings_are_taken_from_a_code() {
    for (width, lang) in [(400.0, Lang::Tr), (1100.0, Lang::En)] {
        let mut h = harness((width, 1200.0), lang);
        h.state_mut().page = Page::Settings;
        h.state_mut().code = "bozuk".into();
        (0..30).for_each(|_| h.step());
        assert_fits(&h, width, "ayar aktarma");
        assert!(h.query_by_label(lang.t("Bu ayarı kullan", "Use this setup")).is_none());
        let other = Settings { sites: vec!["example.org".into()], ..Settings::default() };
        h.state_mut().code = unhush_core::transfer::export(&other);
        (0..30).for_each(|_| h.step());
        shot(&mut h, &format!("exchange-{lang:?}"));
        h.get_by_label(lang.t("Bu ayarı kullan", "Use this setup")).click();
        (0..30).for_each(|_| h.step());
        assert_eq!((h.state().settings.sites.as_slice(), h.state().code.as_str()), (&["example.org".to_owned()][..], ""));
        assert_eq!(h.state().settings.lang, lang);
    }
}

/// Linux telefonda alana dokununca ekran klavyesi pencereyi kisaltir: alan odakta ve gorunur kalmali.
#[test]
fn typing_survives_the_screen_keyboard() {
    let mut h = harness((360.0, 673.0), Lang::En);
    h.state_mut().page = Page::Sites;
    h.run_steps(20);
    // Klavye parmak daha kalkmadan acilir
    let at = h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap().rect().center();
    let button = |pressed| egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
    h.event(egui::Event::PointerMoved(at));
    h.event(button(true));
    h.step();
    h.set_size(vec2(360.0, 380.0));
    h.run_steps(5);
    h.event(button(false));
    h.run_steps(20);
    let field = h.get_all_by_role(egui::accesskit::Role::TextInput).next().unwrap();
    assert!(field.is_focused(), "odak kayboldu");
    assert!(field.rect().bottom() < 380.0, "alan klavyenin altinda kaldi");
    field.type_text("example.org");
    h.run_steps(3);
    assert_eq!(h.state().new_site, "example.org");
}
