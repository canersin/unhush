//! Servisi elle denemek icin: ctl status | stop | auto on|off | start|try STRATEJI [except] [ip...]
use unhush_core::{client, config::*, proto::Request};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or_default();
    let config = || EngineConfig {
        strategy: arg(1).into(),
        list_mode: if args.iter().any(|a| a == "except") { ListMode::Except } else { ListMode::Only },
        sites: vec!["discord.com".into()],
        except: vec![],
        ips: args.iter().filter_map(|a| a.parse().ok()).collect(),
        voice: true,
        dns: args.iter().any(|a| a == "dns"),
        adapt: args.iter().any(|a| a == "adapt"),
        tcp_ports: "443".into(),
        udp_ports: "50000-50100".into(),
    };
    let request = match arg(0) {
        "stop" => Request::Stop,
        "auto" => Request::Autostart(arg(1) == "on"),
        "start" => Request::Start(config()),
        "try" => Request::Try(config()),
        _ => Request::Status,
    };
    match client::call(&request) {
        Ok(r) => println!("{r:?}"),
        Err(e) => println!("ulasilamadi: {e}"),
    }
}
