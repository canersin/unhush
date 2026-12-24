//! Ag degisince ya da siteler acilmaz olunca yeni ayari kendisi bulur ve saglayiciya gore hatirlar.
//! Kullanici bu sirada bir sey isterse arama birakilir: onun istegi onceliklidir.
use crate::{
    engine::{self, Msg},
    platform,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use unhush_core::{
    backend::{fill_ips, Outcome, Search, Tried, World},
    config::EngineConfig,
    isp, net, presets,
    proto::{Request, Response},
    strategy::{self, quick, Strategy},
};

/// Motorun durumunu tutan is parcacigi ile paylasilanlar
#[derive(Default)]
pub struct Shared {
    /// Kullanicinin her baslat/durdur isteginde artar
    pub generation: AtomicU64,
    /// Bildirilen ag degisiklikleri
    pub moves: AtomicU64,
    pub adapting: AtomicBool,
    /// Son ayar interneti kestigi icin geri alindi
    pub reverted: AtomicBool,
    /// Kalici olarak calisan ayar
    pub watched: Mutex<Option<EngineConfig>>,
}

impl Shared {
    pub fn watch(&self, config: Option<EngineConfig>) {
        *self.watched.lock().unwrap_or_else(|e| e.into_inner()) = config;
    }

    fn watched(&self) -> Option<EngineConfig> {
        self.watched.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|c| c.adapt)
    }
}

/// Saglayici numarasi -> ise yarayanlar, en yenisi basta
#[derive(Default, Serialize, Deserialize)]
#[serde(transparent)]
struct Memory(BTreeMap<u32, Vec<Worked>>);

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Worked {
    strategy: String,
    opened: u8,
}

impl Memory {
    const PER_ISP: usize = 3;

    fn load() -> Self {
        fs::read(platform::state_dir().join("memory.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    fn save(&self) -> io::Result<()> {
        fs::create_dir_all(platform::state_dir())?;
        let file = platform::state_dir().join("memory.json");
        fs::write(file.with_extension("tmp"), serde_json::to_vec(self)?)?;
        fs::rename(file.with_extension("tmp"), file)
    }

    fn remember(&mut self, asn: u32, strategy: &str, opened: u8) {
        let list = self.0.entry(asn).or_default();
        let new = Worked { strategy: strategy.into(), opened };
        if list.first() == Some(&new) {
            return;
        }
        list.retain(|w| w.strategy != strategy);
        list.insert(0, new);
        list.truncate(Self::PER_ISP);
        let _ = self.save();
    }

    fn opened(&self, asn: u32, strategy: &str) -> Option<u8> {
        self.0.get(&asn)?.iter().find(|w| w.strategy == strategy).map(|w| w.opened)
    }

    /// Once bu saglayicida, sonra baska saglayicilarda ise yarayanlar, sonra simdiki ayar ve hizli listenin kalani
    fn order(&self, asn: Option<u32>, current: &str) -> Vec<&'static Strategy> {
        let here = asn.and_then(|a| self.0.get(&a)).into_iter().flatten();
        let known = here.chain(self.0.values().flatten()).map(|w| w.strategy.as_str()).chain([current]);
        let mut out: Vec<&'static Strategy> = vec![];
        for s in known.filter_map(strategy::find).chain(quick()) {
            if !out.iter().any(|o| o.id == s.id) {
                out.push(s);
            }
        }
        out
    }
}

/// Servisin kendi motoruna is parcaciklari arasindan ulasir.
struct Own {
    engine: Sender<Msg>,
    generation: u64,
}

impl World for Own {
    fn lanes(&self) -> u8 {
        platform::LANES.min(net::lanes())
    }
    fn call(&self, request: &Request) -> io::Result<Response> {
        engine::ask(&self.engine, request.clone(), Some(self.generation))
    }
}

const TIMEOUT: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_secs(3);
/// Ag degismese de siteler bu arayla yoklanir (saglayici engeli degistirebilir).
const PERIOD: Duration = Duration::from_secs(15 * 60);
/// Hicbir sey bulunamadiysa ayni agda bu kadar beklenir.
const GIVE_UP: Duration = Duration::from_secs(60 * 60);

pub fn run(engine: Sender<Msg>, shared: Arc<Shared>) {
    let mut memory = Memory::load();
    let mut generation = u64::MAX;
    let mut network = None;
    let mut moves = 0;
    let mut next = Instant::now();
    // Bu ayar bu agda kac site acmali; None: bilinmiyor
    let mut expected: Option<u8> = None;
    loop {
        thread::sleep(TICK);
        let Some(config) = shared.watched() else { continue };
        let Some(now) = net::network() else {
            network = None; // geri gelen ag ayni adresi verse de baska olabilir
            continue;
        };
        let reported = shared.moves.load(SeqCst);
        let current = shared.generation.load(SeqCst);
        let chosen = current != generation && current != 0; // 0: acilista kendiliginden basladi
        let moved = network.as_ref() != Some(&now) || reported != moves;
        if !(current != generation || moved || Instant::now() >= next) {
            continue;
        }
        // Ag yeni kurulmus olabilir: internet gelene kadar bir sonraki tura birak
        if !net::online() {
            continue;
        }
        (generation, network, moves, next) = (current, Some(now), reported, Instant::now() + PERIOD);
        let world = Own { engine: engine.clone(), generation };
        let isp = isp::current().map(|i| i.asn);
        let all = presets::targets(&config.sites).len() as u8;
        if moved || chosen {
            expected = isp.and_then(|a| memory.opened(a, &config.strategy));
        }
        let mut opened = count(&world, &config);
        if chosen {
            // Kullanicinin sectigi ayar degistirilmez; ne kadar actigi olcu alinir
            expected = Some(opened);
        }
        let enough = expected.unwrap_or(all).min(all);
        if opened < enough {
            thread::sleep(Duration::from_secs(5)); // gecici bir kopukluk olabilir
            opened = opened.max(count(&world, &config));
        }
        if opened >= enough {
            if let (Some(asn), true) = (isp, opened > 0) {
                memory.remember(asn, &config.strategy, opened);
            }
            continue;
        }
        if shared.generation.load(SeqCst) != generation {
            continue;
        }
        shared.adapting.store(true, SeqCst);
        let best = search(&world, &shared, &memory, isp, config);
        shared.adapting.store(false, SeqCst);
        match best {
            Some(t) => {
                expected = Some(t.opened);
                if let Some(asn) = isp {
                    memory.remember(asn, t.id, t.opened);
                }
            }
            None => next = Instant::now() + GIVE_UP,
        }
    }
}

/// Kullanicinin yeni ayari interneti kestiyse 15 saniye icinde oncekine (yoksa kapaliya) doner.
/// Donunce de internet gelmiyorsa suc ayarda degildir: yeni ayar geri konur.
pub fn probation(engine: Sender<Msg>, shared: Arc<Shared>, old: Option<EngineConfig>, new: EngineConfig) {
    const LOOK: Duration = Duration::from_millis(2500);
    let mut generation = shared.generation.load(SeqCst);
    let mut before = [false; 2];
    for _ in 0..3 {
        before = net::alive(LOOK);
        if before == [true; 2] {
            return;
        }
        thread::sleep(Duration::from_millis(300));
    }
    if shared.generation.load(SeqCst) != generation {
        return;
    }
    let done = match old.filter(|o| *o != new) {
        Some(old) => engine::ask(&engine, Request::Start(old), Some(generation)),
        None => {
            let r = engine::ask(&engine, Request::Stop, None);
            generation = shared.generation.load(SeqCst);
            r
        }
    };
    // Kesik olanlardan biri bile duzeldiyse suc yeni ayardaydi (sistemin DNS'i gec toparlanabilir)
    let better = || net::alive(LOOK).iter().zip(before).any(|(now, was)| *now && !was);
    if !matches!(done, Ok(Ok(_))) || better() || better() {
        shared.reverted.store(true, SeqCst);
    } else {
        let _ = engine::ask(&engine, Request::Start(new), Some(generation));
    }
}

/// Motor acikken kullanicinin sitelerinden kaci aciliyor
fn count(world: &Own, config: &EngineConfig) -> u8 {
    let hosts = presets::targets(&config.sites);
    thread::scope(|s| {
        let jobs: Vec<_> = hosts.iter().map(|t| s.spawn(|| world.check_at(&t.host, &world.resolve(&t.host), TIMEOUT, Some(0)))).collect();
        jobs.into_iter().filter_map(|j| j.join().ok()).filter(|r| r.is_ok()).count() as u8
    })
}

/// Arar ve sonucu calistirir; bulunamazsa eski ayara doner. Kullanici araya girdiyse hicbir seye dokunmaz.
fn search(world: &Own, shared: &Shared, memory: &Memory, isp: Option<u32>, config: EngineConfig) -> Option<Tried> {
    let results = std::cell::RefCell::new(vec![]);
    let search = Search {
        world,
        timeout: TIMEOUT,
        order: memory.order(isp, &config.strategy),
        stays_on: true,
        cancelled: &|| shared.generation.load(SeqCst) != world.generation,
        before: &|_| {},
        tried: &|t| results.borrow_mut().push(t),
    };
    let mut new = config.clone();
    let best = match search.run(&mut new) {
        Ok((Outcome::Found, Some(id))) => results.borrow().iter().find(|t| t.id == id).copied(),
        _ => None,
    };
    match best {
        Some(t) => new.strategy = t.id.into(),
        None => {
            new = config;
            fill_ips(world, &mut new);
        }
    }
    matches!(world.call(&Request::Start(new)), Ok(Ok(_))).then_some(best)?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_strategies_are_tried_first() {
        let ids: Vec<_> = quick().iter().map(|s| s.id).collect();
        let worked = |i: usize| Worked { strategy: ids[i].into(), opened: 3 };
        let m = Memory([(1, vec![worked(5)]), (2, vec![worked(4), worked(5), Worked { strategy: "silinmis".into(), opened: 1 }])].into());
        let order: Vec<_> = m.order(Some(2), ids[7]).iter().map(|s| s.id).collect();
        assert_eq!(order[..4], [ids[4], ids[5], ids[7], ids[0]]);
        assert_eq!(order.len(), ids.len());
    }
}
