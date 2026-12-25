//! Motorun durumu. Butun istekler tek is parcaciginda sirayla islenir; kilit gerekmez.
use crate::{
    adapt::{self, Shared},
    platform, Options,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    fs, io,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        atomic::Ordering::SeqCst,
        mpsc::{Receiver, RecvTimeoutError, Sender},
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use unhush_core::{
    config::{AppMode, EngineConfig, ListMode},
    proto::{Request, Response, ServiceError, Status},
    strategy::Strategy,
};

#[allow(clippy::large_enum_variant)] // istekler tek tek islenir, kuyrukta birikmez
pub enum Msg {
    /// `adapting`: istek kullanicidan degil, servisin kendi aramasindan; aramanin basladigi andaki sayac
    Request { request: Request, adapting: Option<u64>, reply: Sender<Response> },
    #[cfg(not(feature = "vpn"))]
    Shutdown,
}

/// Bir istegi motorun is parcacigina yollar, yanitini bekler.
pub fn ask(engine: &Sender<Msg>, request: Request, adapting: Option<u64>) -> io::Result<Response> {
    let (reply, wait) = std::sync::mpsc::channel();
    engine.send(Msg::Request { request, adapting, reply }).map_err(|_| io::ErrorKind::BrokenPipe)?;
    wait.recv().map_err(|_| io::ErrorKind::BrokenPipe.into())
}

/// Stratejinin uygulanacagi baglantilar; dosya yollariyla
pub enum Filter {
    Only(String),
    Except(String),
    Ips(String),
    Everything,
}

/// zapret ailesinin (nfqws2, winws2, tpws) ortak yazimi
#[cfg(not(feature = "vpn"))]
pub fn zapret_method(c: &mut Command, strategy: &Strategy, filter: Filter) {
    c.args(strategy.arguments());
    match filter {
        Filter::Only(f) => c.arg(format!("--hostlist={f}")),
        Filter::Except(f) => c.arg(format!("--hostlist-exclude={f}")),
        Filter::Ips(f) => c.arg(format!("--ipset={f}")),
        Filter::Everything => c,
    };
}

pub type Log = Arc<Mutex<VecDeque<String>>>;

/// Yeniden baslatmada hatirlananlar
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    autostart: bool,
    console: bool,
    config: Option<EngineConfig>,
}

struct Running {
    child: Child,
    config: EngineConfig,
    log: Log,
    since: Instant,
    temporary: bool,
}

struct Service {
    engine: PathBuf,
    saved: Saved,
    running: Option<Running>,
    /// Aramada yan yana calisan motorlar
    lanes: Vec<Child>,
    crashed: Option<String>,
    restarts: u32,
    log: Log,
    shared: Arc<Shared>,
    own: Sender<Msg>,
    #[cfg(not(feature = "vpn"))]
    console: Option<crate::console::Console>,
    console_error: Option<String>,
    /// Kurallarin yerinde olduguna en son ne zaman bakildi
    looked: Instant,
}

/// Motor bu kadar calistiysa sonraki cokme yeni bir sorun sayilir.
const STABLE: Duration = Duration::from_secs(60);
const MAX_RESTARTS: u32 = 3;

pub fn serve(options: &Options, tx: Sender<Msg>, inbox: Receiver<Msg>) {
    #[cfg(all(unix, not(feature = "vpn")))]
    crate::guard::wait_previous();
    platform::recover();
    let saved = fs::read(state_file()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut s = Service {
        engine: options.engine.clone(),
        saved,
        running: None,
        lanes: vec![],
        crashed: None,
        restarts: 0,
        log: Log::default(),
        shared: Default::default(),
        own: tx.clone(),
        #[cfg(not(feature = "vpn"))]
        console: None,
        console_error: None,
        looked: Instant::now(),
    };
    // Android'de uygulamayi acmak calistirmak demek degildir: acilista baslatmayi uygulama ister
    let autostart = s.saved.autostart && !cfg!(any(target_os = "android", feature = "vpn"));
    if let (true, Some(config)) = (autostart, s.saved.config.clone()) {
        match s.start(config.clone(), false) {
            Ok(()) => s.settled(config),
            Err(e) => s.crashed = Some(format!("{e:?}")),
        }
    }
    #[cfg(not(feature = "vpn"))]
    if s.saved.console {
        s.set_console(true);
    }
    let shared = s.shared.clone();
    thread::spawn(move || adapt::run(tx, shared));
    loop {
        match inbox.recv_timeout(Duration::from_secs(1)) {
            Ok(Msg::Request { request, adapting, reply }) => {
                s.watch();
                let _ = reply.send(s.handle(request, adapting));
            }
            #[cfg(not(feature = "vpn"))]
            Ok(Msg::Shutdown) => break,
            Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => s.watch(),
        }
    }
    s.stop();
    platform::active(false);
    platform::secure_dns(false);
}

fn state_file() -> PathBuf {
    platform::state_dir().join("state.json")
}

impl Service {
    fn dns_changed(&self, on: bool) {
        platform::secure_dns(on);
        #[cfg(not(feature = "vpn"))]
        crate::console::SECURE_DNS.store(on, SeqCst);
    }

    /// Kalici olarak calisiyor: DNS ayari uygulanir, ag degisimi izlenir.
    fn settled(&mut self, config: EngineConfig) {
        self.dns_changed(config.dns);
        platform::active(true);
        self.shared.watch(Some(config));
    }

    fn handle(&mut self, request: Request, adapting: Option<u64>) -> Response {
        if !matches!(request, Request::Status | Request::Autostart(_) | Request::Console(_) | Request::NetworkChanged) {
            match adapting {
                Some(generation) if generation != self.shared.generation.load(SeqCst) => return Err(ServiceError::Superseded),
                Some(_) => {}
                None => {
                    self.shared.generation.fetch_add(1, SeqCst);
                    self.shared.reverted.store(false, SeqCst);
                    self.shared.watch(None);
                }
            }
        }
        match request {
            Request::Status => {}
            Request::NetworkChanged => {
                self.shared.moves.fetch_add(1, SeqCst);
            }
            Request::Start(config) => {
                let old = self.running.as_ref().filter(|r| !r.temporary).map(|r| r.config.clone());
                self.start(config.clone(), false)?;
                self.saved.config = Some(config.clone());
                self.save()?;
                self.settled(config.clone());
                if adapting.is_none() {
                    let (own, shared) = (self.own.clone(), self.shared.clone());
                    thread::spawn(move || adapt::probation(own, shared, old, config));
                }
            }
            Request::Try(config) => self.start(config, true)?,
            Request::TryMany(config, strategies) => self.start_many(config, &strategies)?,
            Request::Stop => {
                self.stop();
                if adapting.is_none() {
                    platform::active(false);
                    self.dns_changed(false);
                }
            }
            Request::Autostart(on) => {
                self.saved.autostart = on;
                self.save()?;
            }
            #[cfg(not(feature = "vpn"))]
            Request::Console(on) => {
                self.set_console(on);
                self.saved.console = on;
                self.save()?;
            }
            #[cfg(feature = "vpn")]
            Request::Console(_) => return Err(ServiceError::BadRequest),
        }
        #[cfg(not(feature = "vpn"))]
        let console_seen = self.console.as_ref().map(|c| c.seen()).unwrap_or_default();
        #[cfg(feature = "vpn")]
        let console_seen = vec![];
        Ok(Status {
            version: unhush_core::VERSION.into(),
            running: self.running.is_some(),
            strategy: self.running.as_ref().map(|r| r.config.strategy.clone()),
            autostart: self.saved.autostart,
            adapting: self.shared.adapting.load(SeqCst),
            log: tail(&self.log, 12),
            crashed: self.crashed.clone(),
            reverted: self.shared.reverted.load(SeqCst),
            console: self.saved.console,
            console_error: self.console_error.clone(),
            console_seen,
        })
    }

    #[cfg(not(feature = "vpn"))]
    fn set_console(&mut self, on: bool) {
        self.console_error = None;
        if !on {
            self.console = None;
        } else if self.console.is_none() {
            match crate::console::Console::open() {
                Ok(c) => self.console = Some(c),
                Err(e) => self.console_error = Some(e.to_string()),
            }
        }
    }

    fn save(&self) -> io::Result<()> {
        let file = state_file();
        fs::create_dir_all(platform::state_dir())?;
        let tmp = file.with_extension("tmp"); // yarim yazilmis dosya kalmasin
        fs::write(&tmp, serde_json::to_vec_pretty(&self.saved)?)?;
        fs::rename(tmp, file)
    }

    fn start(&mut self, config: EngineConfig, temporary: bool) -> Result<(), ServiceError> {
        let strategy = config.validate().map_err(ServiceError::Config)?;
        // Aramayi Unhush'in kendisi yapar: uygulama secimi sonucu etkilememeli
        let config = if temporary { EngineConfig { app_mode: AppMode::All, ..config } } else { config };
        self.stop();
        let mut command = command(&self.engine, strategy, &config, 0)?;
        let (mut child, log) = spawn(&mut command)?;
        self.log = log.clone();

        let deadline = Instant::now() + Duration::from_secs(12);
        let mut ready = false;
        while !ready && Instant::now() < deadline && child.try_wait()?.is_none() {
            thread::sleep(Duration::from_millis(50));
            ready = platform::ready(&child, &log, 0);
        }
        let ready = ready && child.try_wait()?.is_none();
        self.running = Some(Running { child, config: config.clone(), log: log.clone(), since: Instant::now(), temporary });
        if !ready {
            thread::sleep(Duration::from_millis(100)); // son satirlar okunsun
            self.stop();
            return Err(ServiceError::Engine(tail(&log, 4)));
        }
        if let Err(e) = platform::attach(&config, temporary) {
            self.stop();
            return Err(ServiceError::Rules(e));
        }
        Ok(())
    }

    /// Yan yana birkac yontem. Biri bile acilamazsa hepsi kapanir: arayan tek tek denemeye doner.
    fn start_many(&mut self, config: EngineConfig, strategies: &[String]) -> Result<(), ServiceError> {
        if strategies.is_empty() || strategies.len() > usize::from(platform::LANES) {
            return Err(ServiceError::BadRequest);
        }
        self.stop();
        let config = EngineConfig { app_mode: AppMode::All, voice: false, ..config };
        let done = self.open_lanes(&config, strategies);
        if done.is_err() {
            self.stop();
        }
        done
    }

    fn open_lanes(&mut self, config: &EngineConfig, strategies: &[String]) -> Result<(), ServiceError> {
        // Once hepsinin komutu: liste dosyalari ortaktir, bir motor okurken yeniden yazilmasin
        let mut commands = vec![];
        for (lane, id) in (1..).zip(strategies) {
            let config = EngineConfig { strategy: id.clone(), ..config.clone() };
            let strategy = config.validate().map_err(ServiceError::Config)?;
            commands.push(command(&self.engine, strategy, &config, lane)?);
        }
        let mut logs = vec![];
        for c in &mut commands {
            let (child, log) = spawn(c)?;
            self.lanes.push(child);
            logs.push(log);
        }
        let deadline = Instant::now() + Duration::from_secs(12);
        for ((lane, child), log) in (1..).zip(&mut self.lanes).zip(&logs) {
            while !platform::ready(child, log, lane) {
                if Instant::now() > deadline || child.try_wait()?.is_some() {
                    return Err(ServiceError::Engine(tail(log, 4)));
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
        platform::attach_lanes(config, self.lanes.len() as u8).map_err(ServiceError::Rules)
    }

    fn stop(&mut self) {
        self.crashed = None;
        self.restarts = 0;
        self.kill();
    }

    fn kill(&mut self) {
        if !self.lanes.is_empty() {
            platform::detach();
            // Denemeliktir, duzgun kapanmasi beklenmez
            self.lanes.iter_mut().for_each(|child| drop(child.kill()));
            self.lanes.drain(..).for_each(|mut child| drop(child.wait()));
        }
        if let Some(mut r) = self.running.take() {
            platform::detach();
            platform::terminate(&mut r.child);
            let _ = r.child.wait();
        }
    }

    /// Motor kendiliginden kapandiysa yeniden baslatir; ust uste kapaniyorsa birakir ve nedenini saklar.
    fn watch(&mut self) {
        let Some(r) = &mut self.running else { return };
        if !matches!(r.child.try_wait(), Ok(Some(_))) {
            #[cfg(all(any(target_os = "linux", target_os = "android"), not(feature = "vpn")))]
            if r.config.dns && !r.temporary {
                platform::follow_local_dns();
            }
            // Baska bir program butun kurallari silmis olabilir ("nft flush ruleset")
            if self.looked.elapsed() > Duration::from_secs(20) {
                self.looked = Instant::now();
                if !platform::attached() && platform::attach(&r.config, r.temporary).is_ok() && !r.temporary {
                    platform::secure_dns(r.config.dns);
                }
            }
            return;
        }
        let (log, config, temporary) = (tail(&r.log, 4), r.config.clone(), r.temporary);
        let restarts = if r.since.elapsed() > STABLE { 1 } else { self.restarts + 1 };
        self.kill();
        let failed = restarts > MAX_RESTARTS || self.start(config, temporary).is_err();
        self.restarts = restarts;
        if failed {
            self.crashed = Some(log);
        }
    }
}

fn spawn(command: &mut Command) -> io::Result<(Child, Log)> {
    platform::before_spawn(command);
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    platform::after_spawn(&child);
    let log = Log::default();
    collect(child.stdout.take(), &log);
    collect(child.stderr.take(), &log);
    Ok((child, log))
}

fn collect(pipe: Option<impl Read + Send + 'static>, log: &Log) {
    let (Some(pipe), log) = (pipe, log.clone()) else { return };
    thread::spawn(move || {
        // Surekli okunur: dolan boru motoru kilitlemesin
        for line in BufReader::new(pipe).split(b'\n').map_while(Result::ok) {
            let mut log = log.lock().unwrap_or_else(|e| e.into_inner());
            if log.len() == 40 {
                log.pop_front();
            }
            log.push_back(String::from_utf8_lossy(&line).trim_end().chars().take(400).collect());
        }
    });
}

fn tail(log: &Log, lines: usize) -> String {
    let log = log.lock().unwrap_or_else(|e| e.into_inner());
    log.iter().skip(log.len().saturating_sub(lines)).cloned().collect::<Vec<_>>().join("\n")
}

/// Listeleri yazar ve motorun tam komutunu kurar.
/// `lane`: 0 olagan motor, sonrasi yan yana denenenler
fn command(engine: &Path, strategy: &Strategy, config: &EngineConfig, lane: u8) -> Result<Command, ServiceError> {
    let exe = engine.join(platform::ENGINE);
    if !exe.is_file() {
        return Err(ServiceError::EngineMissing(exe.display().to_string()));
    }
    let dir = platform::run_dir();
    platform::create_run_dir(&dir)?;
    // Motor Windows'ta cygwin ile derli: yollari duz bolu ile ister
    let path = |p: PathBuf| if cfg!(windows) { p.display().to_string().replace('\\', "/") } else { p.display().to_string() };
    let list = |name: &str, lines: &[String]| -> io::Result<String> {
        fs::write(dir.join(name), lines.join("\n") + "\n")?;
        Ok(path(dir.join(name)))
    };
    let filter = if strategy.needs_ips {
        Filter::Ips(list("ips.txt", &config.ip_lines())?)
    } else {
        match config.list_mode {
            ListMode::Only => Filter::Only(list("sites.txt", &config.sites)?),
            ListMode::Except if !config.except.is_empty() => Filter::Except(list("except.txt", &config.except)?),
            ListMode::Except => Filter::Everything,
        }
    };
    let mut c = Command::new(&exe);
    c.current_dir(engine);
    // Android'de paketin dosyalari tek klasordedir ve adlari "lib*.so" olmak zorundadir
    let lua = |name: &str| if cfg!(target_os = "android") { engine.join(format!("lib{name}.so")) } else { engine.join("lua").join(name) };
    platform::arguments(&mut c, &|name| path(lua(name)), config, lane);
    // Filtre ilk (TLS) profile aittir: ses profili `voice_arguments` ile sonra eklenir
    platform::method(&mut c, strategy, filter);
    platform::voice_arguments(&mut c, config);
    Ok(c)
}

#[cfg(not(feature = "vpn"))]
/// Her stratejinin komutunu motorun `--dry-run` secenegiyle denetler; hicbir sey calistirmaz.
pub fn check(options: Options) -> io::Result<()> {
    let mut commands = vec![];
    for s in unhush_core::strategy::all() {
        for list_mode in [ListMode::Only, ListMode::Except] {
            let config = EngineConfig {
                strategy: s.id.into(),
                list_mode,
                sites: vec!["discord.com".into()],
                except: vec!["gov.tr".into()],
                ips: vec![],
                voice: true,
                dns: false,
                adapt: false,
                // winws2 ayni filtreyle ikinci kez acilmaz: her denemenin filtresi farkli olsun
                tcp_ports: format!("443,{}", 1000 + commands.len()),
                udp_ports: "50000-50100".into(),
                app_mode: if list_mode == ListMode::Only { AppMode::Only } else { AppMode::Except },
                apps: vec!["discord.exe".into()],
            };
            // Yan yana denemelerin komutlari da bir kez denensin
            let lane = (commands.len() % (usize::from(platform::LANES) + 1)) as u8;
            let mut c = command(&options.engine, s, &config, lane).map_err(|e| io::Error::other(format!("{e:?}")))?;
            platform::before_spawn(&mut c);
            c.arg("--dry-run").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
            commands.push((s.id, c));
        }
    }
    let mut bad = 0;
    for group in commands.chunks_mut(14) {
        let children: Vec<_> = group.iter_mut().map(|(id, c)| (*id, c.spawn())).collect();
        for (id, child) in children {
            let out = child?.wait_with_output()?;
            if !out.status.success() {
                bad += 1;
                println!("KALDI {id} ({}): {}{}", out.status, String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
            }
        }
    }
    println!("{} strateji, {bad} hata", unhush_core::strategy::all().len());
    if bad > 0 {
        Err(io::Error::other("bazi stratejiler gecersiz"))
    } else {
        Ok(())
    }
}
