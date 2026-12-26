use crate::{
    frames::Frames,
    i18n::Lang,
    model::{Look, Model, Power, Settings},
    motion::{self, FAST, MEDIUM},
    pages,
    theme::*,
    widgets::*,
};
use eframe::egui::{self, accesskit::Role, pos2, vec2, Align2, Layout, Margin, Rect, Sense, Stroke, Ui, WidgetInfo};
use std::sync::{Arc, Mutex, OnceLock};
use unhush_core::{
    apps::{self, AppInfo},
    backend::World,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Sites,
    Community,
    Strategies,
    Settings,
    Appearance,
    Advanced,
    About,
    /// Linux; Gelismis sayfasindan ve servis yokken ana sayfadan acilir
    System,
    /// Ayarlar sayfasindan acilir
    Console,
}

impl Page {
    pub const ALL: [Page; 10] = [
        Page::Home,
        Page::Sites,
        Page::Community,
        Page::Strategies,
        Page::Settings,
        Page::Appearance,
        Page::Advanced,
        Page::About,
        Page::System,
        Page::Console,
    ];
    /// Alt menudekiler; Hakkinda ust seritteki simgeden acilir.
    const DOCK: [Page; 7] = [Page::Home, Page::Sites, Page::Community, Page::Strategies, Page::Settings, Page::Appearance, Page::Advanced];

    pub fn title(self, l: Lang) -> &'static str {
        match self {
            Page::Home => l.t("Ana sayfa", "Home"),
            Page::Sites => l.t("Siteler", "Sites"),
            Page::Community => l.t("Topluluk", "Community"),
            Page::Strategies => l.t("Stratejiler", "Strategies"),
            Page::Settings => l.t("Ayarlar", "Settings"),
            Page::Appearance => l.t("Görünüm", "Appearance"),
            Page::Advanced => l.t("Gelişmiş", "Advanced"),
            Page::About => l.t("Hakkında", "About"),
            Page::System => l.t("Sistem kontrolü", "System check"),
            Page::Console => l.t("Konsol ve TV", "Console and TV"),
        }
    }

    fn icon(self) -> Icon {
        match self {
            Page::Home => Icon::Home,
            Page::Sites => Icon::Shield,
            Page::Community => Icon::Globe,
            Page::Strategies => Icon::Tune,
            Page::Settings => Icon::Settings,
            Page::Appearance => Icon::Palette,
            Page::Advanced => Icon::Code,
            Page::About => Icon::Info,
            Page::System => Icon::CheckCircle,
            Page::Console => Icon::Globe,
        }
    }
}

pub struct App {
    pub page: Page,
    pub settings: Settings,
    pub model: Model,
    /// Daha yeni bir surum varsa numarasi
    pub update: Arc<OnceLock<String>>,
    /// Disaridan acilan liste baglantisi: "unhush:…"
    pub link: Arc<Mutex<Option<String>>>,
    pub new_site: String,
    /// Sorunu bildirilecek site
    pub problem_site: String,
    pub new_app: String,
    pub community: pages::community::Community,
    /// Baskasindan alinan ayar kodu
    pub code: String,
    /// Secilebilecek uygulamalar; ilk gerektiginde arka planda okunur
    pub apps: Arc<Mutex<Option<Vec<AppInfo>>>>,
    pub save_error: Option<String>,
    pub system: pages::system::System,
    /// Beyaz cizim; ust seritte temanin rengine boyanir
    logo: OnceLock<egui::TextureHandle>,
    /// Ana dugmedeki yuzun parcalari
    face: OnceLock<Face>,
    /// Son cizilen sayfa; degisince yenisi kayarak gelir
    drawn: Option<Page>,
    theme: Option<MonetTheme>,
    saved: Vec<u8>,
    /// Yalniz UNHUSH_FRAMES=1 ile
    frames: Option<Frames>,
    pub(crate) persist: bool,
}

/// Genis pencerede icerik bundan fazla yayilmaz, ortada durur.
const CONTENT_MAX: f32 = 760.0;
const DOCK_ITEM: egui::Vec2 = vec2(88.0, 52.0);

/// Logonun yuzu; bant agzi kapatir, acilinca ortadan kopar.
struct Face {
    /// Basindaki sargi ve gozler: hep ayni durur
    head: [egui::TextureHandle; 2],
    band: egui::TextureHandle,
    torn: [egui::TextureHandle; 2],
}

impl Face {
    fn load(ctx: &egui::Context) -> Self {
        let part = |png| load_png(ctx, png);
        Self {
            head: [part(include_bytes!("../assets/face/cap.png")), part(include_bytes!("../assets/face/eyes.png"))],
            band: part(include_bytes!("../assets/face/jaw.png")),
            torn: [part(include_bytes!("../assets/face/left.png")), part(include_bytes!("../assets/face/right.png"))],
        }
    }

    /// `open`: 0 agzi kapali, 1 bant kopmus; yay oldugu icin 1'i biraz asabilir.
    fn paint(&self, ui: &Ui, rect: Rect, color: egui::Color32, open: f32) {
        let draw = |t: &egui::TextureHandle, shift: egui::Vec2, alpha: f32| {
            egui::Image::new(t).tint(color.gamma_multiply(alpha)).paint_at(ui, rect.translate(shift * rect.width()));
        };
        self.head.iter().for_each(|t| draw(t, egui::Vec2::ZERO, 1.0));
        if open < 0.5 {
            // Kopmadan once gerilir
            draw(&self.band, vec2(0.0, 0.03 * open.max(0.0)), 1.0);
        } else {
            let apart = 0.12 * (open - 1.0);
            draw(&self.torn[0], vec2(-apart, 0.0), 1.0);
            draw(&self.torn[1], vec2(apart, apart), 1.0);
        }
    }
}

/// Dogrulanmis kurulum dosyasini acar; yonetici iznini Windows sorar. Vazgecilirse dugme durur.
#[cfg(windows)]
pub fn open_installer(file: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("open".as_ref()), wide(file.as_os_str()));
    unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
}

/// Oteki sistemlerde `update::FILE` yoktur.
#[cfg(not(windows))]
pub fn open_installer(_: &std::path::Path) {}

/// Telefon boyunda pencere
pub fn phone(ctx: &egui::Context) -> bool {
    ctx.content_rect().width() < 480.0
}

fn load_png(ctx: &egui::Context, png: &[u8]) -> egui::TextureHandle {
    let png = image::load_from_memory(png).expect("gomulu logo").into_rgba8();
    let png = egui::ColorImage::from_rgba_unmultiplied([png.width() as usize, png.height() as usize], &png);
    ctx.load_texture("logo", png, egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..Default::default() })
}

impl App {
    /// `persist`: ayarlar diske yazilsin mi (testlerde hayir).
    pub fn new(ctx: &egui::Context, settings: Settings, persist: bool, world: impl World) -> Self {
        install(ctx);
        apply(ctx, &settings.theme());
        let saved = serde_json::to_vec(&settings).unwrap_or_default();
        let repaint = ctx.clone();
        let wake = move || repaint.request_repaint();
        let update = Arc::new(OnceLock::new());
        if persist {
            if settings.tray {
                crate::tray::spawn(Some("--tray"));
            }
            let (found, ctx) = (update.clone(), ctx.clone());
            unhush_core::update::clean();
            unhush_core::update::watch(move |v| {
                let _ = found.set(v);
                ctx.request_repaint();
            });
        }
        Self {
            page: Page::Home,
            settings,
            model: Model::new(wake, world),
            update,
            link: Default::default(),
            new_site: String::new(),
            problem_site: String::new(),
            new_app: String::new(),
            community: Default::default(),
            code: String::new(),
            apps: Default::default(),
            save_error: None,
            system: Default::default(),
            logo: OnceLock::new(),
            face: OnceLock::new(),
            drawn: None,
            theme: None,
            saved,
            frames: Frames::wanted(),
            persist,
        }
    }

    pub fn load_apps(&self, ctx: &egui::Context) {
        let (list, ctx, l) = (self.apps.clone(), ctx.clone(), self.settings.lang);
        std::thread::spawn(move || {
            let found = apps::installed(l);
            *list.lock().unwrap_or_else(|e| e.into_inner()) = Some(found);
            ctx.request_repaint();
        });
    }

    fn save_if_changed(&mut self) {
        let now = serde_json::to_vec(&self.settings).unwrap_or_default();
        if self.persist && now != self.saved {
            self.save_error = self.settings.save().err().map(|e| e.to_string());
            // Zaten aciksa ikincisi kendisi kapanir; ayar kapaliysa da
            if self.settings.tray {
                crate::tray::spawn(Some("--tray"));
            }
            self.saved = now;
        }
    }

    fn update_theme(&mut self, ctx: &egui::Context) {
        let kind = self.settings.palette();
        if kind == MonetPaletteKind::Wallpaper {
            system_color::set_picked(&self.settings.theme_wallpaper);
        }
        if matches!(kind, MonetPaletteKind::Wallpaper | MonetPaletteKind::System) {
            // Yeni duvar kagidi ya da sistem rengi pencere bostayken de yakalansin
            ctx.request_repaint_after(std::time::Duration::from_secs(5));
        }
        let theme = self.settings.theme();
        if self.theme != Some(theme) {
            apply(ctx, &theme);
            self.theme = Some(theme);
            ctx.request_repaint();
        }
    }

    /// Ust serit: solda ad, sagda durum anahtari ve Hakkinda.
    fn header(&mut self, ui: &mut Ui) {
        let l = self.settings.lang;
        // Logo ve ad tek dugme: ana sayfaya doner
        let name = ui.painter().layout_no_wrap(unhush_core::NAME.to_owned(), font(16.0), pal().text);
        let (brand, resp) = ui.allocate_exact_size(vec2(40.0 + name.size().x, 32.0), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, unhush_core::NAME));
        if resp.clicked() {
            self.page = Page::Home;
        }
        let tile = brand.with_max_x(brand.left() + 32.0).shrink(brand.height() - pressed(ui, &resp, 1.0).height());
        ui.painter().rect_filled(tile, 10, pal().accent);
        egui::Image::new(self.logo.get_or_init(|| load_png(ui.ctx(), include_bytes!("../assets/logo.png"))))
            .tint(pal().on_accent)
            .paint_at(ui, tile.shrink(5.0));
        ui.painter().galley(pos2(brand.left() + 40.0, brand.center().y - name.size().y / 2.0), name, pal().text);
        focus_ring(ui, &resp, egui::CornerRadius::same(10));
        resp.on_hover_text(Page::Home.title(l)).on_hover_cursor(egui::CursorIcon::PointingHand);
        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            let color = if self.page == Page::About { pal().accent } else { pal().muted };
            if icon_button(ui, Icon::Info, Page::About.title(l), color).clicked() {
                self.page = Page::About;
            }
            // Ana sayfada buyuk dugme zaten var; baska sayfadayken buradan acilip kapanir
            if self.page != Page::Home {
                ui.add_space(4.0);
                let mut on = matches!(self.model.power, Power::On | Power::Starting);
                let label = if on { l.t("Durdur", "Stop") } else { l.t("Başlat", "Start") };
                let clicked = ui.add_enabled_ui(self.model.can_toggle(), |ui| toggle(ui, &mut on, label).clicked()).inner;
                if clicked {
                    self.model.toggle_power(&self.settings);
                }
                let (text, color) = self.status();
                ui.label(egui::RichText::new(text).size(12.5).color(color));
            }
        });
    }

    /// Alt ortada duran yuzen menu. Secili sayfanin vurgusu digerine kayar.
    fn dock(&mut self, ui: &mut Ui) {
        const PAD: f32 = 5.0;
        let n = Page::DOCK.len() as f32;
        let item = vec2(DOCK_ITEM.x.min((ui.available_width() - 2.0 * PAD) / n), DOCK_ITEM.y);
        let size = vec2(item.x * n, item.y) + egui::Vec2::splat(2.0 * PAD);
        let area = ui.available_rect_before_wrap();
        let bar = Rect::from_center_size(pos2(area.center().x, area.top() + size.y / 2.0), size);
        ui.painter().rect(bar, 22, pal().card, Stroke::new(1.0, pal().line), egui::StrokeKind::Inside);
        let slot = |i: f32| Rect::from_min_size(bar.min + vec2(PAD + i * item.x, PAD), item);

        let selected = Page::DOCK.iter().position(|p| *p == self.page);
        let shown = motion::fade(ui, ui.scope_id().with("shown"), selected.is_some(), MEDIUM);
        if let Some(i) = selected {
            let highlight = motion::slide(ui.ctx(), ui.scope_id().with("highlight"), slot(i as f32), bar.shrink(2.0));
            ui.painter().rect_filled(highlight, 17, pal().accent.gamma_multiply(shown));
        }
        // Dar pencerede en uzun ad ogesine sigacak kadar kuculur
        let widest = Page::DOCK
            .map(|p| ui.painter().layout_no_wrap(p.title(self.settings.lang).into(), font(11.5), pal().text).size().x)
            .into_iter()
            .fold(0.0, f32::max);
        let label_size = 11.5 * ((item.x - 6.0) / widest).min(1.0);
        for (i, page) in Page::DOCK.into_iter().enumerate() {
            let r = slot(i as f32);
            let label = page.title(self.settings.lang);
            let sel = self.page == page;
            let resp = ui.interact(r, ui.scope_id().with(i), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
            resp.widget_info(|| WidgetInfo::selected(Role::Tab, true, sel, label));
            if resp.clicked() {
                self.page = page;
            }
            let h = motion::fade(ui, resp.id.with("h"), resp.hovered() || resp.has_focus(), FAST);
            let t = motion::fade(ui, resp.id.with("s"), sel, MEDIUM);
            let fg = mix(mix(pal().muted, pal().text, h), pal().on_accent, t);
            let c = r.center();
            // Imlec gelince ya da secilince simge hafifce kalkar
            let lift = motion::spring(ui.ctx(), resp.id.with("lift"), if sel || resp.hovered() { 1.5 } else { 0.0 }, 0.35);
            let p = ui.painter();
            p.text(pos2(c.x, c.y - 8.0 - lift), Align2::CENTER_CENTER, page.icon().text(), icon_font(22.0), fg);
            p.text(pos2(c.x, c.y + 14.0), Align2::CENTER_CENTER, label, font(label_size), fg);
            if resp.has_focus() {
                p.rect_stroke(r.shrink(1.0), 16, Stroke::new(1.5, if sel { pal().on_accent } else { pal().accent }), egui::StrokeKind::Inside);
            }
        }
    }

    pub fn status(&self) -> (&'static str, egui::Color32) {
        let l = self.settings.lang;
        match self.model.power {
            _ if self.model.reachable == Some(false) => (l.t("Servis yok", "No service"), pal().err),
            _ if self.model.finding() => (l.t("Ayar aranıyor", "Searching"), pal().warn),
            _ if self.model.adapting => (l.t("Ağa uyum sağlanıyor", "Adapting to network"), pal().warn),
            Power::Off if self.model.error.is_some() || self.model.crashed.is_some() => (l.t("Sorun var", "Problem"), pal().err),
            Power::Off => (l.t("Kapalı", "Off"), pal().muted),
            Power::Starting => (l.t("Açılıyor", "Starting"), pal().warn),
            Power::On => (l.t("Açık", "On"), pal().ok),
            Power::Stopping => (l.t("Kapanıyor", "Stopping"), pal().warn),
        }
    }

    /// Ana sayfanin tek buyuk dugmesi. Halka acilirken dolar, beklerken doner.
    pub fn power_dial(&mut self, ui: &mut Ui) {
        const R: f32 = 74.0;
        let l = self.settings.lang;
        let on = matches!(self.model.power, Power::On | Power::Stopping);
        let label = if on { l.t("Durdur", "Stop") } else { l.t("Başlat", "Start") };
        let enabled = self.model.can_toggle();
        let sense = if enabled { Sense::click() } else { Sense::hover() };
        let (rect, resp) = ui.allocate_exact_size(vec2(R * 2.0 + 24.0, R * 2.0 + 24.0), sense);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, label));
        let c = rect.center();
        let hot = enabled && (resp.hovered() || resp.has_focus());
        let h = motion::fade(ui, resp.id.with("h"), hot, FAST);
        let is_on = self.model.power == Power::On;
        let t = motion::fade(ui, resp.id.with("on"), is_on, 0.35);
        let open = motion::spring(ui.ctx(), resp.id.with("open"), f32::from(u8::from(is_on)), 0.35);
        let press = 5.0 * motion::spring(ui.ctx(), resp.id.with("press"), f32::from(u8::from(resp.is_pointer_button_down_on())), 0.35);
        // Acikken isilti soluk alip verir
        // Telefonda surekli cizmek pil yer
        let breath = if is_on && !phone(ui.ctx()) { motion::pulse(ui, 3.2) } else { 0.0 };
        let p = ui.painter();
        for i in 1..=4 {
            p.circle_filled(c, R + (2.0 + breath) * i as f32, pal().accent.gamma_multiply((0.04 + 0.02 * breath) * t));
        }
        p.circle_filled(c, R - 12.0 - press, mix(mix(pal().card, pal().raised, h), mix(pal().accent, egui::Color32::WHITE, h * 0.25), t));
        p.circle_stroke(c, R - 3.0, Stroke::new(5.0, mix(pal().line, pal().muted, h * 0.4)));
        if self.model.reachable != Some(false) && !enabled {
            arc(ui, c, R - 3.0, 5.0, pal().accent, spin(ui), 0.25);
        } else if t > 0.0 {
            arc(ui, c, R - 3.0, 5.0, pal().accent, 0.0, t);
        }
        let face = Rect::from_center_size(c, egui::Vec2::splat(78.0 - press));
        self.face.get_or_init(|| Face::load(ui.ctx())).paint(ui, face, mix(mix(pal().text, pal().accent, h), pal().on_accent, t), open);
        if resp.has_focus() {
            p.circle_stroke(c, R + 6.0, Stroke::new(1.5, pal().accent));
        }
        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
            self.model.toggle_power(&self.settings);
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        let link = self.link.lock().unwrap_or_else(|e| e.into_inner()).take();
        if link.is_some_and(|x| self.model.open_link(&x, &mut self.settings)) {
            self.page = Page::Sites;
        }
        self.update_theme(ui.ctx());
        let now = ui.input(|i| i.time);
        self.model.tick(now, &mut self.settings);
        motion::set(self.settings.motion);

        let frame = egui::Frame::new().fill(pal().bg);
        egui::Panel::top("header")
            .resizable(false)
            .show_separator_line(false)
            .exact_size(56.0)
            .frame(frame.inner_margin(Margin::symmetric(16, 8)))
            .show(ui, |ui| ui.horizontal_centered(|ui| self.header(ui)));
        // Ekran klavyesi acikken kalan yer yazilan alana kalsin
        let typing = ui.ctx().content_rect().height() < 480.0 && ui.ctx().egui_wants_keyboard_input();
        // Panel kalkmaz, sifira iner: kalkarsa sayfadaki kimlikler kayar ve yazilan alan odagini yitirir
        let (height, margin) = if typing { (0.0, Margin::ZERO) } else { (82.0, Margin { left: 10, right: 10, top: 6, bottom: 14 }) };
        egui::Panel::bottom("dock").resizable(false).show_separator_line(false).exact_size(height).frame(frame.inner_margin(margin)).show(ui, |ui| {
            if !typing {
                self.dock(ui);
            }
        });
        // Menuden sonra: basildigi karede yeni sayfa hazir halde gorunup kaybolmasin
        if self.drawn != Some(self.page) {
            let place = |page: Page| Page::DOCK.iter().position(|p| *p == page);
            let from = match (self.drawn.and_then(place), place(self.page)) {
                (Some(a), Some(b)) if a < b => 1.0,
                (Some(_), Some(_)) => -1.0,
                _ => 0.0,
            };
            motion::page_changed(ui.ctx(), from);
            self.drawn = Some(self.page);
        }
        motion::begin(ui.ctx());
        egui::CentralPanel::default().frame(egui::Frame::new().fill(pal().bg)).show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt(self.page as u8).auto_shrink(false).show(ui, |ui| {
                let w = (ui.available_width() - 28.0).min(CONTENT_MAX);
                let side = (ui.available_width() - w) / 2.0;
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.add_space(side);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.vertical(|ui| {
                        ui.set_width(w);
                        ui.add_space(8.0);
                        ui.spacing_mut().item_spacing.y = 10.0;
                        pages::show(self, ui);
                        ui.add_space(8.0);
                    });
                });
            });
        });
        self.save_if_changed();
        if self.model.busy() || self.model.settling() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        if let Some(f) = &mut self.frames {
            f.begin(frame);
        }
        self.show(ui);
    }

    fn output_hook(&mut self, ctx: &egui::Context, output: &mut egui::FullOutput) {
        if let Some(line) = self.frames.as_mut().and_then(|f| f.end(ctx, output, self.page)) {
            eprintln!("{line}");
        }
    }
}
