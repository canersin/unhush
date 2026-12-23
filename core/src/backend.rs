//! Servisle konusan ve siteleri deneyen kisim. Arayuzde ayri is parcaciginda calisir; aramayi servis de kullanir.
use crate::{
    client,
    config::EngineConfig,
    diagnose::{self, Finding},
    net::{self, Site},
    presets::{self, Target},
    proto::{Request, Response, ServiceError, Status, PROXY_PORT},
    strategy::{self, Strategy, STRATEGIES},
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
        net::resolve_all(domains, &["cdn.discordapp.com", "gateway.discord.gg", "apis.roblox.com"])
    }
    fn check(&self, host: &str, timeout: Duration, engine_on: bool, dns: bool) -> Site {
        net::check(host, timeout, PROXY_PORT.filter(|_| engine_on), dns)
    }
    fn check_at(&self, host: &str, ips: &[IpAddr], timeout: Duration, engine_on: bool) -> bool {
        net::check_at(host, ips, timeout, PROXY_PORT.filter(|_| engine_on))
    }
    fn conflicts(&self) -> Vec<Finding> {
        diagnose::conflicts()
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
    Check {
        targets: Vec<Target>,
        timeout: Duration,
        dns: bool,
    },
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
    Tried(Tried),
    /// Arama sonucunu etkilemis olabilecek programlar
    Conflicts(Vec<Finding>),
    Finished(Outcome, Option<&'static str>),
}

/// Denenen bir strateji: kac siteden kaci acildi
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tried {
    pub id: &'static str,
    pub opened: u8,
    pub of: u8,
}

/// Sirayla denenecekler
pub fn candidates(deep: bool) -> &'static [Strategy] {
    if deep {
        &strategy::all()[STRATEGIES.len()..]
    } else {
        STRATEGIES
    }
}

struct Worker<W, E> {
    world: W,
    emit: E,
    cancel: Arc<AtomicBool>,
    last: Option<Option<Status>>,
}

pub fn run(world: impl World, commands: Receiver<Command>, cancel: Arc<AtomicBool>, emit: impl Fn(Event)) {
    let mut w = Worker { world, emit, cancel, last: None };
    w.call(&Request::Status);
    loop {
        match commands.recv_timeout(Duration::from_secs(3)) {
            Ok(Command::Start(config)) => w.start(config),
            Ok(Command::Stop) => w.command(&Request::Stop),
            Ok(Command::Autostart(on)) => w.command(&Request::Autostart(on)),
            Ok(Command::Check { targets, timeout, dns }) => w.check(&targets, timeout, dns),
            Ok(Command::Find { config, timeout, was_on, deep }) => w.find(config, timeout, was_on, deep),
            Err(RecvTimeoutError::Timeout) => w.call(&Request::Status),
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

    fn start(&mut self, mut config: EngineConfig) {
        fill_ips(&self.world, &mut config);
        self.command(&Request::Start(config));
    }

    fn check(&mut self, targets: &[Target], timeout: Duration, dns: bool) {
        let on = matches!(&self.last, Some(Some(s)) if s.running);
        let world = &self.world;
        thread::scope(|s| {
            let jobs: Vec<_> = targets.iter().map(|t| s.spawn(|| world.check(&t.host, timeout, on, dns))).collect();
            for (i, job) in jobs.into_iter().enumerate() {
                (self.emit)(Event::Site(i, job.join().unwrap_or(Site::Blocked)));
            }
        });
    }

    fn find(&mut self, mut config: EngineConfig, timeout: Duration, was_on: bool, deep: bool) {
        let previous = config.clone();
        let search = Search {
            world: &self.world,
            timeout,
            order: candidates(deep).iter().collect(),
            cancelled: &|| self.cancel.load(Ordering::Relaxed),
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
            (self.emit)(Event::Conflicts(self.world.conflicts()));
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

pub struct Search<'a, W> {
    pub world: &'a W,
    pub timeout: Duration,
    pub order: Vec<&'static Strategy>,
    pub cancelled: &'a dyn Fn() -> bool,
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
        let total = |v: &[bool]| v.iter().filter(|ok| **ok).count() as u8;
        // Servise ulasilamamasi ayrica durum olayiyla gorunur
        match self.world.call(&Request::Stop) {
            Ok(Ok(_)) => {}
            Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
            Ok(Err(e)) => return Err(e),
        }
        let before = self.probe(&hosts, false);
        let base = total(&before);
        if base as usize == hosts.len() {
            return Ok((Outcome::NotNeeded, None));
        }
        // Acilmayanlarin hicbirine TCP bile kurulamiyorsa engel IP duzeyindedir
        let mut closed = hosts.iter().zip(&before).filter(|(_, open)| !**open);
        if closed.all(|((_, ips), _)| !ips.iter().any(|ip| self.world.reachable(*ip, self.timeout))) {
            return Ok((Outcome::IpBlocked, None));
        }
        config.ips = self.world.resolve_all(&config.sites);
        let mut best: Option<(u8, &'static str)> = None;
        for s in &self.order {
            if (self.cancelled)() {
                return Ok((Outcome::Cancelled, None));
            }
            config.strategy = s.id.into();
            let opened = match self.world.call(&Request::Try(config.clone())) {
                Ok(Ok(_)) => {
                    let mut ok = self.probe(&hosts, true);
                    // Sans eseri acilan secilmesin: uc turda da acilan siteler sayilir
                    for _ in 0..2 {
                        if total(&ok) > base && !(self.cancelled)() {
                            ok = ok.iter().zip(self.probe(&hosts, true)).map(|(a, b)| *a && b).collect();
                        }
                    }
                    total(&ok)
                }
                // Ayar ya da servis hatasi stratejiyle ilgili degil: aramayi surdurmek anlamsiz
                Ok(Err(e @ (ServiceError::Config(_) | ServiceError::EngineMissing(_) | ServiceError::Rules(_) | ServiceError::BadRequest))) => return Err(e),
                Ok(Err(ServiceError::Superseded)) | Err(_) => return Ok((Outcome::Cancelled, None)),
                Ok(Err(_)) => 0,
            };
            (self.tried)(Tried { id: s.id, opened, of: hosts.len() as u8 });
            if opened > base && best.is_none_or(|(n, _)| opened > n) {
                best = Some((opened, s.id));
            }
            if opened as usize == hosts.len() {
                break;
            }
        }
        Ok(match best {
            Some((_, id)) => (Outcome::Found, Some(id)),
            None if !self.world.online() => (Outcome::Offline, None),
            None => (Outcome::NoneWorked, None),
        })
    }

    fn probe(&self, hosts: &[(String, Vec<IpAddr>)], on: bool) -> Vec<bool> {
        let (world, timeout) = (self.world, self.timeout);
        thread::scope(|s| {
            let jobs: Vec<_> = hosts.iter().map(|(h, ips)| s.spawn(move || world.check_at(h, ips, timeout, on))).collect();
            jobs.into_iter().map(|j| j.join().unwrap_or(false)).collect()
        })
    }
}
