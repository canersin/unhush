//! Terminal ekrani: durum, sonuclar, trafik, liste, yontem, ayar ve gunluk ayni anda gorunur. Durumu pencereli
//! uygulamayla ayni `Model` tutar; burasi yalniz panelleri cizer, tuslari ve fareyi isler.
mod look;
mod traffic;

use crate::{other_zapret, root_command, run_as_root, Done};
use look::{graph, meter, Look};
use ratatui::{
    crossterm::{
        event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind},
        execute,
    },
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, BorderType, Clear, List, ListItem, ListState, Paragraph, Wrap},
    DefaultTerminal, Frame,
};
use std::{
    borrow::Cow,
    collections::{HashMap, VecDeque},
    io::IsTerminal,
    sync::{Arc, OnceLock},
    time::{Duration, Instant},
};
use traffic::{human, Traffic};
use unhush_core::{
    apps,
    backend::{Real, World},
    community::{self, Problem},
    config::AppMode,
    console,
    i18n::Lang,
    model::{issue_url, parse_domain, problem_report, quick, valid_ports, ListMode, Lists, Model, Outcome, Power, Settings, Share, SiteState, Why},
    names, strategy,
    system::{self, open_page},
    update,
    why::Fix,
    VERSION,
};
use unhush_palette::{MonetPaletteKind, MonetTheme};

const LINUX: bool = unhush_core::system::SUPPORTED;
/// Acikken siteler bu arayla kendiliginden denenir
const RECHECK: Duration = Duration::from_secs(60);
/// Bir sitenin yaninda gosterilen eski sonuclar
const HISTORY: usize = 10;

/// Secilebilen paneller
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Panel {
    Status,
    Sites,
    Methods,
    Settings,
}

const PANELS: [Panel; 4] = [Panel::Status, Panel::Sites, Panel::Methods, Panel::Settings];

/// Elle yazilan ayarlar
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Field {
    Site,
    /// Sorunu bildirilecek site
    Problem(Problem),
    App,
    TcpPorts,
    UdpPorts,
    Timeout,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Act {
    None,
    /// Listeleri gosterilen ulke
    Country,
    Power,
    Find {
        deep: bool,
    },
    CancelFind,
    Check,
    Service(Service),
    Mode,
    /// `Model::apps` sirasiyla
    Group(usize),
    /// Topluluk listelerini getir, `Model::packs` sirasindakini ekle ya da kaldir
    Lists,
    List(usize),
    /// Baglantiyla gelen listeyi kaldir
    DropArrived,
    RemoveSite(String),
    Apps,
    RemoveApp(String),
    Method(&'static str),
    Dns,
    Adapt,
    Voice,
    Boot,
    /// Konsol ve TV icin proxy
    Console,
    Lang,
    Report,
    /// Arama sonucunu yolla
    Share,
    AskShare,
    /// Yeni surumun sayfasi
    Update,
    /// "Neden acilmiyor?" ve bulunan nedenin cozumu
    Why,
    Fix,
    /// Sonraki (1) ya da onceki (-1) renk temasi
    Theme(i8),
    Edit(Field),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Service {
    Install,
    Remove,
}

/// Rengin anlami; karsiligi temadan gelir.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tone {
    Plain,
    Muted,
    Ok,
    Warn,
    Bad,
}

struct Row {
    left: String,
    right: String,
    tone: Tone,
    act: Act,
    /// Ayni isi her panelden yapan tus
    key: &'static str,
    /// Satir seciliyken altta gorunur
    note: Cow<'static, str>,
}

fn row(left: impl Into<String>, right: impl Into<String>, act: Act) -> Row {
    Row { left: left.into(), right: right.into(), tone: Tone::Plain, act, key: "", note: "".into() }
}

impl Row {
    fn tone(self, tone: Tone) -> Self {
        Self { tone, ..self }
    }
    fn key(self, key: &'static str) -> Self {
        Self { key, ..self }
    }
    fn note(self, note: impl Into<Cow<'static, str>>) -> Self {
        Self { note: note.into(), ..self }
    }
}

/// Bir satir asagi ya da yukari; bos satirlarda durmaz.
fn step(rows: &[Row], at: usize, down: bool) -> usize {
    let stop = |i: &usize| rows[*i].act != Act::None;
    let found = if down { (at + 1..rows.len()).find(stop) } else { (0..at).rev().find(stop) };
    found.unwrap_or(at)
}

struct Tui {
    s: Settings,
    model: Model,
    focus: usize,
    cursor: [usize; PANELS.len()],
    input: Option<(Field, String)>,
    confirm: Option<Service>,
    help: bool,
    /// Gosterilen sorun raporu ve kaydirilan satir
    report: Option<(String, u16)>,
    message: String,
    /// Onaylandi: ekran birakilip root olarak calistirilacak
    root: Option<Service>,
    /// Ekran birakilip calistirilacak komut: cakisan programin servisini kapatir
    stop: Option<Vec<String>>,
    /// Degisiklik servise henuz ulasmamis olabilir: cikis onu bekler
    owes: bool,
    quit: bool,
    started: Instant,
    saved: Vec<u8>,
    rgb: bool,
    look: Look,
    traffic: Traffic,
    /// Adrese gore son sonuclar, eskiden yeniye
    history: HashMap<String, VecDeque<SiteState>>,
    checked: Instant,
    /// Son cizimdeki listeler: panel, yeri ve ustte gizli kalan satir sayisi
    hit: Vec<(usize, Rect, usize)>,
    update: Arc<OnceLock<String>>,
}

pub fn run(settings: Settings) -> Done {
    let l = settings.lang;
    if !(std::io::stdin().is_terminal() && std::io::stdout().is_terminal()) {
        return Err(l.t("Bu ekran yalnız terminalde açılır.", "This screen needs a terminal.").into());
    }
    let mut tui = Tui::new(settings, Real, look::rgb());
    let found = tui.update.clone();
    update::watch(move |v| drop(found.set(v)));
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(std::io::stdout(), DisableMouseCapture);
        hook(info);
    }));
    let mut terminal = enter();
    let done = tui.run(&mut terminal);
    leave();
    done
}

fn enter() -> DefaultTerminal {
    let terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture);
    terminal
}

fn leave() {
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    // Yoldaki fare hareketleri kabuga yazi olarak dusmesin
    while event::poll(Duration::from_millis(50)).unwrap_or(false) && event::read().is_ok() {}
    ratatui::restore();
}

fn look_of(s: &Settings, rgb: bool) -> Look {
    Look::new(&MonetTheme::with_custom(MonetPaletteKind::from_config_name(&s.theme_palette), &s.theme_custom_color), rgb)
}

impl Tui {
    fn new(s: Settings, world: impl World, rgb: bool) -> Self {
        let saved = serde_json::to_vec(&s).unwrap_or_default();
        Self {
            model: Model::new(|| {}, world),
            look: look_of(&s, rgb),
            s,
            focus: 0,
            cursor: [0; PANELS.len()],
            input: None,
            confirm: None,
            help: false,
            report: None,
            message: String::new(),
            root: None,
            stop: None,
            owes: false,
            quit: false,
            started: Instant::now(),
            saved,
            rgb,
            traffic: Traffic::default(),
            history: HashMap::new(),
            checked: Instant::now(),
            hit: vec![],
            update: Arc::default(),
        }
    }

    fn run(&mut self, terminal: &mut DefaultTerminal) -> Done {
        loop {
            self.traffic.tick();
            self.step();
            self.save();
            if self.done() {
                return Ok(());
            }
            terminal.draw(|f| self.draw(f)).map_err(|e| e.to_string())?;
            if event::poll(Duration::from_millis(100)).map_err(|e| e.to_string())? {
                match event::read().map_err(|e| e.to_string())? {
                    Event::Key(k) if k.kind != KeyEventKind::Release => {
                        if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
                            return Ok(());
                        }
                        self.key(k.code);
                    }
                    Event::Mouse(m) => self.mouse(m),
                    _ => {}
                }
            }
            if let Some(command) = self.stop.take() {
                self.stop_program(&command, terminal);
            }
            if let Some(service) = self.root.take() {
                self.as_root(service, terminal);
            }
        }
    }

    fn step(&mut self) {
        // Cok hizli biten deneme de kacmasin: once ve sonra bakilir
        let checking = self.model.any(SiteState::Checking);
        let finding = self.model.finding();
        self.model.tick(self.started.elapsed().as_secs_f64(), &mut self.s);
        let idle = !self.model.busy() && !self.model.settling();
        if idle {
            self.owes = false;
        }
        // Bir deneme bitti: sonuclari gecmise yaz
        if checking && !self.model.any(SiteState::Checking) {
            self.checked = Instant::now();
            for (target, state) in self.model.sites.iter().filter(|(_, s)| *s != SiteState::Unknown) {
                let old = self.history.entry(target.host.clone()).or_default();
                old.push_back(*state);
                if old.len() > HISTORY {
                    old.pop_front();
                }
            }
        }
        // Imlec aramayi izler, bitince secilende durur
        if finding {
            let id = self.model.finder.as_ref().filter(|_| self.model.finding()).map_or(self.s.strategy().id, |f| f.current().id);
            if let Some(i) = self.methods().iter().position(|r| r.act == Act::Method(id)) {
                self.cursor[2] = i;
            }
        }
        if idle && self.model.power == Power::On && !self.model.adapting && self.checked.elapsed() > RECHECK {
            self.model.check_sites(&self.s);
        }
    }

    fn save(&mut self) {
        let now = serde_json::to_vec(&self.s).unwrap_or_default();
        if now != self.saved {
            self.saved = now;
            self.look = look_of(&self.s, self.rgb);
            if let Err(e) = self.s.save() {
                self.message = format!("{} {e}", self.s.lang.t("Ayarlar kaydedilemedi:", "Settings could not be saved:"));
            }
        }
    }

    /// Yarida kalan arama motoru deneme ayariyla birakir; once onun bitmesi beklenir.
    fn done(&self) -> bool {
        self.quit && !self.owes && !self.model.finding()
    }

    /// Cakisan programin servisini kapatir; parolayi terminalde sudo sorar.
    fn stop_program(&mut self, command: &[String], terminal: &mut DefaultTerminal) {
        let l = self.s.lang;
        leave();
        let done = run_as_root(command, l);
        *terminal = enter();
        self.message = done.err().unwrap_or_default();
        self.model.explain(&self.s);
    }

    /// Parolayi sudo/doas normal terminalde kendisi sorar; bu ekran onu hic gormez.
    fn as_root(&mut self, service: Service, terminal: &mut DefaultTerminal) {
        let l = self.s.lang;
        leave();
        let action = match service {
            Service::Install => "install",
            Service::Remove => "uninstall",
        };
        self.message = match (root_command(action, l), service) {
            (Ok(()), Service::Install) => {
                l.t("Servis kuruldu. Şimdi f ile ağına uygun yöntemi bul.", "The service is installed. Now press f to find what works on your network.").into()
            }
            (Ok(()), Service::Remove) => l.t("Servis kaldırıldı.", "The service was removed.").into(),
            (Err(e), _) => {
                // Ekran geri gelince yukaridaki ayrintilar gorunmez olur
                eprintln!("{e}\n{}", l.t("Dönmek için Enter'a bas.", "Press Enter to go back."));
                let _ = std::io::stdin().read_line(&mut String::new());
                e
            }
        };
        *terminal = enter();
    }

    fn list(&mut self) -> &mut Vec<String> {
        match self.s.list_mode {
            ListMode::Only => &mut self.s.sites,
            ListMode::Except => &mut self.s.except,
        }
    }

    fn palette(&self) -> MonetPaletteKind {
        MonetPaletteKind::from_config_name(&self.s.theme_palette)
    }

    // ---- tuslar ve fare

    fn key(&mut self, code: KeyCode) {
        if let Some((field, value)) = &mut self.input {
            match code {
                KeyCode::Esc => self.input = None,
                KeyCode::Backspace => drop(value.pop()),
                KeyCode::Char(c) => value.push(c),
                KeyCode::Enter => {
                    let (field, value) = (*field, value.trim().to_owned());
                    self.submit(field, &value);
                }
                _ => {}
            }
            return;
        }
        if let Some(service) = self.confirm {
            match code {
                KeyCode::Enter => {
                    self.confirm = None;
                    self.root = Some(service);
                }
                KeyCode::Esc | KeyCode::Char('q') => self.confirm = None,
                _ => {}
            }
            return;
        }
        if std::mem::take(&mut self.help) {
            return;
        }
        if self.report.is_some() {
            return self.report_key(code);
        }
        let rows = self.rows(self.focus);
        let last = rows.len().saturating_sub(1);
        let at = self.cursor[self.focus].min(last);
        self.message.clear();
        self.cursor[self.focus] = match code {
            KeyCode::Char('q') => {
                self.quit = true;
                return self.model.cancel_find();
            }
            KeyCode::Char('?') => return self.help = true,
            KeyCode::Char('p') => return self.act(Act::Power),
            KeyCode::Char('f') => return self.act(if self.model.finding() { Act::CancelFind } else { Act::Find { deep: false } }),
            KeyCode::Char('d') => return self.act(Act::Find { deep: true }),
            KeyCode::Char('r') => return self.act(Act::Check),
            KeyCode::Char('w') => return self.act(if self.model.fix_offered().is_some() { Act::Fix } else { Act::Why }),
            KeyCode::Char('a') => return self.act(Act::Edit(Field::Site)),
            KeyCode::Char('m') => return self.act(Act::Mode),
            KeyCode::Char('l') => return self.act(Act::Lang),
            KeyCode::Char('g') => return self.act(Act::Report),
            KeyCode::Char('t') => return self.act(Act::Theme(1)),
            KeyCode::Char('T') => return self.act(Act::Theme(-1)),
            KeyCode::Tab | KeyCode::Right => return self.focus = (self.focus + 1) % PANELS.len(),
            KeyCode::BackTab | KeyCode::Left => return self.focus = (self.focus + PANELS.len() - 1) % PANELS.len(),
            KeyCode::Char(c @ '1'..='4') => return self.focus = c as usize - '1' as usize,
            KeyCode::Up | KeyCode::Char('k') => step(&rows, at, false),
            KeyCode::Down | KeyCode::Char('j') => step(&rows, at, true),
            KeyCode::PageUp => (0..10).fold(at, |at, _| step(&rows, at, false)),
            KeyCode::PageDown => (0..10).fold(at, |at, _| step(&rows, at, true)),
            KeyCode::Home => 0,
            KeyCode::End => last,
            KeyCode::Enter | KeyCode::Char(' ') => return self.act(rows[at].act.clone()),
            KeyCode::Delete | KeyCode::Char('x') if matches!(rows[at].act, Act::RemoveSite(_) | Act::RemoveApp(_)) => return self.act(rows[at].act.clone()),
            _ => return,
        };
    }

    fn report_key(&mut self, code: KeyCode) {
        let l = self.s.lang;
        let Some((text, top)) = &mut self.report else { return };
        match code {
            KeyCode::Down | KeyCode::Char('j') => *top = (*top + 1).min(text.lines().count() as u16),
            KeyCode::Up | KeyCode::Char('k') => *top = top.saturating_sub(1),
            KeyCode::Enter => {
                self.message = if open_page(&issue_url(text, l)) {
                    l.t("Tarayıcıda açıldı. Okuyup kendin gönder.", "Opened in your browser. Read it and send it yourself.").into()
                } else {
                    l.t("Burada tarayıcı yok. s ile dosyaya kaydet.", "There is no browser here. Press s to save it to a file.").into()
                };
            }
            KeyCode::Char('s') => {
                let path = Settings::dir().unwrap_or_default().join("report.txt");
                let saved = path.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&path, &*text));
                self.message = match saved {
                    Ok(()) => format!("{} {}", l.t("Kaydedildi:", "Saved:"), path.display()),
                    Err(e) => format!("{} {e}", l.t("Kaydedilemedi:", "Could not be saved:")),
                };
            }
            KeyCode::Esc | KeyCode::Char('q' | 'g') => {
                self.report = None;
                self.message.clear();
            }
            _ => {}
        }
    }

    fn mouse(&mut self, m: MouseEvent) {
        if self.input.is_some() || self.confirm.is_some() || self.help || self.report.is_some() || self.quit {
            return;
        }
        let Some((panel, area, hidden)) = self.hit.iter().copied().find(|(_, a, _)| a.contains(Position::new(m.column, m.row))) else { return };
        let rows = self.rows(panel);
        let at = self.cursor[panel].min(rows.len().saturating_sub(1));
        match m.kind {
            MouseEventKind::ScrollUp => self.cursor[panel] = step(&rows, at, false),
            MouseEventKind::ScrollDown => self.cursor[panel] = step(&rows, at, true),
            MouseEventKind::Down(MouseButton::Left) => {
                let i = hidden + usize::from(m.row - area.y);
                let again = self.focus == panel && at == i;
                self.focus = panel;
                self.message.clear();
                if let Some(r) = rows.get(i).filter(|r| r.act != Act::None) {
                    self.cursor[panel] = i;
                    // Yanlislikla site silinmesin: ilk tik secer, ikincisi siler
                    if again || !matches!(r.act, Act::RemoveSite(_) | Act::RemoveApp(_)) {
                        self.act(r.act.clone());
                    }
                }
            }
            _ => return,
        }
        self.focus = panel;
    }

    fn submit(&mut self, field: Field, value: &str) {
        let l = self.s.lang;
        let bad = match field {
            Field::Site if self.model.open_link(value, &mut self.s) => {
                (self.focus, self.cursor[1]) = (1, 0);
                None
            }
            Field::Problem(kind) => match parse_domain(value) {
                Some(d) => {
                    self.model.report_problem(&d, kind);
                    None
                }
                None => Some(l.t("Geçerli bir site adresi yaz.", "Enter a valid site address.")),
            },
            Field::Site => match parse_domain(value) {
                Some(d) if self.list().contains(&d) => Some(l.t("Bu site zaten listede.", "This site is already on the list.")),
                Some(d) => {
                    self.list().insert(0, d);
                    None
                }
                None => Some(l.t("Geçerli bir site adresi yaz.", "Enter a valid site address.")),
            },
            Field::App => match apps::resolve(&apps::installed(l), value) {
                Ok(a) => {
                    a.pick(&mut self.s.apps);
                    None
                }
                Err(close) if close.is_empty() => Some(l.t("Böyle bir uygulama yok. Liste: unhush apps list", "No such app. See: unhush apps list")),
                Err(_) => Some(l.t("Birden çok uygulamaya uyuyor, adını tam yaz.", "Matches more than one app, type the full name.")),
            },
            Field::TcpPorts | Field::UdpPorts if !valid_ports(value) => Some(l.t("Örnek: 443 ya da 80,443,50000-50100", "Example: 443 or 80,443,50000-50100")),
            Field::TcpPorts => {
                self.s.tcp_ports = value.into();
                None
            }
            Field::UdpPorts => {
                self.s.udp_ports = value.into();
                None
            }
            Field::Timeout => match value.parse().ok().filter(|n| (1..=30).contains(n)) {
                Some(n) => {
                    self.s.timeout = n;
                    None
                }
                None => Some(l.t("1 ile 30 arasında bir sayı yaz.", "Enter a number from 1 to 30.")),
            },
        };
        match bad {
            Some(why) => self.message = why.into(),
            None => {
                self.owes = true;
                self.input = None;
                self.message.clear();
            }
        }
    }

    /// Ortak siteler neden durdu, kullanici bilsin
    fn say_change(&mut self) {
        let l = self.s.lang;
        let Some(c) = self.model.change else { return };
        self.message = if c.shared > 0 {
            format!(
                "−{}, {} {}",
                c.removed,
                c.shared,
                l.t("ortak site kaldı (başka listede de var ya da senin).", "shared kept (in another list too, or your own).")
            )
        } else {
            format!("+{} −{}", c.added, c.removed)
        };
    }

    fn act(&mut self, act: Act) {
        let l = self.s.lang;
        let free = self.model.can_toggle() && !self.model.busy();
        let wait = l.t("Şu anki iş bitince olur.", "This can be done once the current task finishes.");
        // Arama, basladigi ayari kullanir ve sonunda kendi sectigini yazar
        let changes = !matches!(
            act,
            Act::None
                | Act::CancelFind
                | Act::Why
                | Act::Check
                | Act::Lang
                | Act::Report
                | Act::Share
                | Act::AskShare
                | Act::Update
                | Act::Lists
                | Act::Country
                | Act::Theme(_)
                | Act::Service(_)
                | Act::Edit(_)
        );
        if changes && self.model.finding() {
            self.message = wait.into();
            return;
        }
        self.owes |= changes;
        match act {
            Act::None => {}
            Act::Power if self.model.can_toggle() => self.model.toggle_power(&self.s),
            Act::Find { deep } if free => {
                self.model.find(&self.s, deep);
                self.focus = 2;
            }
            Act::Check if !self.model.busy() => self.model.check_sites(&self.s),
            Act::Boot if self.model.reachable == Some(true) => self.model.set_autostart(!self.model.autostart),
            Act::Console if self.model.reachable == Some(true) => self.model.set_console(!self.model.console),
            Act::Power | Act::Find { .. } | Act::Check | Act::Boot | Act::Console => {
                self.message = match self.model.reachable {
                    Some(false) => l.t("Önce arka plan servisi gerekli.", "The background service is needed first."),
                    _ => wait,
                }
                .into()
            }
            Act::CancelFind => self.model.cancel_find(),
            Act::Service(s) => self.confirm = Some(s),
            Act::Mode => self.s.list_mode = if self.s.list_mode == ListMode::Only { ListMode::Except } else { ListMode::Only },
            Act::Group(i) => {
                if let Some(list) = self.model.apps(&self.s).get(i) {
                    self.model.toggle_app(list, &mut self.s);
                    self.say_change();
                }
            }
            Act::Lists => self.model.load_lists(true),
            Act::Country => {
                if let Some(served) = self.model.ready_lists() {
                    self.s.country = served.next_place(&self.s.country);
                }
            }
            Act::List(i) => {
                if let Some(list) = self.model.packs(&self.s).get(i) {
                    if self.s.has_list(list) && list.missing(&self.s).is_empty() {
                        self.model.drop_list(list, &mut self.s);
                    } else {
                        self.model.add_list(list, &mut self.s);
                    }
                    self.say_change();
                }
            }
            Act::DropArrived => {
                self.model.drop_arrived(&mut self.s);
                self.say_change();
            }
            Act::Apps => {
                self.s.app_mode = match self.s.app_mode {
                    AppMode::All => AppMode::Only,
                    AppMode::Only => AppMode::Except,
                    AppMode::Except => AppMode::All,
                }
            }
            Act::RemoveApp(a) => self.s.apps.retain(|x| *x != a),
            Act::RemoveSite(d) => self.s.remove_site(&d),
            Act::Method(id) => self.s.strategy = id.into(),
            Act::Dns => self.s.dns ^= true,
            Act::Adapt => self.s.adapt ^= true,
            Act::Voice => self.s.voice ^= true,
            Act::Lang => self.s.lang = if l == Lang::Tr { Lang::En } else { Lang::Tr },
            Act::Report => self.report = Some((problem_report(&self.s, &self.model), 0)),
            Act::Share => self.model.send_share(&self.s),
            Act::AskShare => self.s.ask_share ^= true,
            Act::Update => {
                let page = update::page();
                self.message = if open_page(&page) { l.t("Tarayıcıda açıldı.", "Opened in your browser.").into() } else { page };
            }
            Act::Why if !self.model.busy() => self.model.explain(&self.s),
            Act::Fix if !self.model.busy() => match self.model.fix(&mut self.s) {
                Some(Fix::Setup) => self.confirm = Some(Service::Install),
                Some(Fix::Find { .. }) => self.focus = 2,
                Some(Fix::Stop(command)) => self.stop = Some(command),
                _ => {}
            },
            Act::Why | Act::Fix => self.message = wait.into(),
            Act::Theme(by) => {
                let all = MonetPaletteKind::ALL;
                let now = all.iter().position(|k| *k == self.palette()).unwrap_or(0) as i32;
                let next = all[(now + i32::from(by)).rem_euclid(all.len() as i32) as usize];
                self.s.theme_palette = format!("{next:?}");
            }
            Act::Edit(field) => {
                let value = match field {
                    Field::Site | Field::App | Field::Problem(_) => String::new(),
                    Field::TcpPorts => self.s.tcp_ports.clone(),
                    Field::UdpPorts => self.s.udp_ports.clone(),
                    Field::Timeout => self.s.timeout.to_string(),
                };
                self.input = Some((field, value));
            }
        }
    }

    // ---- satirlar

    fn rows(&self, panel: usize) -> Vec<Row> {
        match PANELS[panel] {
            Panel::Status => self.actions(),
            Panel::Sites => self.sites(),
            Panel::Methods => self.methods(),
            Panel::Settings => self.settings(),
        }
    }

    fn actions(&self) -> Vec<Row> {
        let (l, m) = (self.s.lang, &self.model);
        if m.reachable == Some(false) {
            let note = l.t(
                "Siteleri açan yetkili kısım. Bir kez kurulur, parolayı sistem sorar.",
                "The privileged part that opens sites. Installed once; your system asks for the password.",
            );
            let install = row(l.t("Arka plan servisini kur", "Install the background service"), "", Act::Service(Service::Install));
            return if LINUX { vec![install.tone(Tone::Ok).note(note)] } else { vec![] };
        }
        let on = matches!(m.power, Power::On | Power::Stopping);
        let power = row(if on { l.t("Kapat", "Turn off") } else { l.t("Aç", "Turn on") }, "", Act::Power).key("p");
        let find = match &m.finder {
            Some(_) if m.cancelling() => row(l.t("Durduruluyor…", "Stopping…"), "", Act::CancelFind),
            Some(_) if m.finding() => row(l.t("Aramayı durdur", "Stop the search"), "", Act::CancelFind).tone(Tone::Warn).key("f"),
            Some(f) if !f.deep && f.outcome == Some(Outcome::NoneWorked) => row(l.t("Derin ara", "Deep search"), "", Act::Find { deep: true })
                .key("d")
                .tone(Tone::Warn)
                .note(l.t("Daha çok yöntem dener, birkaç dakika sürer.", "Tries more methods and takes a few minutes.")),
            _ => row(l.t("Uygun yöntemi bul", "Find what works"), "", Act::Find { deep: false }).key("f").note(
                l.t("Yöntemleri senin sitelerinle dener, en iyisini seçip açar.", "Tries each method on your sites, picks the best one and turns it on."),
            ),
        };
        let check = row(l.t("Siteleri dene", "Check the sites"), "", Act::Check)
            .key("r")
            .note(l.t("Açıkken dakikada bir kendiliğinden de denenir.", "While on, this also happens by itself every minute."));
        let mut rows = vec![power.tone(if on { Tone::Bad } else { Tone::Ok }), find, check];
        rows.push(match m.fix_offered() {
            Some(fix) => row(fix.label(l), "", Act::Fix).key("w").tone(Tone::Warn),
            None => row(if m.why == Some(Why::Looking) { l.t("Bakılıyor…", "Looking…") } else { l.t("Neden açılmıyor?", "Why won't it open?") }, "", Act::Why)
                .key("w")
                .note(l.t("Bütün kontrolleri yapar, sorunu ve çözümünü söyler.", "Runs every check, then tells you the problem and how to fix it.")),
        });
        if m.asks_share(&self.s) {
            let note = l.t(
                "Aynı sağlayıcıyı kullananlara yardım eder. Sağlayıcı ve ülke de kaydedilir; IP adresin ve kendi eklediğin siteler kaydedilmez.",
                "Helps others on your provider. Your provider and country are saved too; your IP address and the sites you added yourself are not.",
            );
            let text = match m.share {
                Share::Ask => l.t("Sonucu paylaş", "Share the result"),
                Share::Sending => l.t("Gönderiliyor…", "Sending…"),
                Share::Sent => l.t("Gönderildi, teşekkürler!", "Sent, thank you!"),
                Share::Failed => l.t("Gönderilemedi, yeniden dene", "Not sent, try again"),
            };
            rows.push(row(text, "", Act::Share).tone(Tone::Ok).note(note));
        }
        if let Some(v) = self.update.get() {
            rows.push(
                row(format!("{} {v}", l.t("Yeni sürüm:", "New version:")), "", Act::Update)
                    .tone(Tone::Warn)
                    .note(l.t("Enter indirme sayfasını açar.", "Enter opens the download page.")),
            );
        }
        rows
    }

    fn sites(&self) -> Vec<Row> {
        let l = self.s.lang;
        let only = self.s.list_mode == ListMode::Only;
        let list = if only { &self.s.sites } else { &self.s.except };
        let (mode, note) = if only {
            (
                l.t("whitelist", "whitelist"),
                l.t(
                    "m: değiştir. Yalnız listedekilere uygulanır, ötekilere dokunulmaz. Önerilen.",
                    "m: switch. Applies only to the list, other sites are left alone. Recommended.",
                ),
            )
        } else {
            (
                l.t("blacklist", "blacklist"),
                l.t(
                    "m: değiştir. Listedekiler hariç her siteye uygulanır. Bozulan siteyi buraya ekle.",
                    "m: switch. Applies to every site except the list. Add a site here if it breaks.",
                ),
            )
        };
        let mut rows = vec![];
        if let Some(first) = self.model.arrived.first() {
            let what = format!("{} {}", l.t("Eklendi:", "Added:"), community::names(&self.model.arrived, l));
            rows.push(
                row(what, "×", Act::DropArrived)
                    .tone(Tone::Ok)
                    .note(l.t("Aşağıdaki siteler eklendi. Enter hepsini geri kaldırır.", "The sites below were added. Enter takes them off again.")),
            );
            rows.push(row(format!("  {}", community::effect(first.mode, l)), "", Act::None).tone(Tone::Muted));
            rows.extend(community::all_sites(&self.model.arrived).iter().map(|s| row(format!("  {s}"), "", Act::None).tone(Tone::Muted)));
            rows.push(row("", "", Act::None));
        }
        rows.extend([
            row(l.t("Mod", "Mode"), mode, Act::Mode).key("m").note(note),
            row(l.t("Site ekle", "Add a site"), "", Act::Edit(Field::Site))
                .key("a")
                .note(l.t("Site adresi ya da sana verilen liste bağlantısı.", "A site address or a list link you were given.")),
            row("", "", Act::None),
        ]);
        rows.extend(self.model.apps(&self.s).iter().enumerate().map(|(i, p)| {
            let on = p.sites.iter().all(|s| list.contains(s));
            row(format!("{} {}", if on { "■" } else { "□" }, p.name.get(l)), "", Act::Group(i))
                .tone(if on { Tone::Ok } else { Tone::Plain })
                .note(l.t("Hazır grup: Enter ekler ya da çıkarır.", "Ready-made group: Enter adds or removes it."))
        }));
        rows.push(row("", "", Act::None));
        let title = l.t("Topluluk listeleri", "Community lists");
        match &self.model.lists {
            Lists::Unasked => rows.push(row(title, "", Act::Lists).note(l.t("Enter hazır listeleri getirir.", "Enter loads the ready-made lists."))),
            Lists::Loading => rows.push(row(l.t("Listeler yükleniyor…", "Loading the lists…"), "", Act::None).tone(Tone::Muted)),
            Lists::Failed => rows.push(row(l.t("Listelere ulaşılamadı, yeniden dene", "Lists not loaded, try again"), "", Act::Lists).tone(Tone::Warn)),
            Lists::Ready(served) => {
                if !served.places(l).is_empty() {
                    let note = l.t("Enter başka ülkenin listelerini gösterir.", "Enter shows another country's lists.");
                    rows.push(row(l.t("Listelerin ülkesi", "Lists for"), served.place_name(&self.s.country, l), Act::Country).note(note));
                }
            }
        }
        rows.extend(self.model.packs(&self.s).iter().enumerate().map(|(i, x)| {
            let (new, on) = (x.missing(&self.s).len(), self.s.has_list(x));
            let right = if new > 0 { format!("+{new}") } else { String::new() };
            let sign = if x.mode == ListMode::Only { "+" } else { "−" };
            row(format!("{} {sign} {}", if on { "■" } else { "□" }, x.name.get(l)), right, Act::List(i)).tone(if on { Tone::Ok } else { Tone::Plain }).note(
                l.t(
                    "Enter ekler ya da kaldırır. + whitelist, − blacklist. İçindekiler: unhush lists",
                    "Enter adds or removes it. + whitelist, − blacklist. What is in it: unhush lists",
                ),
            )
        }));
        if self.model.share_open {
            let state = match self.model.problem {
                Share::Ask => "",
                Share::Sending => "…",
                Share::Sent => l.t("gönderildi", "sent"),
                Share::Failed => l.t("gönderilemedi", "not sent"),
            };
            let note = l.t(
                "Site adı, sürüm, sistem, ülke ve sağlayıcı kaydedilir; IP adresin kaydedilmez.",
                "Site name, version, system, country and provider are saved; your IP address is not.",
            );
            rows.push(row(l.t("Bildir: site açılmıyor", "Report: a site won't open"), state, Act::Edit(Field::Problem(Problem::Blocked))).note(note));
            rows.push(row(l.t("Bildir: site bozuluyor", "Report: a site breaks"), "", Act::Edit(Field::Problem(Problem::Broken))).note(note));
        }
        rows.push(row("", "", Act::None));
        rows.extend(list.iter().map(|d| {
            row(d, "×", Act::RemoveSite(d.clone()))
                .tone(Tone::Muted)
                .note(l.t("Enter ya da x siteyi listeden siler.", "Enter or x takes the site off the list."))
        }));
        rows
    }

    fn methods(&self) -> Vec<Row> {
        let (l, m) = (self.s.lang, &self.model);
        let chosen = self.s.strategy().id;
        let result = |id: &str| m.finder.as_ref().and_then(|f| f.result(id));
        // Derin aramadakiler cok; yalniz secili olan ve ise yarayanlar gosterilir
        let shown = strategy::all().iter().filter(|s| quick().iter().any(|q| q.id == s.id) || s.id == chosen || result(s.id).is_some_and(|t| t.opened > 0));
        shown
            .map(|s| {
                let tried = result(s.id);
                let tone = match tried {
                    Some(t) if t.opened == t.of => Tone::Ok,
                    Some(t) if t.opened > 0 => Tone::Warn,
                    Some(_) => Tone::Muted,
                    None if s.id == chosen => Tone::Ok,
                    None => Tone::Plain,
                };
                let right = tried.map(|t| format!("{}/{}", t.opened, t.of)).unwrap_or_default();
                row(format!("{} {}", if s.id == chosen { "●" } else { "○" }, names::strategy(s, l)), right, Act::Method(s.id))
                    .tone(tone)
                    .note(names::description(s, l))
            })
            .collect()
    }

    fn console_note(&self) -> String {
        let (l, m) = (self.s.lang, &self.model);
        match (&m.console_error, console::address()) {
            _ if !m.console => console::about(l).into(),
            (Some(e), _) => console::failed(e, l),
            (None, None) => l.t("Ev ağındaki adres bulunamadı.", "No home network address was found.").into(),
            (None, Some(ip)) => {
                let how = l.t("PS5'te Proxy Sunucusu:", "Proxy Server on the PS5:");
                let seen = if m.console_seen.is_empty() { String::new() } else { format!(" ● {}", m.console_seen.join(", ")) };
                format!("{how} {ip}, port {}{seen}", console::PORT)
            }
        }
    }

    fn settings(&self) -> Vec<Row> {
        let (l, m, s) = (self.s.lang, &self.model, &self.s);
        let switch = |name: &str, on: bool, act| {
            let (text, tone) = if on { (l.t("Açık", "On"), Tone::Ok) } else { (l.t("Kapalı", "Off"), Tone::Muted) };
            row(name, text, act).tone(tone)
        };
        let mut rows = vec![
            switch(l.t("Açılışta başlat", "Start at boot"), m.autostart, Act::Boot),
            switch(l.t("Ağa uyum sağla", "Adapt to network"), s.adapt, Act::Adapt)
                .note(l.t("Yöntem yeni ağda işe yaramazsa uygun olanı arar.", "If the method stops working on a new network, looks for one that does.")),
            switch(l.t("Şifreli DNS", "Encrypted DNS"), s.dns, Act::Dns)
                .note(l.t("Sitelere yanlış adres verilmesini önler.", "Keeps your provider from giving wrong addresses for sites.")),
            switch(l.t("Discord ses", "Discord voice"), s.voice, Act::Voice),
            switch(l.t("Konsol ve TV", "Console and TV"), m.console, Act::Console).note(self.console_note()),
            row(l.t("TCP portları", "TCP ports"), &s.tcp_ports, Act::Edit(Field::TcpPorts)),
            row(l.t("UDP portları", "UDP ports"), &s.udp_ports, Act::Edit(Field::UdpPorts)),
            row(l.t("Bekleme (sn)", "Timeout (s)"), s.timeout.to_string(), Act::Edit(Field::Timeout))
                .note(l.t("Bir sitenin yanıtı en çok bu kadar beklenir.", "The longest wait for a site to answer.")),
            switch(l.t("Paylaşmayı sor", "Offer to share"), s.ask_share, Act::AskShare)
                .note(l.t("Arama bitince sonucu göndermek isteyip istemediğini sorar.", "After a search, asks whether you want to send the result.")),
            row(l.t("Dil", "Language"), l.t("Türkçe", "English"), Act::Lang).key("l"),
            row(l.t("Tema", "Theme"), self.palette().display_name(l), Act::Theme(1))
                .key("t")
                .note(l.t("Pencereli uygulama da aynı temayı kullanır.", "The desktop app uses the same theme.")),
            row(l.t("Sorun bildir", "Report a problem"), "", Act::Report)
                .key("g")
                .note(l.t("IP adresin ve site listen içinde yok.", "It has no IP address or site list.")),
        ];
        if apps::supported() {
            rows.push(row("", "", Act::None));
            let text = match s.app_mode {
                AppMode::All => l.t("Hepsi", "All"),
                AppMode::Only => l.t("Yalnız bunlar", "Only these"),
                AppMode::Except => l.t("Bunlar hariç", "All except"),
            };
            let mode = row(l.t("Uygulamalar", "Apps"), text, Act::Apps);
            rows.push(if s.app_mode != AppMode::All && s.apps.is_empty() {
                mode.note(l.t("Uygulama seçene kadar hepsine uygulanır.", "Applies to every app until you pick one."))
            } else {
                mode.note(l.t("Hangi uygulamalara dokunulacağı. Enter değiştirir.", "Which apps are affected. Enter switches."))
            });
            if s.app_mode != AppMode::All {
                rows.push(row(l.t("Uygulama ekle", "Add an app"), "", Act::Edit(Field::App)));
                let note = l.t("Enter ya da x uygulamayı listeden çıkarır.", "Enter or x takes the app off the list.");
                rows.extend(s.apps.iter().map(|a| row(a, "×", Act::RemoveApp(a.clone())).tone(Tone::Muted).note(note)));
            }
        }
        if LINUX && m.reachable.is_some() {
            rows.push(row("", "", Act::None));
            if m.reachable == Some(false) {
                rows.push(row(l.t("Servisi kur", "Install the service"), "", Act::Service(Service::Install)).tone(Tone::Ok));
            }
            if system::registered() {
                rows.push(row(l.t("Servisi kaldır", "Remove the service"), "", Act::Service(Service::Remove)).tone(Tone::Bad));
            }
        }
        rows
    }

    /// Durum: baslik, anlami ve ne yapilabilecegi
    fn status(&self) -> (&'static str, Tone, String) {
        let (l, m) = (self.s.lang, &self.model);
        let method = || format!("{}: {}", l.t("Yöntem", "Method"), names::strategy(self.s.strategy(), l));
        let few = || l.t("Birkaç saniye sürer.", "This takes a few seconds.").to_owned();
        if m.finding() {
            return (l.t("Aranıyor", "Searching"), Tone::Warn, l.t("Bitince en iyisi seçilecek.", "The best one will be picked when done.").into());
        }
        match (m.reachable, m.power) {
            (None, _) => (l.t("Bakılıyor…", "Checking…"), Tone::Muted, String::new()),
            (Some(false), _) => {
                let hint = if LINUX {
                    l.t("Siteleri açmak için bir kez kurman gerekiyor.", "It has to be installed once before sites can be opened.")
                } else {
                    l.t("Uygulamayı yeniden kur.", "Reinstall the app.")
                };
                (l.t("Servis çalışmıyor", "Service is not running"), Tone::Bad, hint.into())
            }
            _ if m.adapting => {
                (l.t("Ağa uyum sağlanıyor", "Adapting to network"), Tone::Warn, l.t("Birkaç dakika sürebilir.", "This may take a few minutes.").into())
            }
            (_, Power::Starting) => (l.t("Açılıyor", "Starting"), Tone::Warn, few()),
            (_, Power::Stopping) => (l.t("Kapanıyor", "Stopping"), Tone::Warn, few()),
            (_, Power::On) => (l.t("Açık", "On"), Tone::Ok, method()),
            (_, Power::Off) => (l.t("Kapalı", "Off"), Tone::Muted, method()),
        }
    }

    fn explained(&self) -> bool {
        matches!(self.model.why, Some(Why::Found(_)))
    }

    /// Dikkat gerektiren tek sey; uzun ayrinti yerine ilk satirlari
    fn problem(&self) -> Option<String> {
        let (l, m) = (self.s.lang, &self.model);
        let text = if let Some(Why::Found(cause)) = &m.why {
            cause.text(l)
        } else if let Some(e) = &m.error {
            names::error(e, l)
        } else if let Some(log) = &m.crashed {
            format!("{}\n{log}", l.t("Motor kendiliğinden kapandı.", "The engine stopped by itself."))
        } else if m.reverted {
            l.t("Son ayar interneti kestiği için geri alındı. Başka bir yöntem dene.", "The last setup cut the internet, so it was undone. Try another method.")
                .into()
        } else {
            return None;
        };
        Some(text.lines().take(3).collect::<Vec<_>>().join("\n"))
    }

    // ---- cizim

    fn color(&self, tone: Tone) -> Color {
        match tone {
            Tone::Plain => self.look.text,
            Tone::Muted => self.look.muted,
            Tone::Ok => self.look.ok,
            Tone::Warn => self.look.warn,
            Tone::Bad => self.look.bad,
        }
    }

    /// Kenarlikli panel cizer, icini verir.
    fn frame(&self, f: &mut Frame, area: Rect, number: &str, name: &str, right: String, focused: bool) -> Rect {
        let k = &self.look;
        let line = if focused { k.accent } else { k.line };
        let title = Line::from(vec![
            Span::styled("┤", line),
            Span::styled(number.to_owned(), Style::new().fg(k.accent).add_modifier(Modifier::BOLD)),
            Span::styled(name.to_owned(), Style::new().fg(k.text).add_modifier(Modifier::BOLD)),
            Span::styled("├", line),
        ]);
        let mut block = Block::bordered().border_type(BorderType::Rounded).border_style(line).title(title);
        if !right.is_empty() {
            block = block.title(Line::from(vec![Span::styled("┤", line), Span::styled(right, k.muted), Span::styled("├", line)]).right_aligned());
        }
        let inner = block.inner(area);
        f.render_widget(block, area);
        inner
    }

    fn list_panel(&mut self, f: &mut Frame, area: Rect, panel: usize) {
        let rows = self.rows(panel);
        let k = self.look;
        let at = self.cursor[panel].min(rows.len().saturating_sub(1));
        let focused = self.focus == panel;
        let items = rows.iter().map(|r| {
            let end = if r.right.is_empty() {
                r.key.to_owned()
            } else if r.key.is_empty() {
                r.right.clone()
            } else {
                format!("{} {}", r.right, r.key)
            };
            let gap = (area.width as usize).saturating_sub(Line::raw(&*r.left).width() + Line::raw(&*end).width() + 2).max(1);
            let tone = self.color(r.tone);
            // Sagda deger varsa rengi o tasir, yoksa satirin kendisi
            let (a, b) = match (r.right.is_empty(), &r.act) {
                (true, _) => (tone, k.accent),
                (false, Act::Method(_) | Act::RemoveSite(_)) => (tone, tone),
                (false, _) => (k.text, if r.tone == Tone::Plain { k.accent } else { tone }),
            };
            ListItem::new(Line::from(vec![" ".into(), Span::styled(r.left.clone(), a), " ".repeat(gap).into(), Span::styled(end, b), " ".into()]))
        });
        let list = List::new(items).highlight_style(if focused { k.pick.add_modifier(Modifier::BOLD) } else { Style::new() });
        let mut state = ListState::default().with_selected(Some(at));
        f.render_stateful_widget(list, area, &mut state);
        self.hit.push((panel, area, state.offset()));
    }

    fn draw(&mut self, f: &mut Frame) {
        let l = self.s.lang;
        self.hit.clear();
        f.render_widget(Block::new().style(Style::new().fg(self.look.text).bg(self.look.back)), f.area());
        let [body, foot] = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(f.area());
        if body.width < 76 || body.height < 21 {
            // Kucuk pencere: ustte durum, altta yalniz secili panel
            let [top, rest] = Layout::vertical([Constraint::Length(if self.focus == 0 { body.height } else { 4 }), Constraint::Min(0)]).areas(body);
            self.draw_status(f, top);
            if self.focus > 0 {
                self.draw_panel(f, rest, self.focus);
            }
        } else {
            let wide = body.width >= 112 && !self.traffic.card.is_empty();
            let log = if body.height >= 34 { 7 } else { 0 };
            // Cerceve, baslik, bosluk ve dugmeler; bulunan neden uzun olabilir
            let text = if self.explained() { self.problem().map_or(1, |p| p.chars().count() as u16 / 34 + 1) } else { 1 };
            let height = (self.actions().len() as u16 + 4 + text).clamp(9, body.height - 10);
            let [top, middle, bottom] = Layout::vertical([Constraint::Length(height), Constraint::Min(0), Constraint::Length(log)]).areas(body);
            let [status, results, net] = Layout::horizontal(if wide {
                [Constraint::Length(44), Constraint::Fill(1), Constraint::Fill(1)]
            } else {
                [Constraint::Length(42), Constraint::Fill(1), Constraint::Length(0)]
            })
            .areas(top);
            self.draw_status(f, status);
            self.draw_results(f, results);
            let panels: [Rect; 3] = Layout::horizontal([Constraint::Fill(1); 3]).areas(middle);
            (1..).zip(panels).for_each(|(i, area)| self.draw_panel(f, area, i));
            if wide {
                self.draw_traffic(f, net);
            }
            if log > 0 {
                let side = !wide && !self.traffic.card.is_empty();
                let [left, right] = Layout::horizontal([Constraint::Fill(1), if side { Constraint::Fill(1) } else { Constraint::Length(0) }]).areas(bottom);
                self.draw_log(f, left);
                if side {
                    self.draw_traffic(f, right);
                }
            }
        }
        self.draw_foot(f, foot);
        if let Some((text, top)) = &self.report {
            let mut lines: Vec<Line> = text.lines().map(|t| Line::raw(t.to_owned())).skip(*top as usize).collect();
            let height = f.area().height.saturating_sub(8).min(26) as usize;
            lines.truncate(height);
            lines.push(Line::default());
            lines.push(Line::styled(
                l.t(
                    "Enter: GitHub sayfasını raporla açar, kendin gönderirsin. Herkes görebilir.",
                    "Enter: opens GitHub with this report. You send it yourself; anyone can see it.",
                ),
                self.look.warn,
            ));
            self.popup(f, l.t("sorun raporu", "problem report"), lines);
        } else if self.help {
            self.draw_help(f);
        } else if let Some((field, value)) = &self.input {
            let title = match field {
                Field::Problem(Problem::Blocked) => l.t("Açılmayan site", "Site that won't open"),
                Field::Problem(Problem::Broken) => l.t("Bozulan site", "Site that breaks"),
                Field::Site => l.t("Site adresi, örn. discord.com", "Site address, e.g. discord.com"),
                Field::App => l.t("Uygulama adı, örn. Discord", "App name, e.g. Discord"),
                Field::TcpPorts => l.t("TCP portları", "TCP ports"),
                Field::UdpPorts => l.t("UDP portları", "UDP ports"),
                Field::Timeout => l.t("Kaç saniye beklensin (1-30)", "Seconds to wait (1-30)"),
            };
            self.popup(f, title, vec![format!("{value}█").into()]);
        } else if let Some(service) = self.confirm {
            let (title, mut lines) = match service {
                Service::Install => {
                    let mut lines: Vec<Line> = system::changes(l).into_iter().map(|c| Line::from(format!("- {c}"))).collect();
                    lines.extend(other_zapret(l).map(Line::from));
                    (l.t("Servis kurulsun mu?", "Install the service?"), lines)
                }
                Service::Remove => (
                    l.t("Servis kaldırılsın mı?", "Remove the service?"),
                    vec![l.t("Siteler yeniden engellenir. Ayarların silinmez.", "Sites will be blocked again. Your settings are kept.").into()],
                ),
            };
            lines.push(Line::default());
            lines.push(l.t("Parolayı bir sonraki adımda sistemin sorar.", "Your system asks for the password in the next step.").into());
            self.popup(f, title, lines);
        }
    }

    fn draw_status(&mut self, f: &mut Frame, area: Rect) {
        let (title, tone, hint) = self.status();
        let mut inner = self.frame(f, area, "¹", "unhush", VERSION.into(), self.focus == 0);
        let on = matches!(self.model.power, Power::On | Power::Starting);
        // Nedenin tamami okunsun diye cizim yerini birakir
        if inner.width >= 38 && inner.height >= 7 && !self.explained() {
            let [face, _, rest] = Layout::horizontal([Constraint::Length(15), Constraint::Length(1), Constraint::Min(0)]).areas(inner);
            let color = if on { self.look.accent } else { self.look.muted };
            let art = if on { look::FACE_ON } else { look::FACE_OFF };
            f.render_widget(Paragraph::new(art.map(|a| Line::styled(format!(" {a}"), color)).to_vec()), face);
            inner = rest;
        }
        let busy = self.model.finding() || self.model.adapting || matches!(self.model.power, Power::Starting | Power::Stopping);
        let mark = if busy {
            ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"][self.started.elapsed().as_millis() as usize / 100 % 10]
        } else {
            "●"
        };
        let mut lines = vec![Line::styled(format!("{mark} {title}"), Style::new().fg(self.color(tone)).add_modifier(Modifier::BOLD))];
        match self.problem() {
            Some(p) => lines.extend(p.lines().map(|p| Line::styled(p.to_owned(), self.look.bad))),
            None => lines.push(Line::styled(hint, self.look.muted)),
        }
        let buttons = self.actions().len() as u16;
        let [text, _, list] =
            Layout::vertical([Constraint::Min(2), Constraint::Length(u16::from(inner.height > buttons + 3)), Constraint::Length(buttons)]).areas(inner);
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), text);
        self.list_panel(f, list, 0);
    }

    fn draw_results(&self, f: &mut Frame, area: Rect) {
        let (l, k, m) = (self.s.lang, &self.look, &self.model);
        let open = m.sites.iter().filter(|(_, s)| *s == SiteState::Open).count();
        let inner = self.frame(f, area, "", l.t("açılıyor mu?", "do they open?"), format!("{open}/{}", m.sites.len()), false);
        let paint = |s: SiteState| match s {
            SiteState::Unknown => (self.color(Tone::Muted), l.t("Denenmedi", "Not checked")),
            SiteState::Checking => (k.warn, l.t("Deneniyor", "Checking")),
            SiteState::Open => (k.ok, l.t("Açılıyor", "Opens")),
            SiteState::Dns => (k.warn, l.t("DNS engeli", "DNS block")),
            SiteState::Blocked => (k.bad, l.t("Açılmıyor", "Blocked")),
        };
        let none = VecDeque::new();
        let lines = m.sites.iter().map(|(target, state)| {
            let (color, text) = paint(*state);
            let past = self.history.get(&target.host).unwrap_or(&none);
            // Ad sigsin diye dar panelde gecmis kisalir
            let room = (inner.width as usize).saturating_sub(33).min(HISTORY);
            let name = (inner.width as usize).saturating_sub(room + 14);
            let mut spans = vec![Span::raw(format!(" {:<name$.name$}", target.name)), Span::styled(format!("{text:>11} "), color)];
            spans.extend(past.iter().skip(past.len().saturating_sub(room)).map(|s| Span::styled("■", paint(*s).0)));
            Line::from(spans)
        });
        f.render_widget(Paragraph::new(Text::from_iter(lines)), inner);
    }

    fn draw_traffic(&self, f: &mut Frame, area: Rect) {
        let (l, k, t) = (self.s.lang, &self.look, &self.traffic);
        let inner = self.frame(f, area, "", l.t("ağ trafiği", "network"), t.card.clone(), false);
        let shown = inner.width as usize * 2;
        let peak = |v: &VecDeque<u64>| v.iter().rev().take(shown).copied().max().unwrap_or(0).max(10_000);
        let [down, middle, up] = Layout::vertical([Constraint::Fill(3), Constraint::Length(1), Constraint::Fill(2)]).areas(inner);
        let size = |r: Rect| (r.width, r.height);
        f.render_widget(Text::from(graph(t.down.iter().copied(), peak(&t.down), size(down), false, k.ok, k.accent)), down);
        f.render_widget(Text::from(graph(t.up.iter().copied(), peak(&t.up), size(up), true, k.warn, k.bad)), up);
        let now = |v: &VecDeque<u64>| human(v.back().copied().unwrap_or(0));
        let line = Line::from(vec![
            Span::styled(format!(" ↓ {:<10}", now(&t.down)), k.ok),
            Span::styled(format!("↑ {:<10}", now(&t.up)), k.warn),
            Span::styled(format!("{} {}", l.t("tepe", "peak"), human(peak(&t.down))), k.muted),
        ]);
        f.render_widget(line, middle);
    }

    fn draw_log(&self, f: &mut Frame, area: Rect) {
        let l = self.s.lang;
        let inner = self.frame(f, area, "", l.t("motor günlüğü", "engine log"), String::new(), false);
        let log: Vec<&str> = self.model.log.lines().collect();
        let mut lines: Vec<Line> = log[log.len().saturating_sub(inner.height as usize)..].iter().map(|s| Line::raw(format!(" {s}"))).collect();
        if lines.is_empty() {
            lines.push(l.t(" Motor çalışınca son satırları burada görünür.", " The engine's latest lines show up here while it runs.").into());
        }
        f.render_widget(Paragraph::new(lines).style(self.look.muted), inner);
    }

    fn draw_panel(&mut self, f: &mut Frame, area: Rect, panel: usize) {
        let (l, k) = (self.s.lang, self.look);
        let focused = self.focus == panel;
        let mut inner = match PANELS[panel] {
            Panel::Status => return self.draw_status(f, area),
            Panel::Sites => {
                let count = if self.s.list_mode == ListMode::Only { self.s.sites.len() } else { self.s.except.len() };
                self.frame(f, area, "²", l.t("siteler", "sites"), count.to_string(), focused)
            }
            Panel::Methods => {
                let right = self.model.finder.as_ref().map(|t| format!("{}/{}", t.results.len(), t.total())).unwrap_or_default();
                self.frame(f, area, "³", l.t("yöntem", "method"), right, focused)
            }
            Panel::Settings => self.frame(f, area, "⁴", l.t("ayarlar", "settings"), String::new(), focused),
        };
        if PANELS[panel] == Panel::Methods {
            let mut lines: Vec<Line> = vec![];
            if let Some(t) = &self.model.finder {
                match t.outcome {
                    None => {
                        lines.push(Line::styled(names::strategy(t.current(), l), k.warn));
                        lines.push(meter(inner.width.saturating_sub(2), t.results.len() as f32 / t.total() as f32, k.warn, k.ok, k.line));
                    }
                    Some(o) => {
                        let (title, hint) = names::outcome(o, t.deep, l);
                        lines.push(Line::styled(title, Style::new().fg(if o == Outcome::Found { k.ok } else { k.warn }).add_modifier(Modifier::BOLD)));
                        lines.extend((!hint.is_empty()).then(|| Line::styled(hint, k.muted)));
                    }
                }
            }
            lines.extend(self.model.conflicts.iter().map(|c| Line::styled(c.text(l), k.warn)));
            if !lines.is_empty() {
                let height = (rows_of(&lines, inner.width.saturating_sub(2)) + 1).min(inner.height / 2);
                let [head, rest] = Layout::vertical([Constraint::Length(height), Constraint::Min(0)]).areas(inner);
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), pad(head));
                inner = rest;
            }
        }
        self.list_panel(f, inner, panel);
    }

    fn draw_foot(&self, f: &mut Frame, area: Rect) {
        let (l, k) = (self.s.lang, &self.look);
        let [note, keys] = Layout::vertical([Constraint::Length(1), Constraint::Length(1)]).areas(area);
        let rows = self.rows(self.focus);
        let (text, color) = if self.quit {
            (
                l.t("Yarım kalan iş bitince kapanacak. Beklemeden çıkmak için Ctrl+C.", "Closing once the current task finishes. Ctrl+C leaves right away."),
                k.warn,
            )
        } else if self.message.is_empty() {
            (rows.get(self.cursor[self.focus].min(rows.len().saturating_sub(1))).map_or("", |r| &r.note), k.muted)
        } else {
            (self.message.lines().next().unwrap_or(""), k.warn)
        };
        f.render_widget(Line::styled(text, color), pad(note));
        let keys_shown: &[(&str, &str)] = if self.report.is_some() {
            &[
                ("Enter", l.t("GitHub'da aç", "open GitHub")),
                ("s", l.t("dosyaya kaydet", "save to file")),
                ("↑↓", l.t("kaydır", "scroll")),
                ("Esc", l.t("kapat", "close")),
            ]
        } else if self.input.is_some() || self.confirm.is_some() {
            &[("Enter", l.t("tamam", "ok")), ("Esc", l.t("vazgeç", "cancel"))]
        } else {
            &[
                ("p", l.t("aç/kapat", "on/off")),
                ("f", l.t("bul", "find")),
                ("r", l.t("dene", "check")),
                ("a", l.t("site ekle", "add site")),
                ("t", l.t("tema", "theme")),
                ("Tab", l.t("panel", "panel")),
                ("?", l.t("tuşlar", "keys")),
                ("q", l.t("çık", "quit")),
            ]
        };
        let spans = keys_shown.iter().flat_map(|(key, what)| {
            [Span::styled(format!(" {key} "), Style::new().fg(k.accent).add_modifier(Modifier::BOLD)), Span::styled(format!("{what} "), k.muted)]
        });
        f.render_widget(Line::from_iter(spans), keys);
    }

    fn draw_help(&self, f: &mut Frame) {
        let l = self.s.lang;
        let keys = [
            ("p", l.t("aç ya da kapat", "turn on or off")),
            ("f", l.t("uygun yöntemi bul, ararken durdur", "find what works, stop while searching")),
            ("d", l.t("derin ara: daha çok yöntem, birkaç dakika", "deep search: more methods, a few minutes")),
            ("r", l.t("siteleri şimdi dene", "check the sites now")),
            ("w", l.t("neden açılmıyor? bul ve düzelt", "why won't it open? find out and fix it")),
            ("a", l.t("site ekle", "add a site")),
            ("x", l.t("seçili siteyi sil", "remove the selected site")),
            ("m", l.t("whitelist (yalnız bunlar) / blacklist (bunlar hariç)", "whitelist (only these) / blacklist (all except these)")),
            ("t T", l.t("sonraki / önceki tema", "next / previous theme")),
            ("g", l.t("sorun bildir: raporu gör, GitHub'da aç", "report a problem: see it, open it on GitHub")),
            ("l", l.t("dil", "language")),
            ("1-4 Tab ←→", l.t("panel değiştir", "switch panels")),
            ("↑↓ j k", l.t("satır değiştir", "move between rows")),
            ("Enter", l.t("seç, değiştir", "select, change")),
            ("q", l.t("çık; Unhush arkada çalışmaya devam eder", "quit; Unhush keeps running in the background")),
        ];
        let mut lines: Vec<Line> = keys
            .iter()
            .map(|(k, what)| {
                Line::from(vec![Span::styled(format!("{k:<12}"), Style::new().fg(self.look.accent).add_modifier(Modifier::BOLD)), Span::raw(*what)])
            })
            .collect();
        lines.push(Line::default());
        lines.push(Line::styled(l.t("Fare de çalışır: tıkla, tekerlekle kaydır.", "The mouse works too: click, scroll."), self.look.muted));
        self.popup(f, l.t("tuşlar", "keys"), lines);
    }

    fn popup(&self, f: &mut Frame, title: &str, lines: Vec<Line>) {
        let area = f.area();
        let width = area.width.saturating_sub(4).min(72);
        let height = (rows_of(&lines, width.saturating_sub(4)) + 2).min(area.height);
        let area = Rect { x: (area.width - width) / 2, y: (area.height - height) / 2, width, height };
        f.render_widget(Clear, area);
        f.render_widget(Block::new().style(Style::new().fg(self.look.text).bg(self.look.back)), area);
        let inner = self.frame(f, area, "", title, String::new(), true);
        f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: true }), pad(inner));
    }
}

fn pad(r: Rect) -> Rect {
    Rect { x: r.x + r.width.min(1), width: r.width.saturating_sub(2), ..r }
}

/// Kac satira sigar; sozcukten bolundugu icin biraz pay birakir.
fn rows_of(lines: &[Line], width: u16) -> u16 {
    lines.iter().map(|s| if s.width() <= width as usize { 1 } else { (s.width() + s.width() / 8).div_ceil(width.max(1) as usize) }).sum::<usize>() as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{backend::TestBackend, Terminal};
    use std::{
        io,
        net::{IpAddr, Ipv4Addr},
        sync::{Arc, Mutex},
    };
    use unhush_core::{
        community,
        diagnose::Finding,
        net::{Failure, Site},
        proto::{Request, Response, Status},
    };

    /// Sahte servis: yalniz `works` engeli asar.
    #[derive(Clone, Default)]
    struct Fake {
        works: &'static str,
        no_service: bool,
        status: Arc<Mutex<Status>>,
    }

    impl World for Fake {
        fn call(&self, request: &Request) -> io::Result<Response> {
            if self.no_service {
                return Err(io::ErrorKind::NotFound.into());
            }
            let mut s = self.status.lock().unwrap();
            match request {
                Request::Start(c) | Request::Try(c) | Request::TryMany(c, _) => {
                    s.running = true;
                    s.strategy = Some(c.strategy.clone());
                }
                Request::Stop => *s = Status { autostart: s.autostart, console: s.console, ..Status::default() },
                Request::Autostart(on) => s.autostart = *on,
                Request::Console(on) => s.console = *on,
                Request::Status | Request::NetworkChanged => {}
            }
            Ok(Ok(s.clone()))
        }
        fn online(&self) -> bool {
            true
        }
        fn resolve(&self, _: &str) -> Vec<IpAddr> {
            vec![Ipv4Addr::LOCALHOST.into()]
        }
        fn resolve_all(&self, _: &[String]) -> Vec<IpAddr> {
            self.resolve("")
        }
        fn reachable(&self, _: IpAddr, _: Duration) -> bool {
            true
        }
        fn share(&self, report: &str) -> bool {
            report.contains("Found")
        }
        fn conflicts(&self) -> Vec<Finding> {
            vec![]
        }
        fn send_problem(&self, report: &str) -> bool {
            report.contains("example.com")
        }
        fn lists(&self) -> Option<community::Served> {
            community::sample()
        }
        fn popular(&self) -> Vec<&'static str> {
            vec![]
        }
        fn dead_dns(&self) -> bool {
            false
        }
        fn missing(&self, _: bool) -> Option<system::Check> {
            None
        }
        fn check(&self, _: &str, _: Duration, _: bool, _: bool) -> Site {
            if self.check_at("", &[], Duration::ZERO, Some(0)).is_ok() {
                Site::Open
            } else {
                Site::Blocked
            }
        }
        fn check_at(&self, _: &str, _: &[IpAddr], _: Duration, _: Option<u8>) -> Result<(), Failure> {
            let works = self.status.lock().unwrap().strategy.as_deref() == Some(self.works);
            works.then_some(()).ok_or(Failure::Reset)
        }
    }

    fn open(world: Fake, lang: Lang) -> Tui {
        let mut t = Tui::new(Settings { lang, ..Settings::default() }, world, true);
        until(&mut t, |t| t.model.reachable.is_some() && !t.model.busy());
        t
    }

    fn until(t: &mut Tui, done: impl Fn(&Tui) -> bool) {
        let start = Instant::now();
        while !done(t) {
            assert!(start.elapsed() < Duration::from_secs(10), "beklenen durum gelmedi");
            std::thread::sleep(Duration::from_millis(3));
            t.step();
        }
    }

    fn press(t: &mut Tui, code: KeyCode) {
        t.key(code);
    }

    /// Imleci bu isi yapan satira goturup Enter'a basar.
    fn choose(t: &mut Tui, act: Act) {
        let place = (0..PANELS.len()).find_map(|p| t.rows(p).iter().position(|r| r.act == act).map(|i| (p, i)));
        let (panel, i) = place.unwrap_or_else(|| panic!("{act:?} satiri yok"));
        t.focus = panel;
        t.cursor[panel] = i;
        press(t, KeyCode::Enter);
    }

    fn screen(t: &mut Tui, w: u16, h: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
        terminal.draw(|f| t.draw(f)).unwrap();
        let b = terminal.backend().buffer();
        (0..h).map(|y| (0..w).map(|x| b[(x, y)].symbol()).collect::<String>() + "\n").collect()
    }

    #[test]
    fn every_page_fits_every_size() {
        for lang in [Lang::Tr, Lang::En] {
            for no_service in [false, true] {
                let mut t = open(Fake { no_service, ..Fake::default() }, lang);
                for focus in 0..PANELS.len() {
                    t.focus = focus;
                    for (w, h) in [(1, 1), (20, 6), (40, 12), (80, 24), (110, 40), (200, 60)] {
                        screen(&mut t, w, h);
                        t.input = Some((Field::Site, "a".into()));
                        screen(&mut t, w, h);
                        t.input = None;
                        t.confirm = Some(Service::Install);
                        screen(&mut t, w, h);
                        t.confirm = None;
                        t.help = true;
                        screen(&mut t, w, h);
                        t.help = false;
                        t.report = Some(("uzun satir ".repeat(400), 3));
                        screen(&mut t, w, h);
                        t.report = None;
                    }
                }
            }
        }
    }

    #[test]
    fn turns_on_and_off() {
        let mut t = open(Fake { works: quick()[0].id, ..Fake::default() }, Lang::En);
        choose(&mut t, Act::Power);
        until(&mut t, |t| t.model.power == Power::On && !t.model.busy());
        let s = screen(&mut t, 80, 24);
        assert!(s.contains("Turn off") && s.contains("Opens"), "{s}");
        choose(&mut t, Act::Power);
        press(&mut t, KeyCode::Char('q'));
        assert!(!t.done(), "kapatma istegi servise ulasmadan cikilmamali");
        until(&mut t, |t| t.done());
        assert_eq!(t.model.power, Power::Off);
    }

    #[test]
    fn why_leads_to_a_search_and_then_to_open_sites() {
        let mut t = open(Fake { works: quick()[2].id, ..Fake::default() }, Lang::En);
        press(&mut t, KeyCode::Char('w'));
        until(&mut t, |t| !t.model.busy());
        assert!(screen(&mut t, 100, 40).contains("Unhush is off."));
        press(&mut t, KeyCode::Char('w'));
        until(&mut t, |t| t.model.power == Power::On && !t.model.busy());
        assert_eq!(t.model.fix_offered(), Some(Fix::Find { deep: false }));
        press(&mut t, KeyCode::Char('w'));
        until(&mut t, |t| !t.model.busy());
        assert_eq!((t.s.strategy.as_str(), t.model.power, &t.model.why), (quick()[2].id, Power::On, &None));
        choose(&mut t, Act::Why);
        until(&mut t, |t| !t.model.busy());
        let s = screen(&mut t, 100, 40);
        assert!(s.contains("The sites open from here") && s.contains("start it again."), "{s}");
    }

    #[test]
    fn result_is_shared_only_when_asked_for() {
        let mut t = open(Fake { works: quick()[0].id, ..Fake::default() }, Lang::En);
        t.model.share_open = true;
        choose(&mut t, Act::Find { deep: false });
        until(&mut t, |t| !t.model.busy());
        assert_eq!(t.model.share, Share::Ask);
        t.update.set("9.9.9".into()).unwrap();
        let s = screen(&mut t, 100, 40);
        assert!(s.contains("Share the result") && s.contains("New version: 9.9.9"), "{s}");
        choose(&mut t, Act::Share);
        until(&mut t, |t| t.model.share == Share::Sent);
        assert!(screen(&mut t, 100, 40).contains("Sent, thank you!"));
        t.model.share = Share::Ask;
        choose(&mut t, Act::AskShare);
        assert!(!t.rows(0).iter().any(|r| r.act == Act::Share));
    }

    #[test]
    fn apps_are_switched_and_removed() {
        if !apps::supported() {
            return;
        }
        let mut t = open(Fake::default(), Lang::En);
        t.s.apps = vec!["discord".into(), "firefox".into()];
        choose(&mut t, Act::Apps);
        assert_eq!(t.s.app_mode, AppMode::Only);
        choose(&mut t, Act::RemoveApp("discord".into()));
        assert_eq!(t.s.engine_config().apps, ["firefox"]);
        choose(&mut t, Act::Apps);
        choose(&mut t, Act::Apps);
        assert_eq!((t.s.app_mode, t.s.engine_config().apps.len()), (AppMode::All, 0));
    }

    #[test]
    fn finds_a_method_and_shows_it() {
        let works = quick()[2].id;
        let mut t = open(Fake { works, ..Fake::default() }, Lang::En);
        choose(&mut t, Act::Find { deep: false });
        assert_eq!(PANELS[t.focus], Panel::Methods);
        until(&mut t, |t| !t.model.busy());
        assert_eq!((t.s.strategy.as_str(), t.model.power), (works, Power::On));
        let s = screen(&mut t, 80, 40);
        assert!(s.contains("Found it") && s.contains("●"), "{s}");
        assert_eq!(t.rows(2)[t.cursor[2]].act, Act::Method(works));
        assert!(t.history.values().all(|h| h.back() == Some(&SiteState::Open)));
    }

    #[test]
    fn edits_the_site_list() {
        use unhush_core::presets::PRESETS;
        let mut t = open(Fake::default(), Lang::En);
        choose(&mut t, Act::Edit(Field::Site));
        "bad site".chars().for_each(|c| press(&mut t, KeyCode::Char(c)));
        press(&mut t, KeyCode::Enter);
        assert!(t.input.is_some() && !t.message.is_empty());
        t.input = Some((Field::Site, String::new()));
        "example.com".chars().for_each(|c| press(&mut t, KeyCode::Char(c)));
        press(&mut t, KeyCode::Enter);
        assert!(t.input.is_none() && t.s.sites[0] == "example.com");
        choose(&mut t, Act::RemoveSite("example.com".into()));
        assert!(!t.s.sites.contains(&"example.com".to_owned()));
        let reddit = PRESETS.iter().position(|p| p.name == "Reddit").unwrap();
        choose(&mut t, Act::Group(reddit));
        assert!(PRESETS[reddit].complete(&t.s.sites));
    }

    #[test]
    fn community_lists_join_the_own_list() {
        let mut t = open(Fake::default(), Lang::En);
        t.s.sites = vec!["mine.com".into()];
        choose(&mut t, Act::Lists);
        until(&mut t, |t| matches!(t.model.lists, Lists::Ready(_)));
        choose(&mut t, Act::List(0));
        assert!(t.s.sites.len() > 1 && t.s.sites.ends_with(&["mine.com".to_owned()]));
        choose(&mut t, Act::List(0));
        assert_eq!(t.s.sites, ["mine.com"]);
        t.submit(Field::Site, &community::link(ListMode::Only, "", &["new.com".into()]));
        assert_eq!(t.s.sites, ["new.com", "mine.com"]);
        assert!(screen(&mut t, 110, 40).contains("Added: new.com"));
        press(&mut t, KeyCode::Enter);
        assert_eq!(t.s.sites, ["mine.com"]);
        t.submit(Field::Problem(Problem::Broken), "example.com");
        until(&mut t, |t| t.model.problem == Share::Sent);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn asks_before_installing_the_service() {
        let mut t = open(Fake { no_service: true, ..Fake::default() }, Lang::En);
        choose(&mut t, Act::Service(Service::Install));
        assert!(screen(&mut t, 80, 24).contains("Install the service?"));
        press(&mut t, KeyCode::Esc);
        assert!(t.confirm.is_none() && t.root.is_none());
        choose(&mut t, Act::Service(Service::Install));
        press(&mut t, KeyCode::Enter);
        assert_eq!(t.root, Some(Service::Install));
    }

    #[test]
    fn mouse_selects_before_it_deletes() {
        let mut t = open(Fake::default(), Lang::En);
        t.s.sites = vec!["example.com".into()];
        screen(&mut t, 120, 60);
        let (_, area, _) = *t.hit.iter().find(|(p, ..)| *p == 1).unwrap();
        let row = t.rows(1).iter().position(|r| matches!(r.act, Act::RemoveSite(_))).unwrap() as u16;
        let click = MouseEvent { kind: MouseEventKind::Down(MouseButton::Left), column: area.x + 3, row: area.y + row, modifiers: KeyModifiers::NONE };
        t.mouse(click);
        assert_eq!((t.focus, t.s.sites.len()), (1, 1));
        t.mouse(click);
        assert!(t.s.sites.is_empty());
    }

    #[test]
    fn shows_the_report_before_anything_is_sent() {
        let mut t = open(Fake::default(), Lang::En);
        t.s.sites.insert(0, "gizli-site.com".into());
        press(&mut t, KeyCode::Char('g'));
        let s = screen(&mut t, 120, 40);
        assert!(s.contains("problem report") && s.contains("open GitHub") && !t.report.as_ref().unwrap().0.contains("gizli-site"), "{s}");
        press(&mut t, KeyCode::Esc);
        assert!(t.report.is_none() && !t.quit);
    }

    #[test]
    fn themes_go_around() {
        let mut t = open(Fake::default(), Lang::En);
        let first = t.palette();
        press(&mut t, KeyCode::Char('T'));
        assert_ne!(t.palette(), first);
        MonetPaletteKind::ALL.iter().skip(1).for_each(|_| press(&mut t, KeyCode::Char('T')));
        assert_eq!(t.palette(), first);
    }

    /// UNHUSH_SHOTS=klasor verilirse ekranin resmini (SVG) oraya yazar.
    #[test]
    fn draws_pictures() {
        let Ok(dir) = std::env::var("UNHUSH_SHOTS") else { return };
        let works = quick()[2].id;
        for (name, theme, (w, h), lang) in [
            ("genis", "TokyoNight", (150, 44), Lang::Tr),
            ("readme", "TokyoNight", (130, 38), Lang::En),
            ("orta", "Midnight", (100, 36), Lang::Tr),
            ("kucuk", "Dracula", (80, 24), Lang::En),
            ("dar", "Gruvbox", (50, 20), Lang::Tr),
        ] {
            let mut t = open(Fake { works, ..Fake::default() }, lang);
            t.s.theme_palette = theme.into();
            t.look = look_of(&t.s, true);
            if name != "kucuk" {
                choose(&mut t, Act::Find { deep: false });
                until(&mut t, |t| !t.model.busy());
            }
            for _ in 0..7 {
                press(&mut t, KeyCode::Char('r'));
                until(&mut t, |t| !t.model.busy());
            }
            t.traffic.card = "eth0".into();
            for i in 0..300u64 {
                let wave = ((i as f64 / 9.0).sin() + (i as f64 / 23.0).cos() + 2.0) * 900_000.0;
                t.traffic.push(wave as u64 + i * 7919 % 400_000, wave as u64 / 9 + i * 104_729 % 60_000);
            }
            let mut terminal = Terminal::new(TestBackend::new(w, h)).unwrap();
            terminal.draw(|f| t.draw(f)).unwrap();
            let buffer = terminal.backend().buffer();
            let hex = |c: Color| if let Color::Rgb(r, g, b) = c { format!("#{r:02x}{g:02x}{b:02x}") } else { "none".into() };
            let mut svg = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' font-family='monospace' font-size='16'>", w * 10, h * 20);
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let cell = &buffer[(x, y)];
                svg += &format!("<rect x='{}' y='{}' width='10.5' height='20.5' fill='{}'/>", x * 10, y * 20, hex(cell.bg));
            }
            for (x, y) in (0..h).flat_map(|y| (0..w).map(move |x| (x, y))) {
                let cell = &buffer[(x, y)];
                if cell.symbol() != " " {
                    svg += &format!(
                        "<text x='{}' y='{}' fill='{}' textLength='10' lengthAdjust='spacingAndGlyphs'>{}</text>",
                        x * 10,
                        y * 20 + 15,
                        hex(cell.fg),
                        cell.symbol()
                    );
                }
            }
            std::fs::write(format!("{dir}/tui-{name}.svg"), svg + "</svg>").unwrap();
        }
    }
}
