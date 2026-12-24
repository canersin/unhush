//! ByeDPI yontemlerini bu hatta tek tek dener; root istemez.  byedpi CIADPI_YOLU [--deep]
use std::{process::*, thread::sleep, time::Duration};
use unhush_core::{net, strategy};

fn main() {
    let exe = std::env::args().nth(1).expect("ciadpi yolu");
    strategy::set_engine(strategy::Engine::ByeDpi);
    let list = if std::env::args().any(|a| a == "--deep") { strategy::all() } else { strategy::quick() };
    let hosts = ["discord.com", "cdn.discordapp.com", "www.roblox.com"];
    let ips = hosts.map(unhush_core::dns::resolve);
    let row = |port: Option<u16>| {
        let one = |i: usize| net::check_at(hosts[i], &ips[i], Duration::from_secs(5), port.map_or(net::Via::System, net::Via::Proxy)).is_ok();
        std::thread::scope(|s| [0, 1, 2].map(|i| s.spawn(move || one(i))).map(|j| if j.join().unwrap_or(false) { "acik " } else { "KAPALI " })).concat()
    };
    println!("{:<18} {}", "motorsuz", row(None));
    for s in list {
        let mut child = Command::new(&exe)
            .args(["-i", "127.0.0.1", "-p", "10919", "-N", "-U", "-K", "t"])
            .args(s.params.split(' '))
            .stderr(Stdio::null())
            .spawn()
            .expect("ciadpi");
        sleep(Duration::from_millis(150));
        let state = if matches!(child.try_wait(), Ok(Some(_))) { "GECERSIZ PARAMETRE".into() } else { row(Some(10919)) };
        println!("{:<18} {state} {}", s.id, s.params);
        let _ = child.kill();
        let _ = child.wait();
    }
}
