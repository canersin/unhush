//! Aramayi pencere acmadan, gercek servis ve gercek agla calistirir.
use std::{
    sync::{atomic::AtomicBool, mpsc, Arc},
    thread,
    time::Instant,
};
use unhush_core::{
    backend::{self, candidates, Command, Event, Real},
    config::*,
    presets,
    strategy::STRATEGIES,
};

fn main() {
    let config = EngineConfig {
        strategy: STRATEGIES[0].id.into(),
        list_mode: ListMode::Only,
        sites: ["discord.com", "discordapp.com", "roblox.com"].map(String::from).to_vec(),
        except: vec![],
        ips: vec![],
        voice: false,
        dns: true,
        adapt: false,
        tcp_ports: "443".into(),
        udp_ports: "50000-50100".into(),
    };
    let timeout = std::time::Duration::from_secs(5);
    let (tx, rx) = mpsc::channel();
    let (out, events) = mpsc::channel();
    thread::spawn(move || backend::run(Real, rx, Arc::new(AtomicBool::new(false)), |e| out.send(e).unwrap()));
    let deep = std::env::args().any(|a| a == "--deep");
    let targets = presets::targets(&config.sites);
    let check = || Command::Check { targets: targets.clone(), timeout, dns: true };
    println!("{} aday, {} site", candidates(deep).len(), targets.len());
    tx.send(check()).unwrap();
    tx.send(Command::Find { config, timeout, was_on: false, deep }).unwrap();
    tx.send(check()).unwrap();
    let start = Instant::now();
    let mut finished = false;
    for e in events {
        match &e {
            Event::Tried(t) => println!("{:5.1}s {} {}/{}", start.elapsed().as_secs_f32(), t.id, t.opened, t.of),
            e => println!("{:5.1}s {e:?}", start.elapsed().as_secs_f32()),
        }
        finished |= matches!(e, Event::Finished(..));
        if finished && matches!(e, Event::Site(i, _) if i + 1 == targets.len()) {
            break;
        }
    }
}
