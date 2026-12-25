//! Arayuzun gosterdigi durum. Isi `backend` yapar; burasi komut yollar ve gelen olaylari isler.
pub use crate::{
    backend::Outcome,
    config::{parse_domain, ListMode},
    settings::Settings,
    strategy::quick,
};
use crate::{
    backend::{self, candidates, Command, Event, Tried, World},
    community::{self, Change, List, Problem, Served, Taken},
    config::{parse_ports, EngineConfig},
    diagnose::Finding,
    i18n::Lang,
    net::{Failure, Site},
    presets::{self, Target, PRESETS},
    proto::ServiceError,
    strategy::{self, Engine, Strategy},
    system::RootError,
    why::{Cause, Fix},
};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, Sender},
    Arc,
};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    Off,
    Starting,
    On,
    Stopping,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteState {
    Unknown,
    Checking,
    Open,
    /// Adres yanlis veriliyor; motor bunu duzeltemez
    Dns,
    Blocked,
}

/// "443" ya da "80,443,50000-50100"
pub fn valid_ports(s: &str) -> bool {
    parse_ports(s).is_some()
}

/// Arama sonucunu paylasma
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Share {
    Ask,
    Sending,
    Sent,
    Failed,
}

/// Topluluk listeleri
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lists {
    /// Henuz istenmedi
    Unasked,
    Loading,
    Ready(Served),
    Failed,
}

/// "Neden acilmiyor?"
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Why {
    Looking,
    Found(Cause),
}

#[derive(Default)]
pub struct Finder {
    pub deep: bool,
    /// Denenecekler; bos: henuz bildirilmedi
    pub order: Vec<&'static str>,
    /// Denenme sirasiyla
    pub results: Vec<Tried>,
    /// Arama baslarken adreslerin durumu; None: aciliyordu
    pub before: Vec<(String, Option<Failure>)>,
    pub outcome: Option<Outcome>,
    pub started: Option<Instant>,
    pub took: Option<Duration>,
}

impl Finder {
    pub fn total(&self) -> usize {
        if self.order.is_empty() {
            candidates(self.deep).len()
        } else {
            self.order.len()
        }
    }

    /// Su an denenen
    pub fn current(&self) -> &'static Strategy {
        let at = self.results.len().min(self.total() - 1);
        self.order.get(at).and_then(|id| strategy::find(id)).unwrap_or_else(|| &candidates(self.deep)[at])
    }

    pub fn result(&self, id: &str) -> Option<Tried> {
        self.results.iter().find(|t| t.id == id).copied()
    }
}

pub struct Model {
    pub power: Power,
    /// Sinanan siteler ve son durumlari
    pub sites: Vec<(Target, SiteState)>,
    pub finder: Option<Finder>,
    /// None: ilk yanit bekleniyor
    pub reachable: Option<bool>,
    pub autostart: bool,
    /// Konsol ve televizyonlar icin proxy
    pub console: bool,
    pub console_error: Option<String>,
    pub console_seen: Vec<String>,
    /// Servis yeni aga uygun ayari ariyor
    pub adapting: bool,
    /// Motorun son satirlari
    pub log: String,
    /// Son aramada bulunan, sonucu etkilemis olabilecek programlar
    pub conflicts: Vec<Finding>,
    pub error: Option<ServiceError>,
    /// Motor kendiliginden kapandi
    pub crashed: Option<String>,
    /// Son ayar interneti kestigi icin geri alindi
    pub reverted: bool,
    pub why: Option<Why>,
    /// Cakisan program neden kapatilamadi
    pub stop_error: Option<RootError>,
    pub share: Share,
    /// Toplayan bir adres var mi
    pub share_open: bool,
    pub lists: Lists,
    /// Son acilan ya da kapatilan listede ne oldu
    pub change: Option<Change>,
    /// Baglantiyla gelip eklenen liste: kullanici gorsun, istemezse kaldirsin
    pub arrived: Vec<List>,
    /// Site sorununu bildirme; `Ask`: henuz bildirilmedi
    pub problem: Share,
    commands: Sender<Command>,
    events: Receiver<Event>,
    cancel: Arc<AtomicBool>,
    /// Calisan ayar; ekrandakiyle farkliysa yenisi uygulanir
    applied: Option<EngineConfig>,
    changed_at: Option<f64>,
}

/// Ayar degisince servise gitmeden once bu kadar beklenir (yazarken her harfte yeniden baslamasin).
const SETTLE: f64 = 0.8;

impl Model {
    /// `wake`: yeni bir olay gelince cagrilir; arayuz `tick` ile isler.
    pub fn new(wake: impl Fn() + Send + 'static, world: impl World) -> Self {
        let (commands, inbox) = mpsc::channel();
        let (outbox, events) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        std::thread::spawn(move || {
            backend::run(world, inbox, stop, |event| {
                let _ = outbox.send(event);
                wake();
            })
        });
        Self {
            power: Power::Off,
            sites: vec![],
            finder: None,
            reachable: None,
            autostart: false,
            console: false,
            console_error: None,
            console_seen: vec![],
            adapting: false,
            log: String::new(),
            conflicts: vec![],
            error: None,
            crashed: None,
            reverted: false,
            why: None,
            stop_error: None,
            share: Share::Ask,
            share_open: !crate::share::HOST.is_empty(),
            lists: Lists::Unasked,
            change: None,
            arrived: vec![],
            problem: Share::Ask,
            commands,
            events,
            cancel,
            applied: None,
            changed_at: None,
        }
    }

    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }

    pub fn busy(&self) -> bool {
        matches!(self.power, Power::Starting | Power::Stopping) || self.finding() || self.any(SiteState::Checking) || self.why == Some(Why::Looking)
    }

    pub fn any(&self, state: SiteState) -> bool {
        self.sites.iter().any(|(_, s)| *s == state)
    }

    pub fn finding(&self) -> bool {
        self.finder.as_ref().is_some_and(|f| f.outcome.is_none())
    }

    pub fn can_toggle(&self) -> bool {
        matches!(self.power, Power::On | Power::Off) && !self.finding() && self.reachable == Some(true)
    }

    pub fn toggle_power(&mut self, settings: &Settings) {
        self.error = None;
        self.crashed = None;
        self.why = None;
        if self.power == Power::On {
            self.power = Power::Stopping;
            self.applied = None;
            self.send(Command::Stop);
        } else {
            self.apply(settings);
        }
        self.check_sites(settings);
    }

    fn apply(&mut self, settings: &Settings) {
        let config = settings.engine_config();
        self.power = Power::Starting;
        self.applied = Some(config.clone());
        self.send(Command::Start(config));
    }

    pub fn check_sites(&mut self, settings: &Settings) {
        let targets = settings.targets();
        self.sites = targets.iter().map(|t| (t.clone(), SiteState::Checking)).collect();
        self.send(Command::Check { targets, timeout: settings.timeout(), dns: settings.dns });
    }

    pub fn set_autostart(&mut self, on: bool) {
        self.autostart = on;
        self.send(Command::Autostart(on));
    }

    pub fn set_console(&mut self, on: bool) {
        self.console = on;
        self.send(Command::Console(on));
    }

    /// Telefon baska bir aga gecti: servis siteleri hemen yoklasin
    pub fn network_changed(&self) {
        self.send(Command::NetworkChanged);
    }

    pub fn find(&mut self, settings: &Settings, deep: bool) {
        self.error = None;
        self.crashed = None;
        self.cancel.store(false, Ordering::Relaxed);
        self.conflicts.clear();
        self.why = None;
        self.finder = Some(Finder { deep, started: Some(Instant::now()), ..Finder::default() });
        self.share = Share::Ask;
        self.sites.iter_mut().for_each(|(_, s)| *s = SiteState::Unknown);
        self.send(Command::Find { config: settings.engine_config(), timeout: settings.timeout(), was_on: self.power == Power::On, deep });
    }

    /// Butun kontrolleri yapip tek bir neden bulur.
    pub fn explain(&mut self, settings: &Settings) {
        let targets = settings.targets();
        self.sites = targets.iter().map(|t| (t.clone(), SiteState::Checking)).collect();
        self.why = Some(Why::Looking);
        let searched = self.finder.as_ref().filter(|f| f.outcome == Some(Outcome::NoneWorked)).map(|f| f.deep);
        self.send(Command::Explain { targets, timeout: settings.timeout(), dns: settings.dns, apps: settings.selects_apps(), searched });
    }

    pub fn fix_offered(&self) -> Option<Fix> {
        match &self.why {
            Some(Why::Found(cause)) => cause.fix(),
            _ => None,
        }
    }

    /// Bulunan nedeni duzeltir ve yeniden bakar. Donen is arayuzundur: `Setup` kurulum ekranini acar, `Find` icin arama basladi,
    /// `Stop` yetki istedigi icin `stop_program` ile ya da terminalde calistirilir.
    pub fn fix(&mut self, settings: &mut Settings) -> Option<Fix> {
        let fix = self.fix_offered()?;
        self.stop_error = None;
        match fix {
            Fix::Start | Fix::SecureDns => {
                settings.dns |= fix == Fix::SecureDns;
                self.error = None;
                self.crashed = None;
                self.apply(settings);
                self.explain(settings);
                return None;
            }
            Fix::Find { deep } => self.find(settings, deep),
            Fix::Setup | Fix::Stop(_) => {}
        }
        Some(fix)
    }

    /// Izin penceresi acilir; kapaninca nedene yeniden bakilir.
    pub fn stop_program(&mut self, command: Vec<String>, settings: &Settings) {
        self.send(Command::StopProgram(command));
        self.explain(settings);
    }

    /// Sonucu paylasmak ister misin diye sorulsun mu: bulunan yontem de, hicbirinin olmamasi da baskalarinin isine yarar
    pub fn asks_share(&self, settings: &Settings) -> bool {
        let useful = matches!(self.finder.as_ref().and_then(|f| f.outcome), Some(Outcome::Found | Outcome::NoneWorked | Outcome::IpBlocked));
        useful && self.share_open && (settings.ask_share || self.share != Share::Ask)
    }

    pub fn send_share(&mut self, settings: &Settings) {
        if matches!(self.share, Share::Ask | Share::Failed) {
            self.share = Share::Sending;
            self.send(Command::Share(share_report(settings, self)));
        }
    }

    /// Siteler sayfasi acilinca. Ulasilamadiysa yalniz `again` ile yeniden denenir.
    pub fn load_lists(&mut self, again: bool) {
        if self.lists == Lists::Unasked || (again && self.lists == Lists::Failed) {
            self.lists = Lists::Loading;
            self.send(Command::Lists);
        }
    }

    pub fn add_list(&mut self, list: &List, settings: &mut Settings) {
        self.arrived.clear();
        self.change = Some(settings.add_list(list));
    }

    pub fn drop_list(&mut self, list: &List, settings: &mut Settings) {
        self.arrived.clear();
        self.change = Some(settings.drop_list(list, false));
    }

    pub fn toggle_app(&mut self, list: &List, settings: &mut Settings) {
        self.change = Some(settings.toggle_app(list));
    }

    /// Tek dokunusla acilan uygulamalar, simdiki modda: whitelist'te engellenenler, blacklist'te once dokunulmamasi istenenler
    pub fn apps(&self, settings: &Settings) -> Vec<List> {
        let own: Vec<List> = PRESETS.iter().map(List::from).collect();
        let more = self.fitting(settings).filter(|x| x.app && !own.iter().any(|o| o.id == x.id)).cloned();
        let (alone, open): (Vec<List>, Vec<List>) = more.partition(|x| x.mode == ListMode::Except);
        let all = match settings.list_mode {
            ListMode::Only => [own, open].concat(),
            ListMode::Except => [alone, own, open].concat(),
        };
        all.into_iter().map(|x| List { mode: settings.list_mode, ..x }).collect()
    }

    /// Topluluk listeleri simdiki modda, basta kullanicinin acip da baska yerde gorunmeyenler (baglantiyla gelen, oteki moda eklenen)
    pub fn packs(&self, settings: &Settings) -> Vec<List> {
        let served: Vec<List> = self.fitting(settings).filter(|x| !x.app).map(|x| List { mode: settings.list_mode, ..x.clone() }).collect();
        let apps = self.apps(settings);
        let known = |t: &Taken| served.iter().chain(&apps).any(|x| x.id == t.id && x.mode == t.mode);
        let taken: Vec<List> = settings.lists.iter().filter(|t| !known(t)).map(List::from).collect();
        taken.into_iter().chain(served).collect()
    }

    fn served(&self) -> &[List] {
        self.ready_lists().map_or(&[], |x| &x.lists)
    }

    pub fn ready_lists(&self) -> Option<&Served> {
        match &self.lists {
            Lists::Ready(all) => Some(all),
            _ => None,
        }
    }

    /// Kullanicinin ulkesinde ise yarayanlar
    fn fitting<'a>(&'a self, settings: &'a Settings) -> impl Iterator<Item = &'a List> {
        self.ready_lists().into_iter().flat_map(|x| x.fitting(&settings.country))
    }

    /// `text` bir liste baglantisiysa hemen eklenir; `arrived` ne geldigini gosterir. Baglanti yalniz site adi tasir.
    pub fn open_link(&mut self, text: &str, settings: &mut Settings) -> bool {
        let found = community::from_link(text);
        if found.is_empty() {
            return false;
        }
        // Bildigimiz bir listeyse onun kendisi acilir, ikinci bir kopyasi degil; moda baglantiyi veren karar verir
        let own: Vec<List> = PRESETS.iter().map(List::from).collect();
        let known = |x: List| own.iter().chain(self.served()).find(|k| k.sites == x.sites).map_or(x.clone(), |k| List { mode: x.mode, ..k.clone() });
        self.arrive(found.into_iter().map(known).collect(), settings);
        true
    }

    /// Topluluktan secilenleri ekler; `arrived` ne geldigini gosterir
    pub fn arrive(&mut self, lists: Vec<List>, settings: &mut Settings) {
        self.change = Some(lists.iter().map(|x| settings.add_list(x)).sum());
        self.arrived = lists;
    }

    /// Topluluk sayfasindakiler: gelistiricininkiler ya da kullanicilarinkiler, once engellenen uygulamalar
    pub fn shelf(&self, community: bool, settings: &Settings) -> Vec<List> {
        let own: Vec<List> = PRESETS.iter().map(List::from).collect();
        let all: Vec<&List> = if self.served().is_empty() { own.iter().collect() } else { self.fitting(settings).collect() };
        let mut out: Vec<List> = all.into_iter().filter(|x| x.show.community == community).cloned().collect();
        out.sort_by_key(|x| (!x.app, x.mode == ListMode::Except));
        out
    }

    /// Baglantiyla gelenlerin hepsini geri kaldirir
    pub fn drop_arrived(&mut self, settings: &mut Settings) {
        let gone = std::mem::take(&mut self.arrived);
        self.change = Some(gone.iter().rev().map(|x| settings.drop_list(x, false)).sum());
    }

    pub fn report_problem(&mut self, site: &str, problem: Problem) {
        if self.problem != Share::Sending {
            self.problem = Share::Sending;
            self.send(Command::Problem(community::problem_report(site, problem)));
        }
    }

    /// Denenmekte olan strateji bitince durur.
    pub fn cancel_find(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn cancelling(&self) -> bool {
        self.finding() && self.cancel.load(Ordering::Relaxed)
    }

    /// Gelen olaylari isler; ayar degistiyse calisan motora uygular.
    pub fn tick(&mut self, now: f64, settings: &mut Settings) {
        while let Ok(event) = self.events.try_recv() {
            self.handle(event, settings);
        }
        // Site listesi degisince ana sayfa yenilerini gostersin
        let targets = settings.targets();
        if !self.busy() && !self.sites.iter().map(|(t, _)| t).eq(&targets) {
            self.sites = targets.into_iter().map(|t| (t, SiteState::Unknown)).collect();
        }
        let stale = self.power == Power::On && !self.busy() && !self.adapting && self.applied.as_ref().is_some_and(|a| *a != settings.engine_config());
        let valid = settings.engine_config().validate().is_ok();
        if !(stale && valid) {
            self.changed_at = None;
        } else if now - *self.changed_at.get_or_insert(now) >= SETTLE {
            self.changed_at = None;
            self.apply(settings);
            self.check_sites(settings);
        }
    }

    /// Ayar bekliyor: arayuz o sirada da cizilmeli
    pub fn settling(&self) -> bool {
        self.changed_at.is_some()
    }

    fn handle(&mut self, event: Event, settings: &mut Settings) {
        match event {
            Event::Service(None) => {
                self.reachable = Some(false);
                self.power = Power::Off;
                self.applied = None;
            }
            Event::Service(Some(status)) => {
                let first = self.reachable.replace(true).is_none();
                self.autostart = status.autostart;
                self.console = status.console;
                self.console_error = status.console_error;
                self.console_seen = status.console_seen;
                self.power = if status.running || status.adapting { Power::On } else { Power::Off };
                self.crashed = status.crashed;
                self.reverted = status.reverted;
                self.log = status.log;
                self.adapting = status.adapting;
                let chosen = self.applied.as_ref().map(|a| a.strategy.as_str());
                if !status.running {
                    if !status.adapting {
                        self.applied = None;
                    }
                } else if !status.adapting && chosen != status.strategy.as_deref() {
                    // Arayuz acilmadan once calisiyordu ya da servis yeni aga gore degistirdi: onun secimi gecerli
                    if let Some(s) = status.strategy.as_deref().and_then(strategy::find) {
                        settings.strategy = s.id.into();
                    }
                    self.applied = Some(settings.engine_config());
                    if !self.finding() {
                        self.check_sites(settings);
                    }
                } else if first {
                    self.check_sites(settings);
                }
            }
            Event::Failed(e) => {
                self.power = Power::Off;
                self.applied = None;
                self.error = Some(e);
            }
            Event::Site(i, state) => {
                if let Some((_, s)) = self.sites.get_mut(i) {
                    *s = match state {
                        Site::Open => SiteState::Open,
                        Site::Dns => SiteState::Dns,
                        Site::Blocked => SiteState::Blocked,
                    };
                }
            }
            Event::Shared(ok) => self.share = if ok { Share::Sent } else { Share::Failed },
            Event::ProblemSent(ok) => self.problem = if ok { Share::Sent } else { Share::Failed },
            Event::Lists(found) => self.lists = found.map_or(Lists::Failed, Lists::Ready),
            Event::Order(ids) => self.finder.iter_mut().for_each(|f| f.order = ids.clone()),
            Event::Explained(cause) => self.why = self.why.is_some().then_some(Why::Found(cause)),
            Event::ProgramStopped(done) => self.stop_error = done.err(),
            Event::Before(sites) => self.finder.iter_mut().for_each(|f| f.before = sites.clone()),
            Event::Tried(t) => self.finder.iter_mut().for_each(|f| f.results.push(t)),
            Event::Conflicts(found) => self.conflicts = found,
            Event::Finished(outcome, best) => {
                if let Some(id) = best {
                    settings.strategy = id.into();
                    self.applied = Some(settings.engine_config());
                }
                match outcome {
                    Outcome::Cancelled => self.finder = None,
                    _ => self.finder.iter_mut().for_each(|f| {
                        f.outcome = Some(outcome);
                        f.took = f.started.map(|s| s.elapsed());
                    }),
                }
                self.check_sites(settings);
            }
        }
    }
}

/// "Android 17, root": sistemin surumu, Android'de calisma bicimi
fn system() -> String {
    let mode = match strategy::engine() {
        _ if cfg!(not(target_os = "android")) => "",
        Engine::ByeDpi => ", VPN",
        _ => ", root",
    };
    crate::system::version() + mode
}

/// Yardim isterken paylasilacak metin. IP adresi, site listesi, kullanici ya da bilgisayar adi bilerek yoktur.
pub fn problem_report(settings: &Settings, model: &Model) -> String {
    let s = settings;
    let tried = model.finder.iter().flat_map(|f| &f.results).map(|t| format!("{} {}/{}", t.id, t.opened, t.of)).collect::<Vec<_>>().join(", ");
    let why = match &model.why {
        Some(Why::Found(c)) => format!("{c:?}"),
        _ => "-".into(),
    };
    let conflicts = crate::diagnose::conflicts().iter().map(|f| f.name).collect::<Vec<_>>().join(", ");
    let sites = model.sites.iter().map(|(_, s)| format!("{s:?}")).collect::<Vec<_>>().join(", ");
    let system = if crate::system::SUPPORTED { crate::system::summary(s.selects_apps()) } else { system() } + "\n";
    let text = format!(
        "{} {} | {} | {} {}\n{system}service: {:?}, power: {:?}, adapting: {}\nmethod: {}, mode: {:?}, apps: {:?} ({}), dns: {}, adapt: {}, voice: {}, ports: {} / {}\nsites: {sites}\ntried: {tried}\nother programs: {conflicts}\nwhy: {why}\nerror: {:?}\ncrash: {}\n--- engine\n{}\n",
        crate::NAME,
        crate::VERSION,
        crate::engine_version(),
        std::env::consts::OS,
        std::env::consts::ARCH,
        model.reachable,
        model.power,
        model.adapting,
        s.strategy,
        s.list_mode,
        s.app_mode,
        s.apps.len(),
        s.dns,
        s.adapt,
        s.voice,
        s.tcp_ports,
        s.udp_ports,
        model.error,
        model.crashed.as_deref().unwrap_or("-"),
        model.log,
    );
    scrub(&text, &s.sites)
}

/// "Gonder"e basinca giden metin; arayuz aynisini gosterir. IP adresi, kullanici adi ve kullanicinin kendi ekledigi
/// siteler yoktur: onlar yalniz "own site" diye sayilir.
pub fn share_report(settings: &Settings, model: &Model) -> String {
    let s = settings;
    let f = model.finder.as_ref();
    let log = scrub(&model.log, &[&s.sites[..], &s.except[..]].concat());
    let log = log.char_indices().rev().nth(2999).map_or(log.as_str(), |(i, _)| &log[i..]);
    let empty = Finder::default();
    let before = &f.unwrap_or(&empty).before;
    let site = |h: &str| if presets::is_test(h) { h.to_owned() } else { "own site".into() };
    let tried = |t: &Tried| {
        let missed: Vec<_> = before.iter().enumerate().filter(|(i, _)| t.missed >> i & 1 == 1).map(|(_, (h, _))| site(h)).collect();
        let missed = if missed.is_empty() || t.opened == 0 { String::new() } else { format!(" (not {})", missed.join(" + ")) };
        format!("{} {}/{}{missed}", t.id, t.opened, t.of)
    };
    let report = serde_json::json!({
        "app": crate::VERSION,
        "engine": crate::engine_version(),
        "os": format!("{} {}", std::env::consts::OS, std::env::consts::ARCH),
        "system": system(),
        "result": format!("{:?}", f.and_then(|f| f.outcome).unwrap_or(Outcome::Cancelled)),
        "method": s.strategy().id,
        "deep": f.is_some_and(|f| f.deep),
        "seconds": f.and_then(|f| f.took).map(|t| t.as_secs()),
        "before": before.iter().map(|(h, r)| format!("{}: {}", site(h), r.map_or("open", Failure::text))).collect::<Vec<_>>(),
        "tried": f.iter().flat_map(|f| &f.results).map(tried).collect::<Vec<_>>(),
        "dns": s.dns,
        "ports": s.tcp_ports,
        "other_programs": model.conflicts.iter().map(|c| c.name).collect::<Vec<_>>(),
        "log": log,
    });
    serde_json::to_string_pretty(&report).unwrap_or_default()
}

/// GitHub'da raporla dolu yeni sorun sayfasi. Hicbir sey yollamaz: sayfayi kullanici okur ve kendisi gonderir.
pub fn issue_url(report: &str, l: Lang) -> String {
    let ask = l.t("Ne oldu, ne bekliyordun? İnternet sağlayıcın hangisi?", "What happened, and what did you expect? Which internet provider do you use?");
    let start = format!("https://github.com/{}/issues/new?body=", crate::REPOSITORY);
    let mut url = start + &encode(&format!("{ask}\n\n\n```\n"));
    // GitHub cok uzun adresi kabul etmez; sondaki motor satirlari kesilebilir
    for c in report.replace("```", "~~~").chars() {
        if url.len() > 7000 {
            break;
        }
        url += &encode(c.encode_utf8(&mut [0; 4]));
    }
    url + &encode("\n```\n")
}

fn encode(text: &str) -> String {
    text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-._~".contains(&b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// Motorun satirlarinda gecebilecek adres, site ve kullanici adini siler.
fn scrub(text: &str, sites: &[String]) -> String {
    let user = ["USER", "USERNAME", "LOGNAME"].iter().find_map(|k| std::env::var(k).ok()).filter(|u| u.len() > 2 && u != "root");
    let mut out = text.to_owned();
    sites.iter().chain(&user).for_each(|w| out = out.replace(w.as_str(), "***"));
    let address = |c: char| c.is_ascii_hexdigit() || c == '.' || c == ':';
    let mut clean = String::new();
    let mut rest = out.as_str();
    while let Some(start) = rest.find(address) {
        let word = &rest[start..];
        let word = &word[..word.find(|c| !address(c)).unwrap_or(word.len())];
        // "1.2.3.4:443" ve cumle sonundaki nokta
        let bare = word.trim_end_matches(['.', ':']);
        let is_ip = |s: &str| s.parse::<std::net::IpAddr>().is_ok();
        let ip = is_ip(bare) || bare.rsplit_once(':').is_some_and(|(a, _)| a.contains('.') && is_ip(a));
        clean += &rest[..start];
        clean += if ip { "***" } else { word };
        rest = &rest[start + word.len()..];
    }
    clean + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_page_is_a_safe_address() {
        let url = issue_url("a&b=ç #1\n```", Lang::En);
        assert!(url.starts_with("https://github.com/") && url.contains("a%26b%3D%C3%A7%20%231%0A~~~"), "{url}");
        let long = issue_url(&"ş".repeat(9000), Lang::Tr);
        assert!(long.len() < 7100 && long.is_ascii() && long.ends_with("%0A%60%60%60%0A"));
    }

    #[test]
    fn shared_result_has_the_method_but_nothing_private() {
        let mut model = Model::new(|| {}, backend::Real);
        let settings = Settings { sites: vec!["gizli.com".into()], except: vec!["banka.com".into()], ..Settings::default() };
        model.share_open = true;
        assert!(!model.asks_share(&settings));
        for (outcome, asks) in [(Outcome::Found, true), (Outcome::NoneWorked, true), (Outcome::Offline, false), (Outcome::NotNeeded, false)] {
            model.finder = Some(Finder { outcome: Some(outcome), ..Finder::default() });
            assert_eq!(model.asks_share(&settings), asks, "{outcome:?}");
        }
        assert!(!model.asks_share(&Settings { ask_share: false, ..settings.clone() }));
        model.finder = Some(Finder {
            outcome: Some(Outcome::Found),
            results: vec![Tried { id: "record-mid", opened: 1, of: 3, missed: 0b110 }],
            before: vec![("discord.com".into(), None), ("www.roblox.com".into(), Some(Failure::Reset)), ("gizli.com".into(), Some(Failure::NoAnswer))],
            took: Some(Duration::from_millis(8300)),
            ..Finder::default()
        });
        model.log = "x".repeat(9000) + " host gizli.com banka.com 1.2.3.4";
        let report = share_report(&settings, &model);
        assert!(report.contains("\"Found\"") && report.contains("record-mid 1/3 (not www.roblox.com + own site)") && report.len() < 4000, "{report}");
        assert!(report.contains("www.roblox.com: reset") && report.contains("own site: no answer") && report.contains("\"seconds\": 8"), "{report}");
        assert!(["gizli", "banka", "1.2.3.4"].iter().all(|w| !report.contains(w)), "{report}");
    }

    #[test]
    fn reports_hide_addresses_and_sites() {
        let text = scrub("dst 162.159.1.1:443 src fe80::1 host cdn.discord.com v1.0.9 ports 50000-50100: ok.", &["discord.com".into()]);
        assert_eq!(text, "dst *** src *** host cdn.*** v1.0.9 ports 50000-50100: ok.");
    }
}
