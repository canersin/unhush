//! Komut satiri: ekransiz sunucular ve betikler icin. Arayuzle ayni servisi ve ayar dosyasini kullanir.
mod tui;

use std::{
    io::{IsTerminal, Write},
    process::ExitCode,
    sync::{atomic::AtomicBool, mpsc, Arc},
    thread,
    time::{Duration, Instant},
};
use unhush_core::{
    apps::{self, AppInfo},
    backend::{self, candidates, Command, Event, Outcome, Real},
    client,
    community::{self, List, Problem},
    config::{parse_domain, parse_ports, AppMode, ListMode},
    console, diagnose, engine_version,
    i18n::Lang,
    isp,
    model::{issue_url, problem_report, share_report, Finder, Model, Why},
    names,
    net::Site,
    presets::{Preset, PRESETS},
    proto::{Request, Status},
    settings::Settings,
    share, strategy,
    system::{self, open_page},
    transfer, update,
    why::{Cause, Fix},
    VERSION,
};

const HELP_EN: &str = "Opens blocked sites.

  unhush tui               do all of this on one screen, with the arrow keys
  unhush find [--deep]     find what works on your network and turn it on
  unhush on | off          turn on or off
  unhush status [--json]   what is running
  unhush test              check whether your sites open
  unhush why [--fix]       why sites do not open, and fix it
  unhush doctor            check the system and look for conflicts
  unhush report [--github] print a problem report, or open it on GitHub
  unhush setup [--yes]     (Linux) install the background service
  unhush setup --remove    (Linux) undo everything setup did

  unhush sites [--link]    show the site list, or a link to share it
  unhush add LINK          add the sites from a link you were given
  unhush lists             show the community lists
  unhush lists add|remove NUMBER
                           add one to your list or take it off; shared sites stay
  unhush problem blocked|broken SITE
                           report a site that won't open or breaks
  unhush add NAME...       add sites or groups (discord, youtube, example.com)
  unhush remove NAME...    remove sites or groups
  unhush mode only|except  only listed sites, or everything except listed ones
                           (add and remove work on the active list)

  unhush apps              (Linux, Windows) which apps are affected
  unhush apps list [NAME]  the apps you can pick
  unhush apps all|only|except   every app, only the picked ones, or all but those
  unhush apps add|remove NAME...  pick an app or drop it

  unhush export [FILE]     your working setup as a code, to give to someone else
  unhush import FILE|CODE  use a setup you were given; replaces your site list
  unhush update            check for a newer version

  unhush console [on|off]  let a PS5, Xbox or TV use this computer as its proxy

  unhush methods           list every method
  unhush use METHOD        pick a method yourself
  unhush set KEY VALUE     boot, dns, adapt, voice, ask-share: on|off
                           tcp-ports, udp-ports: 443 or 80,443,50000-50100
                           timeout: seconds, lang: en|tr
  unhush settings          show all settings";

const HELP_TR: &str = "Engelli siteleri açar.

  unhush tui               hepsini tek ekranda, ok tuşlarıyla yap
  unhush find [--deep]     ağına uygun yöntemi bulur ve açar
  unhush on | off          açar ya da kapatır
  unhush status [--json]   ne çalışıyor
  unhush test              sitelerin açılıp açılmadığına bakar
  unhush why [--fix]       sitelerin neden açılmadığını bulur, istersen düzeltir
  unhush doctor            sistemi denetler, çakışan programları arar
  unhush report [--github] sorun raporunu yazar ya da GitHub'da açar
  unhush setup [--yes]     (Linux) arka plan servisini kurar
  unhush setup --remove    (Linux) kurulumun yaptığı her şeyi geri alır

  unhush sites [--link]    site listesini ya da onu paylaşma bağlantısını gösterir
  unhush add BAĞLANTI      sana verilen bağlantıdaki siteleri ekler
  unhush lists             topluluk listelerini gösterir
  unhush lists add|remove NUMARA
                           birini listene ekler ya da kaldırır; ortak siteler kalır
  unhush problem blocked|broken SİTE
                           açılmayan ya da bozulan siteyi bildirir
  unhush add AD...         site ya da grup ekler (discord, youtube, example.com)
  unhush remove AD...      site ya da grup çıkarır
  unhush mode only|except  yalnız listedekiler ya da listedekiler hariç hepsi
                           (add ve remove o an kullanılan listeyi değiştirir)

  unhush apps              (Linux, Windows) hangi uygulamalara dokunulduğu
  unhush apps list [AD]    seçilebilecek uygulamalar
  unhush apps all|only|except   hepsi, yalnız seçilenler ya da seçilenler hariç
  unhush apps add|remove AD...  uygulama seçer ya da çıkarır

  unhush export [DOSYA]    çalışan ayarını başkasına vereceğin bir koda çevirir
  unhush import DOSYA|KOD  sana verilen ayarı kullanır; site listenin yerine geçer
  unhush update            yeni sürüm var mı diye bakar

  unhush console [on|off]  PS5, Xbox ya da TV bu bilgisayarı proxy olarak kullansın

  unhush methods           bütün yöntemleri listeler
  unhush use YÖNTEM        yöntemi kendin seç
  unhush set ANAHTAR DEĞER boot, dns, adapt, voice, ask-share: on|off
                           tcp-ports, udp-ports: 443 ya da 80,443,50000-50100
                           timeout: saniye, lang: en|tr
  unhush settings          bütün ayarları gösterir";

type Done = Result<(), String>;

struct Cli {
    s: Settings,
    l: Lang,
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let s = Settings::load();
    let mut cli = Cli { l: s.lang, s };
    match cli.run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Bos: neden zaten yazildi
            if !e.is_empty() {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}

/// Yanimizdaki servis programini root olarak calistirir. Parolayi sudo/doas kendisi sorar.
fn root_command(action: &str, l: Lang) -> Done {
    let exe = system::service_exe().ok_or("unhush-service?")?;
    run_as_root(&[exe.display().to_string(), action.into()], l)
}

/// Kabuk kullanilmaz.
fn run_as_root(command: &[String], l: Lang) -> Done {
    let status = |c: &[String]| std::process::Command::new(&c[0]).args(&c[1..]).status().map_err(|e| e.to_string());
    let own = command.iter().any(|a| a == "--user"); // kullanicinin kendi servisi
                                                     // Root isek dogrudan olur; degilsek servis programi ilk denetimde durur
    let root = is_root();
    let done = match ["sudo", "doas"].iter().find_map(|p| system::program(p)) {
        _ if root || own => status(command)?,
        Some(p) => status(&[&[p.display().to_string()], command].concat())?,
        None => return Err(format!("{} {}", l.t("Root olarak çalıştır:", "Run as root:"), system::manual(command))),
    };
    if !done.success() {
        return Err(l.t("Olmadı.", "It did not work.").into());
    }
    say(l.t("Tamam.", "Done."));
    Ok(())
}

fn other_zapret(l: Lang) -> Option<String> {
    let text =
        l.t("başka bir zapret kurulu. Dokunulmayacak; ikisini birlikte çalıştırma.", "another zapret is installed. It will be left alone; do not run both.");
    system::other_zapret().map(|p| format!("! {p}: {text}"))
}

/// Terminal yoksa yanit hayirdir.
fn ask(question: &str) -> bool {
    if !std::io::stdin().is_terminal() {
        return false;
    }
    print!("{question} ");
    let _ = std::io::stdout().flush();
    let mut answer = String::new();
    let _ = std::io::stdin().read_line(&mut answer);
    ["e", "evet", "y", "yes"].contains(&answer.trim().to_lowercase().as_str())
}

fn is_root() -> bool {
    std::process::Command::new("id").arg("-u").output().is_ok_and(|o| o.stdout.trim_ascii() == b"0")
}

/// Boru kapaninca ("unhush methods | head") cokmeden biter.
fn say(line: impl AsRef<str>) {
    if writeln!(std::io::stdout(), "{}", line.as_ref()).is_err() {
        std::process::exit(0);
    }
}

fn on_off(v: &str) -> Option<bool> {
    match v {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    }
}

impl Cli {
    fn run(&mut self, args: &[&str]) -> Done {
        let l = self.l;
        match args {
            [] | ["help" | "-h" | "--help"] => {
                say(l.t(HELP_TR, HELP_EN));
                Ok(())
            }
            ["version" | "-V" | "--version"] => {
                say(format!("unhush {VERSION}, {}", engine_version()));
                Ok(())
            }
            ["status"] => self.status(),
            ["status", "--json"] => {
                say(serde_json::to_string(&self.call(&Request::Status)?).map_err(|e| e.to_string())?);
                Ok(())
            }
            ["on"] => {
                self.start()?;
                self.test()
            }
            ["off"] => {
                self.call(&Request::Stop)?;
                say(l.t("Kapandı.", "Turned off."));
                Ok(())
            }
            ["tui"] => tui::run(self.s.clone()),
            ["find"] => self.find(false),
            ["find", "--deep"] => self.find(true),
            ["test"] => {
                self.call(&Request::Status)?;
                self.test()
            }
            ["why"] => self.why(false),
            ["why", "--fix"] => self.why(true),
            ["doctor"] => self.doctor(),
            ["report"] => {
                say(self.report());
                Ok(())
            }
            ["report", "--github"] => {
                let url = issue_url(&self.report(), l);
                if !open_page(&url) {
                    say(l.t("Bu adresi tarayıcıda aç:", "Open this address in a browser:"));
                    say(url);
                }
                Ok(())
            }
            ["setup"] if system::SUPPORTED => self.setup(false),
            ["setup", "--yes"] if system::SUPPORTED => self.setup(true),
            ["setup", "--remove"] if system::SUPPORTED => root_command("uninstall", l),
            ["sites"] => {
                self.list().iter().for_each(say);
                Ok(())
            }
            ["sites", "--link"] => {
                let list = self.list();
                if list.is_empty() {
                    return Err(l.t("Liste boş.", "The list is empty.").into());
                }
                say(community::link(self.s.list_mode, "", list));
                Ok(())
            }
            ["lists"] => self.lists().map(|all| {
                for (i, x) in all.iter().enumerate() {
                    let on = if self.s.has_list(x) { "■ " } else { "" };
                    let mode = community::effect(x.mode, l);
                    say(format!("{}. {on}{} ({mode}, +{})\n   {}", i + 1, x.name.get(l), x.missing(&self.s).len(), x.sites.join(" ")));
                }
                say(l.t(
                    "\nEklemek için: unhush lists add NUMARA, kaldırmak için: unhush lists remove NUMARA",
                    "\nunhush lists add NUMBER, unhush lists remove NUMBER",
                ));
            }),
            ["lists", what @ ("add" | "remove"), number] => {
                let all = self.lists()?;
                let list = number.parse::<usize>().ok().and_then(|n| all.get(n.checked_sub(1)?));
                let list = list.ok_or(l.t("Böyle bir liste yok. Bak: unhush lists", "No such list. See: unhush lists"))?;
                if *what == "add" {
                    return self.add_list(list);
                }
                let c = self.s.drop_list(list, false);
                say(format!("{}: {}, {}: {}", l.t("Silindi", "Removed"), c.removed, l.t("ortak olduğu için kaldı", "kept because shared"), c.shared));
                self.apply()
            }
            ["problem", kind @ ("blocked" | "broken"), site] => {
                let site = parse_domain(site).ok_or(l.t("Geçerli bir site adresi yaz.", "Enter a valid site address."))?;
                let kind = if *kind == "blocked" { Problem::Blocked } else { Problem::Broken };
                if !share::send_problem(&community::problem_report(&site, kind)) {
                    return Err(l.t("Gönderilemedi. Biraz sonra yeniden dene.", "Could not be sent. Try again later.").into());
                }
                say(l.t("Gönderildi, teşekkürler!", "Sent, thank you!"));
                Ok(())
            }
            ["add", names @ ..] if !names.is_empty() => self.change(names, true),
            ["remove", names @ ..] if !names.is_empty() => self.change(names, false),
            ["mode", mode @ ("only" | "except")] => {
                self.s.list_mode = if *mode == "only" { ListMode::Only } else { ListMode::Except };
                self.apply()
            }
            ["apps", rest @ ..] if apps::supported() => self.apps(rest),
            ["apps", ..] => Err(l
                .t(
                    "Bu sistemde uygulama seçilemiyor. Linux'ta systemd ve nftables gerekir.",
                    "Apps cannot be picked on this system. Linux needs systemd and nftables.",
                )
                .into()),
            ["export"] => {
                say(transfer::export(&self.s));
                Ok(())
            }
            ["export", file] => {
                std::fs::write(file, transfer::export(&self.s) + "\n").map_err(|e| format!("{file}: {e}"))?;
                say(l.t("Kaydedildi.", "Saved."));
                Ok(())
            }
            ["import", from] => {
                let text =
                    if std::path::Path::new(from).is_file() { std::fs::read_to_string(from).map_err(|e| format!("{from}: {e}"))? } else { from.to_string() };
                let new = transfer::import(&text, &self.s)
                    .ok_or(l.t("Bu geçerli bir ayar kodu ya da dosyası değil.", "This is not a valid settings code or file."))?;
                if !transfer::same_method(&text, &self.s) {
                    say(l.t("Koddaki yöntem bu cihazda yok, seninki kaldı.", "The method in the code is not on this device, so yours stays."));
                }
                self.s = new;
                self.apply()
            }
            ["update"] => {
                match update::newer() {
                    Some(v) => say(format!("{} {v}\n{}", l.t("Yeni sürüm var:", "New version available:"), update::page())),
                    None => say(format!("{} ({VERSION})", l.t("Daha yeni bir sürüm bulunamadı.", "No newer version found."))),
                }
                Ok(())
            }
            ["methods"] => {
                for s in strategy::all() {
                    let mark = if s.id == self.s.strategy().id { "*" } else { " " };
                    say(format!("{mark} {:<20} {:<22} {}", s.id, names::strategy(s, l), names::description(s, l)));
                }
                Ok(())
            }
            ["use", id] => {
                strategy::find(id).ok_or(l.t("Böyle bir yöntem yok. Liste: unhush methods", "No such method. See: unhush methods"))?;
                self.s.strategy = id.to_string();
                self.apply()
            }
            ["console"] => self.console(None),
            ["console", v @ ("on" | "off")] => self.console(on_off(v)),
            ["set", key, value] => self.set(key, value),
            ["settings"] => self.settings(),
            _ => Err(l.t("Komut anlaşılmadı. Yardım: unhush help", "Unknown command. See: unhush help").into()),
        }
    }

    fn call(&self, request: &Request) -> Result<Status, String> {
        let l = self.l;
        match client::call(request) {
            Ok(r) => r.map_err(|e| names::error(&e, l)),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied || e.kind() == std::io::ErrorKind::UnexpectedEof => Err(l
                .t("Servis bu kullanıcıdan komut kabul etmiyor. sudo ile dene.", "The service does not accept commands from this user. Try with sudo.")
                .into()),
            Err(e) => Err(format!("{} ({e})", l.t("Arka plan servisi çalışmıyor.", "The background service is not running."))),
        }
    }

    fn save(&self) -> Done {
        self.s.save().map_err(|e| format!("{}: {e}", self.l.t("Ayarlar kaydedilemedi", "Settings could not be saved")))
    }

    fn start(&self) -> Result<Status, String> {
        let mut config = self.s.engine_config();
        backend::fill_ips(&Real, &mut config);
        self.call(&Request::Start(config))
    }

    /// Ayari kaydeder; motor calisiyorsa yeni ayarla yeniden baslatir.
    fn apply(&self) -> Done {
        self.save()?;
        if client::call(&Request::Status).is_ok_and(|r| r.is_ok_and(|s| s.running)) {
            self.start()?;
            say(self.l.t("Uygulandı.", "Applied."));
        } else {
            say(self.l.t("Kaydedildi.", "Saved."));
        }
        Ok(())
    }

    fn list(&self) -> &Vec<String> {
        match self.s.list_mode {
            ListMode::Only => &self.s.sites,
            ListMode::Except => &self.s.except,
        }
    }

    fn lists(&self) -> Result<Vec<List>, String> {
        let served = share::lists().ok_or(self.l.t("Listelere ulaşılamadı. Biraz sonra yeniden dene.", "The lists could not be loaded. Try again later."))?;
        Ok(served.fitting(&self.s.country).cloned().collect())
    }

    /// Kullanicinin listesine katar; ne eklendigini soyler.
    fn add_list(&mut self, list: &List) -> Done {
        let l = self.l;
        let added = list.missing(&self.s);
        self.s.add_list(list);
        if added.is_empty() {
            say(l.t("Bu siteler zaten listende.", "You already have these sites."));
            return self.apply();
        }
        say(format!("{} {}", l.t("Eklendi:", "Added:"), added.join(" ")));
        say(community::effect(list.mode, l));
        if let Some(note) = community::other_mode(list.mode, self.s.list_mode, l) {
            say(note);
        }
        self.apply()
    }

    fn change(&mut self, names: &[&str], add: bool) -> Done {
        let l = self.l;
        if let (true, [link]) = (add, names) {
            let found = community::from_link(link);
            if !found.is_empty() {
                return found.iter().try_for_each(|x| self.add_list(x));
            }
        }
        for name in names {
            let mode = self.s.list_mode;
            let group: Option<&Preset> = PRESETS.iter().find(|p| p.name.eq_ignore_ascii_case(name));
            match (group, parse_domain(name)) {
                (Some(p), _) if add => {
                    self.s.add_list(&List { mode, ..List::from(p) });
                }
                (Some(p), _) => {
                    self.s.drop_list(&List { mode, ..List::from(p) }, true);
                }
                (None, Some(d)) if add => {
                    if !self.s.list(mode).contains(&d) {
                        self.s.list_mut(mode).insert(0, d);
                    }
                }
                (None, Some(d)) => {
                    if !self.s.list(mode).contains(&d) {
                        return Err(format!("{d}: {}", l.t("listede yok", "not on the list")));
                    }
                    self.s.remove_site(&d);
                }
                (None, None) => {
                    let groups = PRESETS.iter().map(|p| p.name.to_lowercase()).collect::<Vec<_>>().join(", ");
                    return Err(format!("{name}: {} {groups}", l.t("site adresi ya da grup değil. Gruplar:", "not a site address or a group. Groups:")));
                }
            }
        }
        self.apply()
    }

    fn apps(&mut self, args: &[&str]) -> Done {
        let l = self.l;
        let line = |a: &AppInfo| format!("{:<32} {}", a.id, a.name);
        match args {
            [] => {
                say(match self.s.app_mode {
                    _ if self.s.apps.is_empty() => l.t("Bütün uygulamalar", "Every app"),
                    AppMode::All => l.t("Bütün uygulamalar. Seçim kapalı:", "Every app. The selection is off:"),
                    AppMode::Only => l.t("Yalnız bunlar:", "Only these:"),
                    AppMode::Except => l.t("Bunlar hariç hepsi:", "All except these:"),
                });
                self.s.apps.iter().for_each(say);
                return Ok(());
            }
            ["list", words @ ..] => {
                let word = words.join(" ").to_lowercase();
                let all = apps::installed(l);
                all.iter().map(line).filter(|t| t.to_lowercase().contains(&word)).for_each(say);
                return Ok(());
            }
            [mode @ ("all" | "only" | "except")] => {
                self.s.app_mode = match *mode {
                    "all" => AppMode::All,
                    "only" => AppMode::Only,
                    _ => AppMode::Except,
                };
                if self.s.apps.is_empty() && *mode != "all" {
                    say(l.t("Uygulama seçene kadar hepsine uygulanır: unhush apps add AD", "Applies to every app until you pick one: unhush apps add NAME"));
                }
            }
            ["add", names @ ..] if !names.is_empty() => {
                let all = apps::installed(l);
                for name in names {
                    let app = apps::resolve(&all, name).map_err(|close| {
                        let close = close.iter().map(line).collect::<Vec<_>>().join("\n");
                        format!(
                            "{name}: {}\n{close}",
                            l.t("tam olarak bir uygulamaya uymuyor. Liste: unhush apps list", "does not match exactly one app. See: unhush apps list")
                        )
                    })?;
                    app.pick(&mut self.s.apps);
                }
                if self.s.app_mode == AppMode::All {
                    say(l.t(
                        "Seçimin işlemesi için: unhush apps only ya da unhush apps except",
                        "To put the selection to use: unhush apps only, or unhush apps except",
                    ));
                }
            }
            ["remove", names @ ..] if !names.is_empty() => {
                let all = apps::installed(l);
                for name in names {
                    let before = self.s.apps.len();
                    self.s.apps.retain(|a| !a.eq_ignore_ascii_case(name));
                    if let Ok(app) = apps::resolve(&all, name) {
                        app.drop_from(&mut self.s.apps);
                    }
                    if before == self.s.apps.len() {
                        return Err(format!("{name}: {}", l.t("listede yok", "not on the list")));
                    }
                }
            }
            _ => return Err(l.t("Komut anlaşılmadı. Yardım: unhush help", "Unknown command. See: unhush help").into()),
        }
        self.apply()
    }

    /// `change`: ac ya da kapat; sonra durumu yazar
    fn console(&self, change: Option<bool>) -> Done {
        let l = self.l;
        let st = self.call(&change.map_or(Request::Status, Request::Console))?;
        if let Some(e) = &st.console_error {
            return Err(console::failed(e, l));
        }
        if !st.console {
            say(l.t("Kapalı. Açmak için: unhush console on", "Off. To turn it on: unhush console on"));
            return Ok(());
        }
        let ip = console::address().ok_or(l.t("Ev ağındaki adres bulunamadı.", "No home network address was found."))?;
        say(format!("{}: {ip}   Port: {}\n", l.t("Adres", "Address"), console::PORT));
        console::steps(l).iter().enumerate().for_each(|(i, s)| say(format!("{}. {s}", i + 1)));
        say(format!("\n{}", console::limits(l)));
        if let Some(command) = console::firewall(ip) {
            say(format!("\n{}\n  {command}", l.t("Güvenlik duvarın açık. Konsol bağlanamazsa:", "Your firewall is on. If the console cannot connect:")));
        }
        if !st.console_seen.is_empty() {
            say(format!("\n{} {}", l.t("Bağlı cihaz:", "Connected device:"), st.console_seen.join(", ")));
        }
        if !st.running {
            say(l.t("\nUnhush kapalı, engelli siteler açılmaz. Aç: unhush on", "\nUnhush is off, so blocked sites stay blocked. Turn it on: unhush on"));
        }
        Ok(())
    }

    fn set(&mut self, key: &str, value: &str) -> Done {
        let l = self.l;
        let bad = || format!("{key} {value}: {}", l.t("geçersiz. Yardım: unhush help", "not valid. See: unhush help"));
        match key {
            "boot" => {
                self.call(&Request::Autostart(on_off(value).ok_or_else(bad)?))?;
                say(l.t("Kaydedildi.", "Saved."));
                return Ok(());
            }
            "dns" => self.s.dns = on_off(value).ok_or_else(bad)?,
            "adapt" => self.s.adapt = on_off(value).ok_or_else(bad)?,
            "ask-share" => {
                self.s.ask_share = on_off(value).ok_or_else(bad)?;
                return self.save();
            }
            "voice" => self.s.voice = on_off(value).ok_or_else(bad)?,
            "tcp-ports" => self.s.tcp_ports = parse_ports(value).map(|_| value.into()).ok_or_else(bad)?,
            "udp-ports" => self.s.udp_ports = parse_ports(value).map(|_| value.into()).ok_or_else(bad)?,
            "timeout" => self.s.timeout = value.parse().ok().filter(|n| (1..=30).contains(n)).ok_or_else(bad)?,
            "lang" => {
                self.s.lang = match value {
                    "en" => Lang::En,
                    "tr" => Lang::Tr,
                    _ => return Err(bad()),
                };
                return self.save();
            }
            _ => return Err(bad()),
        }
        self.apply()
    }

    fn settings(&self) -> Done {
        let s = &self.s;
        let yes = |b: bool| if b { "on" } else { "off" };
        let boot = client::call(&Request::Status).ok().and_then(Result::ok).map_or("?", |st| yes(st.autostart));
        let mode = if s.list_mode == ListMode::Only { "only" } else { "except" };
        let lang = s.lang.t("tr", "en");
        for (k, v) in [
            ("method", s.strategy().id),
            ("mode", mode),
            ("boot", boot),
            ("dns", yes(s.dns)),
            ("adapt", yes(s.adapt)),
            ("voice", yes(s.voice)),
            ("tcp-ports", &s.tcp_ports),
            ("udp-ports", &s.udp_ports),
            ("timeout", &s.timeout.to_string()),
            ("ask-share", yes(s.ask_share)),
            ("lang", lang),
        ] {
            say(format!("{k:<10} {v}"));
        }
        Ok(())
    }

    fn status(&self) -> Done {
        let l = self.l;
        let st = self.call(&Request::Status)?;
        say(if st.running { l.t("Açık", "On") } else { l.t("Kapalı", "Off") });
        if let Some(s) = st.strategy.as_deref().and_then(strategy::find) {
            say(format!("{}: {} ({})", l.t("Yöntem", "Method"), names::strategy(s, l), s.id));
        }
        if st.adapting {
            say(l.t("Yeni ağa uygun ayar aranıyor.", "Looking for a setup that fits the new network."));
        }
        say(format!("{}: {}", l.t("Açılışta başlat", "Start at boot"), if st.autostart { l.t("evet", "yes") } else { l.t("hayır", "no") }));
        if let Some(c) = st.crashed {
            say(format!("{}\n{c}", l.t("Motor kendiliğinden kapandı:", "The engine stopped by itself:")));
        }
        Ok(())
    }

    fn setup(&self, yes: bool) -> Done {
        let l = self.l;
        system::changes(l).iter().for_each(|c| say(format!("- {c}")));
        if let Some(note) = other_zapret(l) {
            say(note);
        }
        if !yes {
            if !std::io::stdin().is_terminal() {
                return Err(l.t("Onay gerekli: unhush setup --yes", "Confirmation needed: unhush setup --yes").into());
            }
            if !ask(l.t("Kurulsun mu? [e/H]", "Install? [y/N]")) {
                return Err(l.t("Bir şey değişmedi.", "Nothing changed.").into());
            }
        }
        root_command("install", l)
    }

    /// Siteleri bir kez deneyip pencereli uygulamayla ayni raporu cikarir.
    fn report(&self) -> String {
        let mut settings = self.s.clone();
        let mut model = Model::new(|| {}, Real);
        let start = Instant::now();
        while model.reachable.is_none() {
            thread::sleep(Duration::from_millis(50));
            model.tick(start.elapsed().as_secs_f64(), &mut settings);
        }
        if !model.busy() {
            model.check_sites(&settings);
        }
        while model.busy() && start.elapsed() < Duration::from_secs(60) {
            thread::sleep(Duration::from_millis(50));
            model.tick(start.elapsed().as_secs_f64(), &mut settings);
        }
        problem_report(&settings, &model)
    }

    /// Nedeni soyler; istenirse duzeltip yeniden bakar.
    fn why(&mut self, yes: bool) -> Done {
        let l = self.l;
        let mut model = Model::new(|| {}, Real);
        let start = Instant::now();
        let wait = |model: &mut Model, s: &mut Settings, done: &dyn Fn(&Model) -> bool| {
            let from = start.elapsed();
            while !done(model) && start.elapsed() - from < Duration::from_secs(90) {
                thread::sleep(Duration::from_millis(50));
                model.tick(start.elapsed().as_secs_f64(), s);
            }
        };
        wait(&mut model, &mut self.s, &|m| m.reachable.is_some() && !m.busy());
        // Her duzeltmeden sonra baska bir neden cikabilir
        for _ in 0..4 {
            model.explain(&self.s);
            wait(&mut model, &mut self.s, &|m| matches!(m.why, Some(Why::Found(_))));
            let Some(Why::Found(cause)) = model.why.clone() else { return Err(l.t("Yanıt gelmedi.", "No answer came.").into()) };
            say(cause.text(l));
            if let Some(e) = &model.error {
                say(names::error(e, l));
            }
            let Some(fix) = cause.fix() else {
                return if cause == Cause::Fine { Ok(()) } else { Err(String::new()) };
            };
            if !yes && !ask(&format!("{}? {}", fix.label(l), l.t("[e/H]", "[y/N]"))) {
                return Err(String::new());
            }
            match fix {
                Fix::Find { deep } => return self.find(deep),
                Fix::Setup => return self.setup(yes),
                Fix::Stop(command) => run_as_root(&command, l)?,
                Fix::Start | Fix::SecureDns => {
                    model.fix(&mut self.s);
                    self.save()?;
                    wait(&mut model, &mut self.s, &|m| matches!(m.why, Some(Why::Found(_))) && !m.busy());
                }
            }
        }
        Err(String::new())
    }

    fn doctor(&self) -> Done {
        let l = self.l;
        say(format!("unhush {VERSION}, {}, {} {}", engine_version(), std::env::consts::OS, std::env::consts::ARCH));
        match self.call(&Request::Status) {
            Ok(st) => say(format!("{}: {}", l.t("Servis", "Service"), if st.running { l.t("açık", "on") } else { l.t("kapalı", "off") })),
            Err(e) => say(e),
        }
        say(format!("{}: {}", l.t("Sağlayıcı", "Provider"), isp::current().map_or("?".into(), |i| format!("{} (AS{})", i.name, i.asn))));
        if system::SUPPORTED {
            for c in system::checks(client::call(&Request::Status).is_ok(), self.s.selects_apps()) {
                let mark = match c.state {
                    system::State::Ok => "+",
                    system::State::Warn => "!",
                    system::State::Missing => "-",
                };
                say(format!("{mark} {}: {} {}", c.title(l), c.text(l), c.detail.replace('\n', ", ")));
                if let Some(fix) = c.fix.filter(|_| c.item != system::Item::Service) {
                    say(format!("    {}", system::manual(&fix)));
                }
            }
        }
        let found = diagnose::conflicts();
        if found.is_empty() {
            say(l.t("Çakışan bir program bulunamadı.", "No conflicting programs found."));
        }
        found.iter().for_each(|f| say(f.text(l)));
        Ok(())
    }

    /// Arka plandaki isciyi baslatir, komutu yollar, `each` true donene kadar olaylari verir.
    fn work(&self, command: Command, mut each: impl FnMut(Event) -> bool) {
        let (tx, rx) = mpsc::channel();
        let (out, events) = mpsc::channel();
        thread::spawn(move || {
            backend::run(Real, rx, Arc::new(AtomicBool::new(false)), |e| {
                let _ = out.send(e);
            })
        });
        let _ = tx.send(command);
        for e in events {
            if each(e) {
                break;
            }
        }
    }

    /// Hepsi aciliyorsa basarili: betikler cikis koduna bakabilir.
    fn test(&self) -> Done {
        let l = self.l;
        let targets = self.s.targets();
        let (mut left, mut bad) = (targets.len(), 0);
        self.work(Command::Check { targets: targets.clone(), timeout: self.s.timeout(), dns: self.s.dns }, |e| {
            if let Event::Site(i, state) = e {
                left -= 1;
                bad += usize::from(state != Site::Open);
                let text = match state {
                    Site::Open => l.t("açılıyor", "opens"),
                    Site::Dns => l.t("yanlış adres veriliyor (DNS engeli)", "wrong address given (DNS block)"),
                    Site::Blocked => l.t("açılmıyor", "blocked"),
                };
                say(format!("{:<24} {text}", targets[i].host));
            }
            left == 0
        });
        if bad > 0 {
            return Err(l.t("Açılmayan site var. Dene: unhush find", "Some sites do not open. Try: unhush find").into());
        }
        Ok(())
    }

    fn find(&mut self, deep: bool) -> Done {
        let l = self.l;
        let was_on = self.call(&Request::Status)?.running;
        let live = std::io::stdout().is_terminal();
        let started = Instant::now();
        let mut total = candidates(deep).len();
        let mut before = vec![];
        let (mut tried, mut result, mut error) = (vec![], (Outcome::Cancelled, None), None);
        if live {
            print!("{}", l.t("Deneniyor…", "Trying…"));
            let _ = std::io::stdout().flush();
        }
        self.work(Command::Find { config: self.s.engine_config(), timeout: self.s.timeout(), was_on, deep }, |e| {
            match e {
                Event::Order(ids) => total = ids.len(),
                Event::Before(sites) => before = sites,
                Event::Tried(t) => {
                    tried.push(t);
                    let n = tried.len();
                    let name = strategy::find(t.id).map(|s| names::strategy(s, l)).unwrap_or_default();
                    let line = format!("{n:>2}/{total}  {name:<20} {}/{} {}", t.opened, t.of, l.t("açıldı", "opened"));
                    say(if live { format!("\r\x1b[K{line}") } else { line });
                }
                Event::Failed(e) => error = Some(names::error(&e, l)),
                Event::Finished(outcome, best) => {
                    result = (outcome, best);
                    return true;
                }
                _ => {}
            }
            false
        });
        if live {
            print!("\r\x1b[K");
        }
        if let Some(e) = error {
            return Err(e);
        }
        let took = Some(started.elapsed());
        let done = match result {
            (Outcome::Found, Some(id)) => {
                self.s.strategy = id.into();
                self.save()?;
                say(format!("{}: {} ({id})", l.t("Bulundu ve açıldı", "Found and turned on"), names::strategy(self.s.strategy(), l)));
                Ok(())
            }
            (outcome, _) => Err(names::outcome(outcome, deep, l).1.into()),
        };
        if live && std::io::stdin().is_terminal() {
            self.offer_share(Finder { deep, results: tried, before, took, outcome: Some(result.0), ..Finder::default() })?;
        }
        done
    }

    /// Betikte calisirken sorulmaz.
    fn offer_share(&mut self, finder: Finder) -> Done {
        let l = self.l;
        let mut model = Model::new(|| {}, Real);
        model.finder = Some(finder);
        if !model.asks_share(&self.s) {
            return Ok(());
        }
        let report = share_report(&self.s, &model);
        say(l.t(
            "\nBu sonucu paylaşmak ister misin? Aynı sağlayıcıyı kullananlara yardım eder.\nSağlayıcının adı ve ülken de kaydedilir; IP adresin ve kendi eklediğin siteler kaydedilmez.",
            "\nShare this result? It helps others on your provider.\nYour provider's name and country are saved too; your IP address and the sites you added yourself are not.",
        ));
        loop {
            print!(
                "{} ",
                l.t("[e] gönder  [h] hayır  [b] bir daha sorma  [g] ne gideceğini göster:", "[y] send  [n] no  [x] don't ask again  [s] show what is sent:")
            );
            let _ = std::io::stdout().flush();
            let mut answer = String::new();
            let _ = std::io::stdin().read_line(&mut answer);
            match answer.trim().to_lowercase().as_str() {
                "e" | "evet" | "y" | "yes" => {
                    let sent = share::send(&report);
                    say(if sent { l.t("Gönderildi, teşekkürler!", "Sent, thank you!") } else { l.t("Gönderilemedi.", "Could not be sent.") });
                }
                "g" | "s" => {
                    say(&report);
                    continue;
                }
                "b" | "x" => {
                    self.s.ask_share = false;
                    return self.save();
                }
                _ => {}
            }
            return Ok(());
        }
    }
}
