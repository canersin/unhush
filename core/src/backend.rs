//! Servisle konusan ve siteleri deneyen kisim. Arayuzde ayri is parcaciginda calisir; aramayi servis de kullanir.
use crate::{
    client,
    config::EngineConfig,
    diagnose::{self, Finding},
    net::{self, Failure, Site},
    presets::{self, Target},
    proto::{proxy_port, Request, Response, ServiceError, Status},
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
    fn check_at(&self, host: &str, ips: &[IpAddr], timeout: Duration, engine_on: bool) -> Result<(), Failure> {
        net::check_at(host, ips, timeout, proxy_port().filter(|_| engine_on))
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
    /// Bu saglayicida baskalarinda ise yarayanlar, en iyisi basta
    fn popular(&self) -> Vec<&'static str> {
        crate::share::popular()
    }
    fn missing(&self) -> Option<system::Check> {
        system::missing()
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
    fn call(&self, request: &Request) -> io::Result<Response> {
        client::call(request)
    }
}

pub enum Command {
    Start(EngineConfig),
    Stop,
    Autostart(bool),
    NetworkChanged,
    /// Kullanici arama sonucunu yollamak istedi
    Share(String),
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
            Ok(Command::NetworkChanged) => w.call(&Request::NetworkChanged),
            Ok(Command::Share(report)) => (w.emit)(Event::Shared(w.world.share(&report))),
            Ok(Command::Check { targets, timeout, dns }) => {
                w.check(&targets, timeout, dns);
            }
            Ok(Command::Explain { targets, timeout, dns, searched }) => w.explain(&targets, timeout, dns, searched),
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

    fn explain(&mut self, targets: &[Target], timeout: Duration, dns: bool, searched: Option<bool>) {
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
            missing: self.world.missing(),
            dns,
            searched,
        };
        (self.emit)(Event::Explained(why::cause(&facts)));
    }

    fn find(&mut self, mut config: EngineConfig, timeout: Duration, was_on: bool, deep: bool) {
        let previous = config.clone();
        let mut order: Vec<&'static Strategy> = if deep { vec![] } else { self.world.popular().into_iter().filter_map(strategy::find).collect() };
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

pub struct Search<'a, W> {
    pub world: &'a W,
    pub timeout: Duration,
    pub order: Vec<&'static Strategy>,
    /// Motor nasil olsa acik kalacak: agda engel yoksa da siteleri bozmayan bir ayar aranir
    pub stays_on: bool,
    pub cancelled: &'a dyn Fn() -> bool,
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
        let total = |v: &[Result<(), Failure>]| v.iter().filter(|r| r.is_ok()).count() as u8;
        // Servise ulasilamamasi ayrica durum olayiyla gorunur
        match self.world.call(&Request::Stop) {
            Ok(Ok(_)) => {}
            Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
            Ok(Err(e)) => return Err(e),
        }
        let before = self.probe(&hosts, false);
        (self.before)(hosts.iter().zip(&before).map(|((h, _), r)| (h.clone(), r.err())).collect());
        let mut base = total(&before);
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
        // (acilan site, uzun denemede tutan tur) buyuk olan iyidir
        let mut best: Option<((u8, usize), &'static str)> = None;
        let mut finalists = 0;
        for s in &self.order {
            if (self.cancelled)() {
                return Ok((Outcome::Cancelled, None));
            }
            config.strategy = s.id.into();
            let result = match self.world.call(&Request::Try(config.clone())) {
                Ok(Ok(_)) => {
                    let mut ok = self.probe(&hosts, true);
                    // Sans eseri acilan secilmesin: uc turda da acilan siteler sayilir
                    for _ in 0..2 {
                        if total(&ok) > base && !(self.cancelled)() {
                            ok = ok.iter().zip(self.probe(&hosts, true)).map(|(a, b)| a.and(b)).collect();
                        }
                    }
                    ok
                }
                // Ayar ya da servis hatasi stratejiyle ilgili degil: aramayi surdurmek anlamsiz
                Ok(Err(e @ (ServiceError::Config(_) | ServiceError::EngineMissing(_) | ServiceError::Rules(_) | ServiceError::BadRequest))) => return Err(e),
                Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
                Ok(Err(_)) => vec![Err(Failure::NoConnection); hosts.len()],
            };
            let opened = total(&result);
            let missed = result.iter().enumerate().fold(0, |bits, (i, r)| bits | u8::from(r.is_err()) << i);
            (self.tried)(Tried { id: s.id, opened, of: hosts.len() as u8, missed });
            let full = opened as usize == hosts.len();
            let steady = if full { self.steady(&hosts) } else { 0 };
            if opened > base && best.is_none_or(|(n, _)| (opened, steady) > n) {
                best = Some(((opened, steady), s.id));
            }
            finalists += usize::from(full);
            if steady == EXTRA_ROUNDS || finalists == FINALISTS {
                break;
            }
        }
        Ok(match best {
            Some((_, id)) => (Outcome::Found, Some(id)),
            None if !self.world.online() => (Outcome::Offline, None),
            None => (Outcome::NoneWorked, None),
        })
    }

    /// Butun sitelerin acildigi tur sayisi. Buyuk sitelerin birden cok adresi var: her turda sirayla baskasi denenir.
    fn steady(&self, hosts: &[(String, Vec<IpAddr>)]) -> usize {
        let mut hosts = hosts.to_vec();
        let (mut good, mut missed) = (0, 0);
        while good + missed < EXTRA_ROUNDS && missed < MAX_MISSES && !(self.cancelled)() {
            hosts.iter_mut().for_each(|(_, ips)| ips.rotate_left(1));
            match self.probe(&hosts, true).iter().all(Result::is_ok) {
                true => good += 1,
                false => missed += 1,
            }
        }
        good
    }

    fn probe(&self, hosts: &[(String, Vec<IpAddr>)], on: bool) -> Vec<Result<(), Failure>> {
        let (world, timeout) = (self.world, self.timeout);
        thread::scope(|s| {
            let jobs: Vec<_> = hosts.iter().map(|(h, ips)| s.spawn(move || world.check_at(h, ips, timeout, on))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(Err(Failure::NoConnection))).collect()
        })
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
        fn check_at(&self, _: &str, _: &[IpAddr], _: Duration, on: bool) -> Result<(), Failure> {
            let now = self.now.lock().unwrap();
            if !on {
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
}
