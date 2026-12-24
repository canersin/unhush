//! Uygulamanin durumu ve istekleri; Android'e ozgu bir sey icermez, masaustunde sinanir.
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::{sync::OnceLock, time::Instant};
use unhush_core::{
    backend::World,
    community::{self, Problem},
    model::*,
    names,
    strategy::{self, Engine},
    transfer,
    update::{self, Download},
    why::Cause,
};
use unhush_palette::{custom_color::to_hex, MonetPaletteKind, MonetTheme};

/// Bulunan yeni surum
pub static UPDATE: OnceLock<String> = OnceLock::new();

#[derive(Debug, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Act {
    Toggle,
    /// Kapaliysa ac: sistem uygulamayi yeniden baslatti, karo ya da "her zaman acik VPN" istedi
    Resume,
    /// Telefon acildi: yalniz ayari aciksa
    Boot,
    Find {
        deep: bool,
    },
    CancelFind,
    Check,
    Autostart {
        on: bool,
    },
    AddSite {
        text: String,
    },
    RemoveSite {
        site: String,
    },
    Preset {
        index: usize,
        on: bool,
    },
    /// Siteler sayfasi acildi; `again`: ulasilamamisti, yeniden dene
    Lists {
        again: bool,
    },
    /// `state`teki sirasiyla topluluk listesi: ekle ya da kaldir
    List {
        index: usize,
        add: bool,
    },
    /// Dokunulan ya da yapistirilan liste baglantisi: hemen eklenir, `Arrived` ile onaylanir ya da kaldirilir
    OpenLink {
        text: String,
    },
    Arrived {
        keep: bool,
    },
    /// Gelen listelerin moduna gec
    ArrivedMode,
    /// Bir sitedeki sorunu bildir
    Problem {
        site: String,
        broken: bool,
    },
    ProblemEdited,
    Method {
        id: String,
    },
    /// Telefon baska bir aga gecti
    NetworkChanged,
    /// Ayarlarin bir kismi
    Set {
        settings: Map<String, Value>,
    },
    Reset,
    /// Arama sonucunu yolla
    Share,
    /// "Neden acilmiyor?" ve bulunan nedenin cozumu
    Why,
    Fix,
    /// Baskasindan alinan ayar
    Import {
        code: String,
    },
}

pub struct App {
    pub settings: Settings,
    pub model: Model,
    saved: Vec<u8>,
    started: Instant,
    /// Servis yanit verince acilacak; true: ayara bakmadan
    pending: Option<bool>,
}

pub fn engine_for(root: bool) -> Engine {
    if root {
        Engine::Zapret2
    } else {
        Engine::ByeDpi
    }
}

impl App {
    /// `strategy::set_engine` once cagrilmis olmali.
    pub fn new(mut settings: Settings, wake: impl Fn() + Send + 'static, world: impl World) -> Self {
        // Oteki modun yontemi bu motorda yoktur
        settings.strategy = settings.strategy().id.into();
        Self { settings, model: Model::new(wake, world), saved: vec![], started: Instant::now(), pending: None }
    }

    pub fn act(&mut self, act: Act) {
        let (m, s) = (&mut self.model, &mut self.settings);
        match act {
            Act::Toggle if m.can_toggle() => m.toggle_power(s),
            Act::Toggle => {}
            Act::Resume => self.pending = Some(true),
            Act::Boot => self.pending = Some(false),
            Act::Find { deep } if m.can_toggle() => m.find(s, deep),
            Act::Find { .. } => {}
            Act::CancelFind => m.cancel_find(),
            Act::Check => m.check_sites(s),
            Act::NetworkChanged => m.network_changed(),
            Act::Autostart { on } => m.set_autostart(on),
            Act::AddSite { text } if m.open_link(&text, s) => {}
            Act::AddSite { text } => {
                if let Some(site) = parse_domain(&text) {
                    let list = list(s);
                    if !list.contains(&site) {
                        list.insert(0, site);
                    }
                }
            }
            Act::RemoveSite { site } => s.remove_site(&site),
            Act::Preset { index, on } => {
                if let Some(app) = m.apps(s).get(index).filter(|x| on == !has(s, x)) {
                    m.toggle_app(app, s);
                }
            }
            Act::Lists { again } => m.load_lists(again),
            Act::List { index, add } => {
                if let Some(list) = m.packs(s).get(index) {
                    if add {
                        m.add_list(list, s);
                    } else {
                        m.drop_list(list, s);
                    }
                }
            }
            Act::OpenLink { text } => {
                m.open_link(&text, s);
            }
            Act::Arrived { keep } => {
                if keep {
                    m.arrived.clear();
                } else {
                    m.drop_arrived(s);
                }
            }
            Act::ArrivedMode => s.list_mode = m.arrived.first().map_or(s.list_mode, |x| x.mode),
            Act::Problem { site, broken } => {
                if let Some(site) = parse_domain(&site) {
                    m.report_problem(&site, if broken { Problem::Broken } else { Problem::Blocked });
                }
            }
            Act::ProblemEdited if m.problem != Share::Sending => m.problem = Share::Ask,
            Act::ProblemEdited => {}
            Act::Method { id } => {
                if let Some(found) = strategy::find(&id) {
                    s.strategy = found.id.into();
                    m.finder = None;
                }
            }
            Act::Set { settings } => {
                let mut all = serde_json::to_value(&*s).unwrap_or_default();
                if let Some(all) = all.as_object_mut() {
                    // Mod ayri bir istekle degisir: motor da degismeli
                    all.extend(settings.into_iter().filter(|(k, _)| k != "root"));
                }
                if let Ok(new) = serde_json::from_value(all) {
                    *s = new;
                }
            }
            Act::Share => m.send_share(s),
            Act::Why if !m.busy() => m.explain(s),
            Act::Fix if !m.busy() => drop(m.fix(s)),
            Act::Why | Act::Fix => {}
            Act::Import { code } => {
                if let Some(new) = transfer::import(&code, s) {
                    *s = new;
                }
            }
            Act::Reset => *s = Settings { lang: s.lang, root: s.root, ..Settings::default() },
        }
    }

    /// Bekleyen olaylari isler; ayar degistiyse true (kaydedilmeli).
    pub fn tick(&mut self) -> bool {
        self.model.tick(self.started.elapsed().as_secs_f64(), &mut self.settings);
        if let (Some(force), Some(ready)) = (self.pending, self.model.reachable) {
            if !ready || self.model.can_toggle() {
                self.pending = None;
            }
            if ready && self.model.can_toggle() && self.model.power == Power::Off && (force || self.model.autostart) {
                self.model.toggle_power(&self.settings);
            }
        }
        let now = serde_json::to_vec(&self.settings).unwrap_or_default();
        let changed = !self.saved.is_empty() && now != self.saved;
        self.saved = now;
        changed
    }

    pub fn state(&self, tunnel: bool) -> Value {
        let (m, s, l) = (&self.model, &self.settings, self.settings.lang);
        let method = |id: &'static str| strategy::find(id).map(|x| names::strategy(x, l)).unwrap_or_default();
        let finder = m.finder.as_ref().map(|f| {
            let done = f.outcome.map(|o| names::outcome(o, f.deep, l));
            json!({
                "deep": f.deep, "total": f.total(), "current": names::strategy(f.current(), l), "cancelling": m.cancelling(),
                "tried": f.results.iter().map(|t| json!({ "id": t.id, "name": method(t.id), "opened": t.opened, "of": t.of })).collect::<Vec<_>>(),
                "title": done.map(|d| d.0), "text": done.map(|d| d.1),
                "more": matches!(f.outcome, Some(Outcome::NoneWorked)) && !f.deep,
            })
        });
        // Derin aramaninkiler yalniz secildiyse ya da denendiyse gorunur
        let tried = |id| m.finder.as_ref().is_some_and(|f| f.result(id).is_some());
        let extra: Vec<_> = strategy::all()[quick().len()..].iter().filter(|x| x.id == s.strategy().id || tried(x.id)).collect();
        let sites = if s.list_mode == ListMode::Only { &s.sites } else { &s.except };
        let presets = m.apps(s).iter().map(|p| json!({ "name": p.name.get(l), "on": has(s, p) })).collect::<Vec<_>>();
        let why = m.why.as_ref().map(|w| match w {
            Why::Looking => json!({ "looking": true }),
            Why::Found(c) => json!({ "looking": false, "fine": *c == Cause::Fine, "text": c.text(l), "fix": c.fix().map(|f| f.label(l)) }),
        });
        let download = match update::download_state() {
            Download::Idle => json!({ "state": "Idle" }),
            Download::Loading(n) => json!({ "state": "Loading", "percent": n }),
            Download::Ready(file) => json!({ "state": "Ready", "file": file }),
            Download::Failed => json!({ "state": "Failed" }),
        };
        let packs = m.packs(s);
        let lists: Vec<_> = packs
            .iter()
            .enumerate()
            .map(|(i, x)| {
                json!({ "index": i, "name": x.name.get(l), "about": x.about.get(l), "sites": x.sites, "new": x.missing(s).len(), "on": s.has_list(x), "white": x.mode == ListMode::Only, "effect": (x.mode != s.list_mode).then(|| community::effect(x.mode, l)), "link": x.link() })
            })
            .collect();
        let community = json!({
            "state": match m.lists { Lists::Ready(_) => "Ready", Lists::Failed => "Failed", _ => "Loading" },
            "lists": lists, "change": m.change.map(|c| json!({ "added": c.added, "removed": c.removed, "shared": c.shared })), "problem": format!("{:?}", m.problem), "can_report": m.share_open,
            "page": community::page(),
            "arrived": m.arrived.first().map(|x| json!({ "name": community::names(&m.arrived, l), "sites": community::all_sites(&m.arrived), "white": x.mode == ListMode::Only, "effect": community::effect(x.mode, l), "note": community::other_mode(x.mode, s.list_mode, l) })),
            "link": (!sites.is_empty()).then(|| community::link(s.list_mode, "", sites)),
        });
        let busy = m.power != Power::Off || m.finding() || self.pending.is_some();
        json!({
            "power": format!("{:?}", m.power), "reachable": m.reachable, "adapting": m.adapting, "finding": m.finding(),
            "can_toggle": m.can_toggle(), "busy": m.busy(), "autostart": m.autostart, "settling": m.settling(),
            "keep": busy, "tunnel": tunnel,
            "sites": m.sites.iter().map(|(t, x)| json!({ "name": t.name, "host": t.host, "state": format!("{x:?}") })).collect::<Vec<_>>(),
            "error": m.error.as_ref().map(|e| names::error(e, l)), "crashed": m.crashed, "reverted": m.reverted,
            "conflicts": m.conflicts.iter().map(|c| c.text(l)).collect::<Vec<_>>(),
            "finder": finder, "presets": presets, "list": sites,
            "method": { "id": s.strategy().id, "name": names::strategy(s.strategy(), l), "text": names::description(s.strategy(), l), "params": s.strategy().params },
            "methods": extra.into_iter().chain(quick()).map(|x| json!({ "id": x.id, "name": names::strategy(x, l), "text": names::description(x, l) })).collect::<Vec<_>>(),
            "tcp_ok": valid_ports(&s.tcp_ports), "udp_ok": valid_ports(&s.udp_ports),
            "settings": s, "colors": colors(s),
            "share": m.asks_share(s).then(|| json!({ "state": format!("{:?}", m.share), "report": share_report(s, m) })),
            "why": why, "download": download, "community": community,
            "update": UPDATE.get(), "update_page": update::page(),
            "version": unhush_core::VERSION, "engine": unhush_core::engine_version(),
        })
    }
}

/// Uygulama grubunun butun siteleri listede mi
fn has(s: &Settings, app: &community::List) -> bool {
    app.sites.iter().all(|x| s.list(s.list_mode).contains(x))
}

fn list(s: &mut Settings) -> &mut Vec<String> {
    match s.list_mode {
        ListMode::Only => &mut s.sites,
        ListMode::Except => &mut s.except,
    }
}

/// None: telefonun kendi renkleri (Material You)
fn colors(s: &Settings) -> Option<Value> {
    let kind = MonetPaletteKind::from_config_name(&s.theme_palette);
    if matches!(kind, MonetPaletteKind::System | MonetPaletteKind::Wallpaper) {
        return None;
    }
    let t = MonetTheme::with_custom(kind, &s.theme_custom_color);
    let mut out = Map::new();
    macro_rules! roles {
        ($($role:ident)*) => { $(out.insert(stringify!($role).into(), to_hex(t.$role).into());)* };
    }
    roles!(primary on_primary primary_container on_primary_container secondary on_secondary secondary_container on_secondary_container
        tertiary on_tertiary tertiary_container on_tertiary_container background surface surface_dim surface_bright
        surface_container_lowest surface_container_low surface_container surface_container_high surface_container_highest
        on_surface on_surface_variant outline outline_variant error error_container on_error on_error_container success warning);
    Some(out.into())
}

/// Yapistirilan kod ne yapacak; gecersizse null
pub fn preview(code: &str, s: &Settings) -> Value {
    let Some(new) = transfer::import(code, s) else { return Value::Null };
    let sites = if new.list_mode == ListMode::Only { &new.sites } else { &new.except };
    json!({ "method": transfer::same_method(code, s).then(|| names::strategy(new.strategy(), s.lang)), "sites": sites.len() })
}

/// Secilebilecek hazir renkler
pub fn palettes(s: &Settings) -> Value {
    MonetPaletteKind::ALL.iter().map(|k| json!({ "id": format!("{k:?}"), "name": k.display_name(s.lang), "color": to_hex(k.swatch_color()) })).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io,
        sync::{Arc, Mutex},
        time::Duration,
    };
    use unhush_core::{
        net::Site,
        proto::{Request, Response, Status},
    };

    #[derive(Clone, Default)]
    struct Fake(Arc<Mutex<Status>>);

    impl World for Fake {
        fn call(&self, request: &Request) -> io::Result<Response> {
            let mut s = self.0.lock().unwrap();
            match request {
                Request::Start(c) | Request::Try(c) | Request::TryMany(c, _) => (s.running, s.strategy) = (true, Some(c.strategy.clone())),
                Request::Stop => (s.running, s.strategy) = (false, None),
                Request::Autostart(on) => s.autostart = *on,
                Request::Status | Request::NetworkChanged => {}
            }
            Ok(Ok(s.clone()))
        }
        fn send_problem(&self, report: &str) -> bool {
            report.contains("example.com")
        }
        fn lists(&self) -> Option<Vec<community::List>> {
            community::parse(include_bytes!("../../../server/share/lists.json"))
        }
        fn popular(&self) -> Vec<&'static str> {
            vec![]
        }
        fn check(&self, _: &str, _: Duration, on: bool, _: bool) -> Site {
            if on {
                Site::Open
            } else {
                Site::Blocked
            }
        }
    }

    fn until(app: &mut App, what: impl Fn(&App) -> bool) {
        for _ in 0..500 {
            app.tick();
            if what(app) {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("beklenen durum gelmedi");
    }

    fn act(app: &mut App, text: &str) {
        app.act(serde_json::from_str(text).unwrap());
    }

    #[test]
    fn requests_from_the_interface_work() {
        let world = Fake::default();
        let mut app = App::new(Settings::default(), || {}, world.clone());
        // Telefon acildi ama ayar kapali: acilmaz
        act(&mut app, r#"{"do":"boot"}"#);
        until(&mut app, |a| a.pending.is_none() && !a.model.busy());
        assert!(!world.0.lock().unwrap().running);
        act(&mut app, r#"{"do":"resume"}"#);
        until(&mut app, |a| a.model.power == Power::On && !a.model.busy());
        let s = app.state(true);
        assert_eq!((s["power"].as_str(), s["keep"].as_bool(), s["sites"][0]["state"].as_str()), (Some("On"), Some(true), Some("Open")));

        act(&mut app, r#"{"do":"add_site","text":"https://www.Example.com/a"}"#);
        act(&mut app, r#"{"do":"set","settings":{"dns":false,"theme_palette":"Ocean","root":true}}"#);
        assert!(app.tick(), "ayar degisti, kaydedilmeli");
        let s = app.state(true);
        assert!(s["list"][0].as_str().unwrap().contains("example.com"));
        assert_eq!((s["settings"]["dns"].as_bool(), s["settings"]["root"].as_bool()), (Some(false), Some(false)));
        assert!(s["colors"]["primary"].as_str().unwrap().starts_with('#'));
        act(&mut app, r#"{"do":"set","settings":{"theme_palette":"System","timeout":"bozuk"}}"#);
        assert_eq!(app.settings.theme_palette, "Ocean", "bozuk istek hicbir seyi degistirmez");

        let code = transfer::export(&Settings { sites: vec!["example.org".into()], ..Settings::default() });
        assert_eq!(preview(&code, &app.settings)["sites"], 1);
        assert!(preview("bozuk", &app.settings).is_null());
        app.act(Act::Import { code });
        assert_eq!((app.settings.sites.as_slice(), app.settings.theme_palette.as_str()), (&["example.org".to_owned()][..], "Ocean"));
        assert!(app.state(true)["share"].is_null(), "arama yokken paylasma sorulmaz");
        act(&mut app, r#"{"do":"why"}"#);
        assert_eq!(app.state(true)["why"]["looking"], true);
        until(&mut app, |a| !a.model.busy());
        let why = &app.state(true)["why"];
        assert!(why["looking"] == false && why["fine"].is_boolean() && !why["text"].as_str().unwrap().is_empty(), "{why}");

        app.settings.sites = vec!["mine.com".into()];
        act(&mut app, r#"{"do":"lists","again":false}"#);
        until(&mut app, |a| matches!(a.model.lists, Lists::Ready(_)));
        let first = &app.state(true)["community"]["lists"][0];
        assert!(first["new"].as_u64().unwrap() > 1 && first["link"].as_str().unwrap().contains("/l#only:"), "{first}");
        act(&mut app, r#"{"do":"list","index":0,"add":true}"#);
        assert!(app.settings.sites.len() > 1 && app.settings.sites.ends_with(&["mine.com".to_owned()]));
        act(&mut app, r#"{"do":"list","index":0,"add":false}"#);
        act(&mut app, r#"{"do":"list","index":99,"add":true}"#);
        assert_eq!(app.settings.sites, ["mine.com"]);
        let link = community::link(ListMode::Only, "", &["new.com".into(), "mine.com".into()]);
        app.act(Act::OpenLink { text: link });
        assert_eq!(app.state(true)["community"]["arrived"]["sites"], json!(["new.com", "mine.com"]));
        assert_eq!(app.settings.sites, ["new.com", "mine.com"]);
        act(&mut app, r#"{"do":"arrived","keep":false}"#);
        assert_eq!(app.settings.sites, ["mine.com"]);
        act(&mut app, r#"{"do":"problem","site":"https://example.com/a","broken":false}"#);
        until(&mut app, |a| a.model.problem == Share::Sent);
        assert!(serde_json::from_str::<Act>(r#"{"do":"shell","text":"id"}"#).is_err());
    }
}
