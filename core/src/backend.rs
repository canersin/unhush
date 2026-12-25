//! Servisle konusan ve siteleri deneyen kisim. Arayuzde ayri is parcaciginda calisir; aramayi servis de kullanir.
use crate::{
    client,
    community::Served,
    config::{EngineConfig, ListMode},
    diagnose::{self, Finding},
    net::{self, Failure, Site, Via},
    presets::{self, Target},
    proto::{engine_port, proxy_port, Request, Response, ServiceError, Status},
    strategy::{self, quick, Strategy},
    system::{self, RootError},
    why::{self, Cause, Facts},
};
use std::{
    io,
    net::IpAddr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, RecvTimeoutError},
        Arc,
    },
    thread,
    time::Duration,
};

/// Dis dunya; testlerde sahtesi kullanilir.
pub trait World: Send + Sync + 'static {
    fn call(&self, request: &Request) -> io::Result<Response>;
    fn online(&self) -> bool {
        net::online()
    }
    fn resolve(&self, host: &str) -> Vec<IpAddr> {
        crate::dns::resolve(host)
    }
    fn resolve_all(&self, domains: &[String]) -> Vec<IpAddr> {
        net::resolve_all(domains, &["cdn.discordapp.com", "gateway.discord.gg", "apis.roblox.com", "clientsettingscdn.roblox.com"])
    }
    fn check(&self, host: &str, timeout: Duration, engine_on: bool, dns: bool) -> Site {
        net::check(host, timeout, proxy_port().filter(|_| engine_on), dns)
    }
    /// `engine`: None motor kapali, 0 olagan motor, 1'den sonrasi ayni anda calisan deneme motorlari
    fn check_at(&self, host: &str, ips: &[IpAddr], timeout: Duration, engine: Option<u8>) -> Result<(), Failure> {
        let via = match engine {
            None => Via::System,
            Some(0) => proxy_port().map_or(Via::System, Via::Proxy),
            Some(lane) => proxy_port().map_or(Via::Lane(lane), |_| Via::Proxy(engine_port(lane))),
        };
        net::check_at(host, ips, timeout, via)
    }
    /// Ayni anda kac yontem denenebilir
    fn lanes(&self) -> u8 {
        1
    }
    fn conflicts(&self) -> Vec<Finding> {
        diagnose::conflicts()
    }
    fn dead_dns(&self) -> bool {
        diagnose::dead_dns()
    }
    fn share(&self, report: &str) -> bool {
        crate::share::send(report)
    }
    fn send_problem(&self, report: &str) -> bool {
        crate::share::send_problem(report)
    }
    fn lists(&self) -> Option<Served> {
        crate::share::lists()
    }
    /// Bu saglayicida baskalarinda ise yarayanlar, en iyisi basta
    fn popular(&self) -> Vec<&'static str> {
        crate::share::popular()
    }
    /// `apps`: uygulama secilmis mi
    fn missing(&self, apps: bool) -> Option<system::Check> {
        system::missing(apps)
    }
    fn stop_program(&self, command: &[String]) -> Result<(), RootError> {
        system::stop_program(command)
    }
    fn reachable(&self, ip: IpAddr, timeout: Duration) -> bool {
        net::reachable(ip, timeout)
    }
}

pub struct Real;

impl World for Real {
    fn lanes(&self) -> u8 {
        net::lanes()
    }
    fn call(&self, request: &Request) -> io::Result<Response> {
        client::call(request)
    }
}

pub enum Command {
    Start(EngineConfig),
    Stop,
    Autostart(bool),
    Console(bool),
    NetworkChanged,
    /// Kullanici arama sonucunu yollamak istedi
    Share(String),
    /// Bir sitedeki sorunu bildir
    Problem(String),
    /// Topluluk listelerini getir
    Lists,
    Check {
        targets: Vec<Target>,
        timeout: Duration,
        dns: bool,
    },
    /// "Neden acilmiyor?" `searched`: son arama bir sey bulamadiysa derin olup olmadigi
    Explain {
        targets: Vec<Target>,
        timeout: Duration,
        dns: bool,
        apps: bool,
        searched: Option<bool>,
    },
    /// Cakisan programin servisini kapat
    StopProgram(Vec<String>),
    /// `was_on`: arama bir sey bulamazsa ya da birakilirsa ayni ayarla geri acilsin.
    /// `deep`: hizli listedekiler yerine derin aramanin birlesimleri denensin.
    Find {
        config: EngineConfig,
        timeout: Duration,
        was_on: bool,
        deep: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Found,
    NoneWorked,
    /// Siteler zaten aciliyor
    NotNeeded,
    /// Sitelerin adresine hic baglanilamiyor: paket yontemleri bunu asamaz
    IpBlocked,
    Offline,
    Cancelled,
}

#[derive(Debug, PartialEq)]
pub enum Event {
    /// None: servise ulasilamiyor
    Service(Option<Status>),
    /// Istenen is yapilamadi
    Failed(ServiceError),
    Site(usize, Site),
    /// Arama baslarken, hicbir yontem yokken: denenen adresler ve nasil kapandiklari
    Before(Vec<(String, Option<Failure>)>),
    Tried(Tried),
    /// Arama sonucunu etkilemis olabilecek programlar
    Conflicts(Vec<Finding>),
    Finished(Outcome, Option<&'static str>),
    Shared(bool),
    ProblemSent(bool),
    /// None: ulasilamadi
    Lists(Option<Served>),
    /// Aramanin sirasi
    Order(Vec<&'static str>),
    Explained(Cause),
    ProgramStopped(Result<(), RootError>),
}

/// Denenen bir strateji: kac siteden kaci acildi
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tried {
    pub id: &'static str,
    pub opened: u8,
    pub of: u8,
    /// Acilmayanlar: `Event::Before`'daki sirayla birer bit
    pub missed: u8,
}

/// Sirayla denenecekler
pub fn candidates(deep: bool) -> &'static [Strategy] {
    if deep {
        &strategy::all()[quick().len()..]
    } else {
        quick()
    }
}

struct Worker<W, E> {
    world: W,
    emit: E,
    cancel: Arc<AtomicBool>,
    last: Option<Option<Status>>,
    /// Gosterilen uyarilar
    conflicts: Vec<Finding>,
    ticks: u32,
}

pub fn run(world: impl World, commands: Receiver<Command>, cancel: Arc<AtomicBool>, emit: impl Fn(Event)) {
    let mut w = Worker { world, emit, cancel, last: None, conflicts: vec![], ticks: 0 };
    w.call(&Request::Status);
    loop {
        match commands.recv_timeout(Duration::from_secs(3)) {
            Ok(Command::Start(config)) => w.start(config),
            Ok(Command::Stop) => w.command(&Request::Stop),
            Ok(Command::Autostart(on)) => w.command(&Request::Autostart(on)),
            Ok(Command::Console(on)) => w.command(&Request::Console(on)),
            Ok(Command::NetworkChanged) => w.call(&Request::NetworkChanged),
            Ok(Command::Share(report)) => (w.emit)(Event::Shared(w.world.share(&report))),
            Ok(Command::Problem(report)) => (w.emit)(Event::ProblemSent(w.world.send_problem(&report))),
            Ok(Command::Lists) => (w.emit)(Event::Lists(w.world.lists())),
            Ok(Command::Check { targets, timeout, dns }) => {
                w.check(&targets, timeout, dns);
            }
            Ok(Command::Explain { targets, timeout, dns, apps, searched }) => w.explain(&targets, timeout, dns, apps, searched),
            Ok(Command::StopProgram(command)) => (w.emit)(Event::ProgramStopped(w.world.stop_program(&command))),
            Ok(Command::Find { config, timeout, was_on, deep }) => w.find(config, timeout, was_on, deep),
            Err(RecvTimeoutError::Timeout) => {
                w.call(&Request::Status);
                w.recheck_conflicts();
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

impl<W: World, E: Fn(Event)> Worker<W, E> {
    /// Kullanicinin istegi: sonucu, durum degismese de bildirilir.
    fn command(&mut self, request: &Request) {
        self.last = None;
        self.call(request);
    }

    fn call(&mut self, request: &Request) {
        let status = match self.world.call(request) {
            Ok(Ok(status)) => Some(status),
            Ok(Err(e)) => return (self.emit)(Event::Failed(e)),
            Err(_) => None,
        };
        if self.last.as_ref() != Some(&status) {
            self.last = Some(status.clone());
            (self.emit)(Event::Service(status));
        }
    }

    /// Kullanici gosterilen programi kapatinca uyari da kalksin. Listeye bakmak pahali olabilir: seyrek ve yalniz uyari varken.
    fn recheck_conflicts(&mut self) {
        self.ticks += 1;
        if !self.conflicts.is_empty() && self.ticks.is_multiple_of(4) {
            self.show_conflicts();
        }
    }

    fn show_conflicts(&mut self) {
        self.conflicts = self.world.conflicts();
        (self.emit)(Event::Conflicts(self.conflicts.clone()));
    }

    fn start(&mut self, mut config: EngineConfig) {
        fill_ips(&self.world, &mut config);
        self.command(&Request::Start(config));
    }

    fn check(&mut self, targets: &[Target], timeout: Duration, dns: bool) -> Vec<Site> {
        let on = matches!(&self.last, Some(Some(s)) if s.running);
        let world = &self.world;
        let sites = thread::scope(|s| {
            let jobs: Vec<_> = targets.iter().map(|t| s.spawn(|| world.check(&t.host, timeout, on, dns))).collect();
            let done = jobs.into_iter().enumerate().map(|(i, job)| {
                let site = job.join().unwrap_or(Site::Blocked);
                (self.emit)(Event::Site(i, site));
                site
            });
            done.collect()
        });
        if self.world.dead_dns() {
            self.show_conflicts();
        }
        sites
    }

    fn explain(&mut self, targets: &[Target], timeout: Duration, dns: bool, apps: bool, searched: Option<bool>) {
        self.call(&Request::Status);
        let sites = self.check(targets, timeout, dns);
        self.show_conflicts();
        let closed = |t: &Target| !self.world.resolve(&t.host).iter().any(|ip| self.world.reachable(*ip, timeout));
        let mut blocked = targets.iter().zip(&sites).filter(|(_, s)| **s == Site::Blocked).peekable();
        let facts = Facts {
            online: sites.contains(&Site::Open) || self.world.online(),
            status: self.last.clone().flatten(),
            ip_closed: blocked.peek().is_some() && blocked.all(|(t, _)| closed(t)),
            sites,
            conflicts: self.conflicts.clone(),
            missing: self.world.missing(apps),
            dns,
            searched,
        };
        (self.emit)(Event::Explained(why::cause(&facts)));
    }

    fn find(&mut self, mut config: EngineConfig, timeout: Duration, was_on: bool, deep: bool) {
        let previous = config.clone();
        let mut order: Vec<&'static Strategy> = if deep { vec![] } else { self.world.popular().into_iter().filter_map(strategy::find).collect() };
        // Calisan yontem once denenir: ancak daha iyisi bulunursa yerini birakir
        order.splice(..0, strategy::find(&config.strategy).filter(|_| was_on && !deep));
        let mut seen = std::collections::HashSet::new();
        order.retain(|s| seen.insert(s.id));
        for s in candidates(deep) {
            if !order.iter().any(|o| o.id == s.id) {
                order.push(s);
            }
        }
        (self.emit)(Event::Order(order.iter().map(|s| s.id).collect()));
        let search = Search {
            world: &self.world,
            timeout,
            order,
            stays_on: false,
            cancelled: &|| self.cancel.load(Ordering::Relaxed),
            before: &|b| (self.emit)(Event::Before(b)),
            tried: &|t| (self.emit)(Event::Tried(t)),
        };
        let (outcome, best) = match search.run(&mut config) {
            Ok((outcome, best)) => (outcome, best),
            Err(e) => {
                (self.emit)(Event::Failed(e));
                (Outcome::Cancelled, None)
            }
        };
        match best {
            Some(id) => {
                config.strategy = id.into();
                self.command(&Request::Start(config));
            }
            None if was_on => self.start(previous),
            None => self.command(&Request::Stop),
        }
        if matches!(outcome, Outcome::NoneWorked | Outcome::NotNeeded) {
            self.show_conflicts();
        }
        (self.emit)(Event::Finished(outcome, best));
    }
}

/// Secilen strateji IP listesi istiyorsa doldurur.
pub fn fill_ips(world: &impl World, config: &mut EngineConfig) {
    if strategy::find(&config.strategy).is_some_and(|s| s.needs_ips) {
        config.ips = world.resolve_all(&config.sites);
    }
}

/// Hepsini acan bir yontem bir kerelik sansla secilmesin: bu kadar tur daha denenir
const EXTRA_ROUNDS: usize = 7;
/// Bu kadar tur bozulan yontem icin daha fazla beklenmez
const MAX_MISSES: usize = 3;
/// Hicbiri kusursuz degilse, hepsini acan en cok bu kadar yontem karsilastirilir
const FINALISTS: usize = 3;
/// "Bunlar haric hepsi"nde yontem butun sitelere uygulanir: engelsizken acilan bu siteleri bozmamali.
/// Sunuculari birbirinden farkli, cok kullanilan siteler.
const BYSTANDERS: &[&str] = &["www.google.com", "www.whatsapp.com", "www.microsoft.com", "www.wikipedia.org", "www.amazon.com", "github.com"];

pub struct Search<'a, W> {
    pub world: &'a W,
    pub timeout: Duration,
    pub order: Vec<&'static Strategy>,
    /// Motor nasil olsa acik kalacak: agda engel yoksa da siteleri bozmayan bir ayar aranir
    pub stays_on: bool,
    pub cancelled: &'a (dyn Fn() -> bool + Sync),
    pub before: &'a dyn Fn(Vec<(String, Option<Failure>)>),
    pub tried: &'a dyn Fn(Tried),
}

impl<W: World> Search<'_, W> {
    /// Stratejileri kullanicinin siteleriyle dener. DNS engeline takilmamak icin sitelerin dogru IP'sine baglanir.
    /// Bitince motor durmus ya da deneme halindedir: kalici baslatmayi cagiran yapar. `config.ips` doldurulur.
    pub fn run(&self, config: &mut EngineConfig) -> Result<(Outcome, Option<&'static str>), ServiceError> {
        if !self.world.online() {
            return Ok((Outcome::Offline, None));
        }
        let hosts: Vec<(String, Vec<IpAddr>)> = presets::targets(&config.sites)
            .into_iter()
            .map(|t| (self.world.resolve(&t.host), t.host))
            .filter(|(ips, _)| !ips.is_empty())
            .map(|(ips, host)| (host, ips))
            .collect();
        if hosts.is_empty() {
            return Ok((Outcome::Offline, None));
        }
        // Servise ulasilamamasi ayrica durum olayiyla gorunur
        match self.world.call(&Request::Stop) {
            Ok(Ok(_)) => {}
            Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
            Ok(Err(e)) => return Err(e),
        }
        let before = Probe { world: self.world, timeout: self.timeout, hosts: &hosts, base: 0 }.once(&hosts, None);
        (self.before)(hosts.iter().zip(&before).map(|((h, _), r)| (h.clone(), r.err())).collect());
        let mut base = opened(&before);
        if base as usize == hosts.len() {
            if !self.stays_on {
                return Ok((Outcome::NotNeeded, None));
            }
            base -= 1; // yalniz hepsini acan yeterlidir
        }
        // Acilmayanlarin hicbirine TCP bile kurulamiyorsa engel IP duzeyindedir
        let mut closed = hosts.iter().zip(&before).filter(|(_, r)| r.is_err()).peekable();
        if closed.peek().is_some() && closed.all(|((_, ips), _)| !ips.iter().any(|ip| self.world.reachable(*ip, self.timeout))) {
            return Ok((Outcome::IpBlocked, None));
        }
        config.ips = self.world.resolve_all(&config.sites);
        let probe = Probe { world: self.world, timeout: self.timeout, hosts: &hosts, base };
        let bystanders = self.bystanders(config, &probe);
        // Motorsuz acilan bir siteyi kapatan yontem, kac site acarsa acsin secilmez
        let spoils = |sites: &Sites| before.iter().zip(sites).any(|(b, now)| b.is_ok() && now.is_err());
        // Iyiden kotuye; esitse once denenen
        let mut good: Vec<(Score, &'static str)> = vec![];
        let mut finalists = 0;
        // Kusursuz ve zararsiz bir yontem bulundu
        let mut clean = false;
        let mut lanes = usize::from(self.world.lanes().max(1));
        let mut rest = self.order.clone();
        // Listenin basi en umutlu yontemdir ve cogu agda tutar: once o tek basina denenir, tutmazsa gruplara gecilir
        let mut first = true;
        while !rest.is_empty() {
            if (self.cancelled)() {
                return Ok((Outcome::Cancelled, None));
            }
            let group: Vec<_> = rest.drain(..if first { 1 } else { lanes.min(rest.len()) }).collect();
            first = false;
            let together = group.len() > 1;
            config.strategy = group[0].id.into();
            let request = if together { Request::TryMany(config.clone(), group.iter().map(|s| s.id.into()).collect()) } else { Request::Try(config.clone()) };
            let results = match self.world.call(&request) {
                Ok(Ok(_)) if together => probe.group(group.len(), self.cancelled),
                Ok(Ok(_)) => vec![Some(probe.measure(0, self.cancelled))],
                Ok(Err(e @ (ServiceError::Config(_) | ServiceError::EngineMissing(_)))) => return Err(e),
                Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
                // Eski servis, ya da motorlar burada yan yana calisamiyor
                Ok(Err(_)) if together => {
                    lanes = 1;
                    rest.splice(..0, group);
                    continue;
                }
                // Ayar ya da servis hatasi stratejiyle ilgili degil: aramayi surdurmek anlamsiz
                Ok(Err(e @ (ServiceError::Rules(_) | ServiceError::BadRequest))) => return Err(e),
                Ok(Err(_)) => vec![Some((vec![Err(Failure::NoConnection); hosts.len()], 0))],
            };
            let mut unfinished = vec![];
            for (i, (s, result)) in group.into_iter().zip(results).enumerate() {
                let engine = if together { i as u8 + 1 } else { 0 };
                let Some((sites, steady)) = result else {
                    unfinished.push(s);
                    continue;
                };
                let opened = opened(&sites);
                let missed = sites.iter().enumerate().fold(0, |bits, (i, r)| bits | u8::from(r.is_err()) << i);
                (self.tried)(Tried { id: s.id, opened, of: hosts.len() as u8, missed });
                if opened <= base || spoils(&sites) {
                    continue;
                }
                let harm = probe.harm(&bystanders, engine);
                // Bozdugundan cogunu acmali
                if opened > base + harm {
                    good.push(((opened - harm, steady), s.id));
                    clean |= harm == 0 && steady == EXTRA_ROUNDS;
                    finalists += usize::from(harm == 0 && opened as usize == hosts.len());
                }
            }
            // Kusursuz bulunan tek basina tutmazsa yarim kalanlar yeniden denenir
            rest.splice(..0, unfinished);
            good.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
            let enough = clean || finalists >= FINALISTS;
            if !(enough || rest.is_empty()) {
                continue;
            }
            // Yan yana denenirken tutan, tek basina ve olagan kurallarla da tutmali
            while let (true, Some(((n, _), id))) = (self.world.lanes() > 1, good.first().copied()) {
                if !together && config.strategy == id {
                    break; // zaten tek basina denendi
                }
                config.strategy = id.into();
                match self.world.call(&Request::Try(config.clone())) {
                    Ok(Ok(_)) if opened(&probe.rounds(0, self.cancelled)) >= n => break,
                    Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
                    _ if (self.cancelled)() => return Ok((Outcome::Cancelled, None)),
                    _ => {}
                }
                good.remove(0);
                (finalists, clean) = (0, false);
            }
            if !good.is_empty() {
                break;
            }
        }
        Ok(match good.first() {
            Some((_, id)) => (Outcome::Found, Some(*id)),
            None if !self.world.online() => (Outcome::Offline, None),
            None => (Outcome::NoneWorked, None),
        })
    }
}

impl<W: World> Search<'_, W> {
    /// Yontem listede olmayan sitelere de uygulanacaksa: simdi, motorsuz acilanlar
    fn bystanders(&self, config: &EngineConfig, probe: &Probe<W>) -> Vec<(String, Vec<IpAddr>)> {
        if config.list_mode == ListMode::Only {
            return vec![];
        }
        let hosts: Vec<_> = BYSTANDERS.iter().map(|h| (h.to_string(), self.world.resolve(h))).filter(|(_, ips)| !ips.is_empty()).collect();
        let open = probe.once(&hosts, None);
        hosts.into_iter().zip(open).filter(|(_, r)| r.is_ok()).map(|(h, _)| h).collect()
    }
}

/// Denemeyi yarida birakmak gerekiyor mu
type Stop<'a> = &'a (dyn Fn() -> bool + Sync);
type Sites = Vec<Result<(), Failure>>;
/// (acilan eksi bozulan site, uzun denemede tutan tur): buyuk olan iyidir
type Score = (u8, usize);

fn opened(sites: &[Result<(), Failure>]) -> u8 {
    sites.iter().filter(|r| r.is_ok()).count() as u8
}

/// Calisan bir motoru sitelerle sinar. `engine`: `World::check_at`taki gibi
struct Probe<'a, W> {
    world: &'a W,
    timeout: Duration,
    hosts: &'a [(String, Vec<IpAddr>)],
    /// Motorsuz acilanlar: yontem bundan cogunu acmali
    base: u8,
}

impl<W: World> Probe<'_, W> {
    fn once(&self, hosts: &[(String, Vec<IpAddr>)], engine: Option<u8>) -> Sites {
        let (world, timeout) = (self.world, self.timeout);
        thread::scope(|s| {
            let jobs: Vec<_> = hosts.iter().map(|(h, ips)| s.spawn(move || world.check_at(h, ips, timeout, engine))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(Err(Failure::NoConnection))).collect()
        })
    }

    /// Sans eseri acilan secilmesin: uc turda da acilan siteler sayilir. Acilmayan yeniden denenmez, sonucu degismez.
    fn rounds(&self, engine: u8, stop: Stop) -> Sites {
        let mut ok = self.once(self.hosts, Some(engine));
        for _ in 0..2 {
            if opened(&ok) > self.base && !stop() {
                let left: Vec<_> = self.hosts.iter().zip(&ok).filter(|(_, r)| r.is_ok()).map(|(h, _)| h.clone()).collect();
                let again = self.once(&left, Some(engine));
                ok.iter_mut().filter(|r| r.is_ok()).zip(again).for_each(|(r, new)| *r = new);
            }
        }
        ok
    }

    /// Kac site bozuldu. Bir kerelik aksama sayilmaz.
    fn harm(&self, bystanders: &[(String, Vec<IpAddr>)], engine: u8) -> u8 {
        let first = self.once(bystanders, Some(engine));
        let left: Vec<_> = bystanders.iter().zip(first).filter(|(_, r)| r.is_err()).map(|(h, _)| h.clone()).collect();
        left.len() as u8 - opened(&self.once(&left, Some(engine)))
    }

    fn measure(&self, engine: u8, stop: Stop) -> (Sites, usize) {
        let ok = self.rounds(engine, stop);
        let steady = if opened(&ok) as usize == self.hosts.len() { self.steady(engine, stop) } else { 0 };
        (ok, steady)
    }

    /// Yan yana calisan motorlarin hepsi. Biri kusursuz cikinca otekiler beklenmez; denemesi yarim kalan None'dur.
    fn group(&self, lanes: usize, cancelled: Stop) -> Vec<Option<(Sites, usize)>> {
        let found = AtomicBool::new(false);
        let one = &|lane| {
            let cut = AtomicBool::new(false);
            let result = self.measure(lane, &|| {
                let stop = found.load(Ordering::Relaxed) || cancelled();
                cut.fetch_or(stop, Ordering::Relaxed);
                stop
            });
            let perfect = result.1 == EXTRA_ROUNDS;
            found.fetch_or(perfect, Ordering::Relaxed);
            (perfect || !cut.into_inner()).then_some(result)
        };
        thread::scope(|s| {
            let jobs: Vec<_> = (1..=lanes).map(|lane| s.spawn(move || one(lane as u8))).collect();
            jobs.into_iter().map(|j| j.join().ok().flatten()).collect()
        })
    }

    /// Butun sitelerin acildigi tur sayisi. Buyuk sitelerin birden cok adresi var: her turda sirayla baskasi denenir.
    fn steady(&self, engine: u8, stop: Stop) -> usize {
        let mut hosts = self.hosts.to_vec();
        let (mut good, mut missed) = (0, 0);
        while good + missed < EXTRA_ROUNDS && missed < MAX_MISSES && !stop() {
            hosts.iter_mut().for_each(|(_, ips)| ips.rotate_left(1));
            match self.once(&hosts, Some(engine)).iter().all(Result::is_ok) {
                true => good += 1,
                false => missed += 1,
            }
        }
        good
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicUsize, Mutex};

    /// Motor kapaliyken engelli mi, hangi yontem siteleri hic acmaz
    #[derive(Default)]
    struct Net {
        blocked: bool,
        breaks: &'static str,
        /// Arada bir bozulan
        flaky: &'static str,
        asked: AtomicUsize,
        now: Mutex<String>,
    }

    impl World for Net {
        fn call(&self, request: &Request) -> io::Result<Response> {
            if let Request::Try(c) | Request::Start(c) = request {
                *self.now.lock().unwrap() = c.strategy.clone();
            }
            Ok(Ok(Status::default()))
        }
        fn online(&self) -> bool {
            true
        }
        fn resolve(&self, _: &str) -> Vec<IpAddr> {
            vec![[1, 1, 1, 1].into()]
        }
        fn resolve_all(&self, _: &[String]) -> Vec<IpAddr> {
            vec![]
        }
        fn check_at(&self, _: &str, _: &[IpAddr], _: Duration, engine: Option<u8>) -> Result<(), Failure> {
            let now = self.now.lock().unwrap();
            if engine.is_none() {
                return if self.blocked { Err(Failure::Reset) } else { Ok(()) };
            }
            // Ilk uc tur (uc site) tutar, sonra arada bir bozulur
            let slips = *now == self.flaky && matches!(self.asked.fetch_add(1, Ordering::Relaxed), n if n >= 9 && n % 5 == 0);
            if *now != self.breaks && !slips {
                Ok(())
            } else {
                Err(Failure::Reset)
            }
        }
    }

    #[test]
    fn a_running_engine_is_repaired_even_without_a_block() {
        // Bir kez alinir: baska testler motoru degistirebilir
        let order: Vec<_> = quick().iter().collect();
        let world = Net { breaks: order[0].id, ..Net::default() };
        let run = |stays_on| {
            let search = Search {
                world: &world,
                timeout: Duration::from_secs(1),
                order: order.clone(),
                stays_on,
                cancelled: &|| false,
                before: &|_| {},
                tried: &|_| {},
            };
            search.run(&mut crate::settings::Settings::default().engine_config()).unwrap()
        };
        assert_eq!(run(false), (Outcome::NotNeeded, None));
        assert_eq!(run(true), (Outcome::Found, Some(order[1].id)));
    }

    /// Yontemlerin hangi siteyi bozdugu: (yontem, site)
    struct Spoil {
        spoils: Vec<(&'static str, &'static str)>,
        now: Mutex<String>,
    }

    impl World for Spoil {
        fn call(&self, request: &Request) -> io::Result<Response> {
            if let Request::Try(c) | Request::Start(c) = request {
                *self.now.lock().unwrap() = c.strategy.clone();
            }
            Ok(Ok(Status::default()))
        }
        fn online(&self) -> bool {
            true
        }
        fn resolve(&self, _: &str) -> Vec<IpAddr> {
            vec![[1, 1, 1, 1].into()]
        }
        fn resolve_all(&self, _: &[String]) -> Vec<IpAddr> {
            vec![]
        }
        fn popular(&self) -> Vec<&'static str> {
            vec![]
        }
        fn conflicts(&self) -> Vec<Finding> {
            vec![]
        }
        fn check_at(&self, host: &str, _: &[IpAddr], _: Duration, engine: Option<u8>) -> Result<(), Failure> {
            let bad = match engine {
                None => host.starts_with("blocked"),
                Some(_) => self.spoils.contains(&(self.now.lock().unwrap().as_str(), host)),
            };
            if bad {
                Err(Failure::Reset)
            } else {
                Ok(())
            }
        }
    }

    #[test]
    fn a_method_that_breaks_open_sites_is_not_chosen() {
        let order: Vec<_> = quick().iter().collect();
        let run = |mode, spoils: Vec<(&'static str, &'static str)>| {
            let sites = ["blocked-1.com", "blocked-2.com", "blocked-3.com", "open.com"].map(String::from).to_vec();
            let mut config = crate::settings::Settings { list_mode: mode, sites, ..Default::default() }.engine_config();
            let world = Spoil { spoils, now: Mutex::default() };
            let search = Search {
                world: &world,
                timeout: Duration::from_secs(1),
                order: order.clone(),
                stays_on: false,
                cancelled: &|| false,
                before: &|_| {},
                tried: &|_| {},
            };
            search.run(&mut config).unwrap()
        };
        // 3/4 acar ama onceden acilan siteyi kapatir; otekiler hicbir seyi acmaz
        let useless = |i: usize| ["blocked-1.com", "blocked-2.com", "blocked-3.com"].map(|h| (order[i].id, h));
        let none: Vec<_> = (1..order.len()).flat_map(useless).chain([(order[0].id, "open.com")]).collect();
        assert_eq!(run(ListMode::Only, none), (Outcome::NoneWorked, None));
        // Listede olmayan bir siteyi bozan, yalniz "bunlar haric hepsi"nde elenir
        let whatsapp = vec![(order[0].id, "www.whatsapp.com")];
        assert_eq!(run(ListMode::Only, whatsapp.clone()), (Outcome::Found, Some(order[0].id)));
        assert_eq!(run(ListMode::Except, whatsapp), (Outcome::Found, Some(order[1].id)));
    }

    #[test]
    fn the_running_method_is_tried_first() {
        let current = quick()[4].id;
        let world = Spoil { spoils: vec![], now: Mutex::default() };
        let config = crate::settings::Settings { strategy: current.into(), sites: vec!["blocked.com".into()], ..Default::default() }.engine_config();
        let (send, commands) = std::sync::mpsc::channel();
        send.send(Command::Find { config, timeout: Duration::from_secs(1), was_on: true, deep: false }).unwrap();
        drop(send);
        let found = Mutex::new(None);
        super::run(world, commands, Arc::default(), |e| {
            if let Event::Finished(_, best) = e {
                *found.lock().unwrap() = best;
            }
        });
        assert_eq!(found.into_inner().unwrap(), Some(current));
    }

    #[test]
    fn a_steady_method_beats_one_that_works_now_and_then() {
        let order: Vec<_> = quick().iter().collect();
        let run = |world: Net| {
            let tried = std::cell::RefCell::new(vec![]);
            let search = Search {
                world: &world,
                timeout: Duration::from_secs(1),
                order: order.clone(),
                stays_on: false,
                cancelled: &|| false,
                before: &|_| {},
                tried: &|t| tried.borrow_mut().push(t.id),
            };
            let found = search.run(&mut crate::settings::Settings::default().engine_config()).unwrap();
            (found, tried.into_inner().len())
        };
        let flaky = Net { blocked: true, flaky: order[0].id, ..Net::default() };
        assert_eq!(run(flaky), ((Outcome::Found, Some(order[1].id)), 2));
        // Ilki kusursuzsa arama uzamaz
        assert_eq!(run(Net { blocked: true, ..Net::default() }), ((Outcome::Found, Some(order[0].id)), 1));
    }

    /// Yan yana deneme: 1'den baslayan serit, o sirada denenen yontem
    #[derive(Default)]
    struct Lanes {
        works: &'static str,
        /// Yan yana tutuyor gorunup tek basina tutmayan
        only_together: &'static str,
        old_service: bool,
        now: Mutex<Vec<String>>,
        calls: Mutex<Vec<usize>>,
    }

    impl World for Lanes {
        fn call(&self, request: &Request) -> io::Result<Response> {
            let ids = match request {
                Request::TryMany(..) if self.old_service => return Ok(Err(ServiceError::BadRequest)),
                Request::TryMany(_, ids) => ids.clone(),
                Request::Try(c) => vec![c.strategy.clone()],
                _ => return Ok(Ok(Status::default())),
            };
            self.calls.lock().unwrap().push(ids.len());
            *self.now.lock().unwrap() = ids;
            Ok(Ok(Status::default()))
        }
        fn online(&self) -> bool {
            true
        }
        fn resolve(&self, _: &str) -> Vec<IpAddr> {
            vec![[1, 1, 1, 1].into()]
        }
        fn resolve_all(&self, _: &[String]) -> Vec<IpAddr> {
            vec![]
        }
        fn reachable(&self, _: IpAddr, _: Duration) -> bool {
            true
        }
        fn lanes(&self) -> u8 {
            4
        }
        fn check_at(&self, _: &str, _: &[IpAddr], _: Duration, engine: Option<u8>) -> Result<(), Failure> {
            let Some(lane) = engine else { return Err(Failure::Reset) };
            let now = self.now.lock().unwrap()[usize::from(lane.saturating_sub(1))].clone();
            (now == self.works || (lane > 0 && now == self.only_together)).then_some(()).ok_or(Failure::Reset)
        }
    }

    #[test]
    fn methods_are_tried_side_by_side_and_the_winner_again_alone() {
        let order: Vec<_> = quick().iter().collect();
        let run = |world: Lanes| {
            let tried = std::cell::RefCell::new(vec![]);
            let search = Search {
                world: &world,
                timeout: Duration::from_secs(1),
                order: order.clone(),
                stays_on: false,
                cancelled: &|| false,
                before: &|_| {},
                tried: &|t| tried.borrow_mut().push((t.id, t.opened == t.of)),
            };
            let found = search.run(&mut crate::settings::Settings::default().engine_config()).unwrap();
            (found, tried.into_inner(), world.calls.into_inner().unwrap())
        };
        let (found, tried, calls) = run(Lanes { works: order[5].id, ..Lanes::default() });
        assert_eq!(found, (Outcome::Found, Some(order[5].id)));
        assert_eq!(tried.iter().map(|t| t.0).collect::<Vec<_>>(), order[..9].iter().map(|s| s.id).collect::<Vec<_>>(), "sira korunur");
        assert!(tried.iter().all(|(id, all)| *all == (*id == order[5].id)), "sonuclar seritlere karismaz");
        assert_eq!(calls, [1, 4, 4, 1]);

        let (found, _, calls) = run(Lanes { works: order[0].id, ..Lanes::default() });
        assert_eq!((found.1, calls), (Some(order[0].id), vec![1]), "ilk yontem tutarsa otekiler hic acilmaz");

        let (found, _, calls) = run(Lanes { works: order[6].id, only_together: order[1].id, ..Lanes::default() });
        assert_eq!((found.1, calls), (Some(order[6].id), vec![1, 4, 1, 4, 1]), "tek basina tutmayan secilmez");

        let (found, ..) = run(Lanes { works: order[3].id, only_together: order[1].id, ..Lanes::default() });
        assert_eq!(found.1, Some(order[3].id), "ayni grupta yarim kalan yeniden denenir");

        let (found, _, calls) = run(Lanes { works: order[2].id, old_service: true, ..Lanes::default() });
        assert_eq!((found.1, calls), (Some(order[2].id), vec![1, 1, 1]), "eski servisle tek tek");

        assert_eq!(run(Lanes::default()).0, (Outcome::NoneWorked, None));
    }
}
