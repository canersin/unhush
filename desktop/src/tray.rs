//! Saatin yanindaki simge. Pencereden ayri, kucuk bir surectir: pencere kapaninca da kalir, ekran karti kullanmaz.
use crate::i18n::Lang;
use std::{
    fs::{File, TryLockError},
    path::{Path, PathBuf},
    process::Command,
    sync::OnceLock,
    time::Duration,
};
use unhush_core::{
    backend::{self, Real},
    client,
    proto::Request,
    settings::Settings,
    system, update, NAME,
};

/// Bulunan yeni surum
static UPDATE: OnceLock<String> = OnceLock::new();

const POLL: Duration = Duration::from_secs(3);

/// Ayni isi yapan ikinci surec acilmasin: None, baskasi zaten calisiyor demektir. Dosya acik kaldikca kilit durur;
/// surec olunce sistem birakir. Kilit baska bir nedenle alinamazsa program yine de acilir.
pub fn lock(name: &str) -> Option<Option<File>> {
    match Settings::dir().map(|dir| lock_in(&dir, name)) {
        Some(Err(TryLockError::WouldBlock)) => None,
        Some(Ok(file)) => Some(Some(file)),
        Some(Err(TryLockError::Error(_))) | None => Some(None),
    }
}

fn lock_in(dir: &Path, name: &str) -> Result<File, TryLockError> {
    let open = || {
        std::fs::create_dir_all(dir)?;
        // Windows yalniz eklemeye acilan dosyayi kilitlemez: okuma izni de gerekir
        File::options().create(true).read(true).append(true).open(dir.join(name))
    };
    let file = open().map_err(TryLockError::Error)?;
    file.try_lock()?;
    Ok(file)
}

/// Acik pencereden one gelmesini isteyen dosya
pub fn show_request() -> Option<PathBuf> {
    Some(Settings::dir()?.join("window.show"))
}

/// Acik pencereden kapanmasini isteyen dosya
pub fn close_request() -> Option<PathBuf> {
    Some(Settings::dir()?.join("window.close"))
}

/// Pencere kapanana kadar bekler: icinde arama suruyorsa motoru yeniden baslatabilirdi.
fn close_window() {
    if lock("window.lock").is_some() {
        return;
    }
    if let Some(f) = close_request() {
        let _ = std::fs::write(f, "");
    }
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(100));
        if lock("window.lock").is_some() {
            return;
        }
    }
}

pub fn spawn(argument: Option<&str>) {
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(mut child) = Command::new(exe).args(argument).spawn() {
            // Beklenmeyen surec bittikten sonra da listede kalir
            std::thread::spawn(move || child.wait());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum State {
    On,
    Off,
    Adapting,
    /// Servise ulasilamiyor
    Gone,
}

#[derive(Clone, Copy, PartialEq, Debug)]
struct View {
    state: State,
    lang: Lang,
    update: bool,
}

impl View {
    /// None: kullanici simgeyi ayarlardan kapatti
    fn now() -> Option<Self> {
        let s = Settings::load();
        let state = match client::call(&Request::Status) {
            Ok(Ok(st)) if st.adapting => State::Adapting,
            Ok(Ok(st)) if st.running => State::On,
            Ok(_) => State::Off,
            Err(_) => State::Gone,
        };
        s.tray.then_some(Self { state, lang: s.lang, update: UPDATE.get().is_some() })
    }

    fn status(self) -> &'static str {
        let l = self.lang;
        match self.state {
            State::On => l.t("Açık", "On"),
            State::Off => l.t("Kapalı", "Off"),
            State::Adapting => l.t("Ağa uyum sağlanıyor", "Adapting to network"),
            State::Gone => l.t("Servis çalışmıyor", "Service is not running"),
        }
    }

    fn title(self) -> String {
        format!("{NAME}: {}", self.status())
    }

    fn switch(self) -> &'static str {
        if matches!(self.state, State::On | State::Adapting) {
            self.lang.t("Durdur", "Stop")
        } else {
            self.lang.t("Başlat", "Start")
        }
    }

    fn open(self) -> &'static str {
        self.lang.t("Pencereyi aç", "Open window")
    }

    fn update(self) -> String {
        match UPDATE.get() {
            Some(v) => format!("{} {v}", self.lang.t("Yeni sürümü indir:", "Get the new version:")),
            None => self.lang.t("Sürüm güncel", "Up to date").into(),
        }
    }

    fn quit(self) -> &'static str {
        self.lang.t("Simgeyi kapat", "Close this icon")
    }

    fn quit_all(self) -> &'static str {
        self.lang.t("Unhush'ı tamamen kapat", "Quit Unhush")
    }

    /// Pencereyi kapatir, motoru durdurur, sonra `done` ile simge gider. Motor durmadiysa simge kalir:
    /// arkada calisan bir sey gozden kaybolmasin.
    fn shut_down(self, done: impl FnOnce() + Send + 'static) {
        std::thread::spawn(move || {
            close_window();
            match client::call(&Request::Status) {
                Ok(_) if !matches!(client::call(&Request::Stop), Ok(Ok(_))) => {
                    notify(NAME, self.lang.t("Durdurulamadı, hâlâ açık.", "Could not stop; it is still on."));
                }
                _ => done(),
            }
        });
    }

    /// Ayri is parcaciginda: site adreslerini cozmek zaman alabilir, menu donmasin.
    fn toggle(self) {
        std::thread::spawn(move || {
            let request = match self.state {
                State::On | State::Adapting => Request::Stop,
                State::Gone => return,
                State::Off => {
                    let mut config = Settings::load().engine_config();
                    backend::fill_ips(&Real, &mut config);
                    Request::Start(config)
                }
            };
            let _ = client::call(&request);
        });
    }
}

/// Bilgisayar yeni acildiysa servis henuz yanit vermeyebilir: biraz beklenir.
pub fn wanted_at_login() -> bool {
    for i in 0..15 {
        std::thread::sleep(Duration::from_secs(u64::from(i > 0) * 2));
        if let Ok(Ok(st)) = client::call(&Request::Status) {
            return st.autostart || st.running || st.adapting;
        }
    }
    false
}

/// Yeni surumu arar; her surumu bir kez bildirir, menude hep gosterir.
fn watch_updates() {
    update::watch(|v| {
        let seen = Settings::dir().map(|d| d.join("update.seen"));
        let known = seen.as_ref().and_then(|f| std::fs::read_to_string(f).ok()).is_some_and(|s| s == v);
        let _ = UPDATE.set(v.clone());
        if !known {
            let l = Settings::load().lang;
            notify(&format!("{NAME} {v}"), l.t("Yeni sürüm çıktı. Simgenin menüsünden indirebilirsin.", "A new version is out. Get it from the icon's menu."));
            if let Some(f) = seen {
                let _ = std::fs::write(f, v);
            }
        }
    });
}

#[cfg(target_os = "linux")]
fn notify(title: &str, text: &str) {
    use std::collections::HashMap;
    use zbus::zvariant::Value;
    let Ok(bus) = zbus::blocking::Connection::session() else { return };
    let icon = if std::path::Path::new("/opt/unhush/icon.png").exists() { "/opt/unhush/icon.png" } else { "unhush" };
    let body = (NAME, 0u32, icon, title, text, Vec::<&str>::new(), HashMap::<&str, Value>::new(), -1i32);
    let _ = bus.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", Some("org.freedesktop.Notifications"), "Notify", &body);
}

/// Metinler sabittir; yalniz surum numarasi degisir ve o da `x.y.z` bicimindedir.
#[cfg(target_os = "macos")]
fn notify(title: &str, text: &str) {
    let script = format!("display notification {text:?} with title {title:?}");
    let _ = Command::new("/usr/bin/osascript").args(["-e", &script]).status();
}

/// Bildirim icin kisa sure duran ikinci bir simge: tepsi kutuphanesi bildirim gostermeyi bilmiyor.
#[cfg(windows)]
fn notify(title: &str, text: &str) {
    use windows_sys::Win32::{
        Foundation::HWND,
        UI::{
            Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIIF_INFO, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW},
            WindowsAndMessaging::{CreateWindowExW, DestroyWindow, LoadIconW, HWND_MESSAGE, IDI_INFORMATION},
        },
    };
    fn put(to: &mut [u16], text: &str) {
        let end = to.len() - 1;
        to[..end].iter_mut().zip(text.encode_utf16()).for_each(|(a, b)| *a = b);
    }
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    unsafe {
        let null = std::ptr::null_mut;
        let window: HWND = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, HWND_MESSAGE, null(), null(), std::ptr::null());
        if window.is_null() {
            return;
        }
        let mut icon: NOTIFYICONDATAW = std::mem::zeroed();
        icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        icon.hWnd = window;
        icon.uFlags = NIF_ICON | NIF_INFO;
        icon.hIcon = LoadIconW(null(), IDI_INFORMATION);
        icon.dwInfoFlags = NIIF_INFO;
        put(&mut icon.szInfoTitle, title);
        put(&mut icon.szInfo, text);
        if Shell_NotifyIconW(NIM_ADD, &icon) != 0 {
            std::thread::sleep(Duration::from_secs(12));
            Shell_NotifyIconW(NIM_DELETE, &icon);
        }
        DestroyWindow(window);
    }
}

/// Uygulama kendisi indirebiliyorsa pencere acilir: kart ana sayfada.
fn open_update() {
    if update::FILE.is_some() {
        return spawn(None);
    }
    system::open_page(&update::page());
}

/// Simge, `size` x `size` RGBA: acikken cizgi kopuk ve gozler acik, kapaliyken cizgi saglam ve gozler kisik.
/// Beyaz yuzun arkasinda siyah zemin var, boylece acik ve koyu panelde de secilir. macOS rengi kendi verdigi icin
/// orada zemin saydamdir.
fn pixels(on: bool, size: u32) -> Vec<u8> {
    let png: &[u8] = if on { include_bytes!("../assets/tray-on.png") } else { include_bytes!("../assets/tray-off.png") };
    let icon = image::load_from_memory(png).expect("gomulu simge");
    let mut icon = icon.resize(size, size, image::imageops::FilterType::Triangle).into_rgba8();
    if cfg!(target_os = "macos") {
        icon.pixels_mut().for_each(|p| p.0 = [0, 0, 0, p[0].min(p[3])]);
    }
    icon.into_raw()
}

#[cfg(target_os = "linux")]
pub fn run() {
    use ksni::{blocking::TrayMethods, menu::StandardItem, Icon, MenuItem};

    struct Tray(View);

    fn item(label: &str, enabled: bool, act: fn(View)) -> MenuItem<Tray> {
        StandardItem { label: label.into(), enabled, activate: Box::new(move |t: &mut Tray| act(t.0)), ..Default::default() }.into()
    }

    impl ksni::Tray for Tray {
        fn id(&self) -> String {
            "unhush".into()
        }
        fn title(&self) -> String {
            self.0.title()
        }
        fn icon_pixmap(&self) -> Vec<Icon> {
            let on = matches!(self.0.state, State::On | State::Adapting);
            let argb = |size: u32| pixels(on, size).as_chunks::<4>().0.iter().flat_map(|p| [p[3], p[0], p[1], p[2]]).collect();
            [22, 44].map(|s| Icon { width: s, height: s, data: argb(s as u32) }).to_vec()
        }
        fn activate(&mut self, _: i32, _: i32) {
            spawn(None);
        }
        fn menu(&self) -> Vec<MenuItem<Self>> {
            let v = self.0;
            let mut menu = vec![
                item(v.status(), false, |_| {}),
                item(v.switch(), v.state != State::Gone, View::toggle),
                MenuItem::Separator,
                item(v.open(), true, |_| spawn(None)),
                item(v.quit(), true, |_| std::process::exit(0)),
                item(v.quit_all(), true, |v| v.shut_down(|| std::process::exit(0))),
            ];
            if v.update {
                menu.insert(3, item(&v.update(), true, |_| open_update()));
            }
            menu
        }
    }

    let (Some(_lock), Some(mut view)) = (lock("tray.lock"), View::now()) else { return };
    watch_updates();
    // Oturum acilirken panel henuz hazir olmayabilir
    let Some(handle) = (0..20).find_map(|i| {
        std::thread::sleep(Duration::from_secs(u64::from(i > 0) * 3));
        Tray(view).spawn().ok()
    }) else {
        return;
    };
    loop {
        std::thread::sleep(POLL);
        let Some(now) = View::now() else { return };
        if now != view {
            view = now;
            handle.update(|t| t.0 = now);
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub fn run() {
    use tray_icon::{
        menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
        Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent,
    };
    use winit::{
        application::ApplicationHandler,
        event::WindowEvent,
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
        window::WindowId,
    };

    struct Parts {
        icon: TrayIcon,
        status: MenuItem,
        switch: MenuItem,
        update: MenuItem,
        open: MenuItem,
        quit: MenuItem,
        quit_all: MenuItem,
    }

    struct Tray {
        view: View,
        parts: Option<Parts>,
        events: EventLoopProxy<Wake>,
    }

    fn icon(view: View) -> Option<Icon> {
        Icon::from_rgba(pixels(matches!(view.state, State::On | State::Adapting), 32), 32, 32).ok()
    }

    impl Tray {
        fn build(&self) -> Option<Parts> {
            let v = self.view;
            let status = MenuItem::new(v.status(), false, None);
            let [switch, open, quit, quit_all] = [v.switch(), v.open(), v.quit(), v.quit_all()].map(|t| MenuItem::new(t, true, None));
            let update = MenuItem::new(v.update(), v.update, None);
            let menu = Menu::with_items(&[&status, &switch, &PredefinedMenuItem::separator(), &update, &open, &quit, &quit_all]).ok()?;
            let builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(cfg!(target_os = "macos")).with_tooltip(v.title());
            #[cfg(target_os = "macos")]
            let builder = builder.with_icon_templated(icon(v)?);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.with_icon(icon(v)?);
            Some(Parts { icon: builder.build().ok()?, status, switch, update, open, quit, quit_all })
        }

        fn refresh(&mut self, view: View) {
            self.view = view;
            let Some(p) = &self.parts else { return };
            p.status.set_text(view.status());
            p.switch.set_text(view.switch());
            p.switch.set_enabled(view.state != State::Gone);
            p.update.set_text(view.update());
            p.update.set_enabled(view.update);
            p.open.set_text(view.open());
            p.quit.set_text(view.quit());
            p.quit_all.set_text(view.quit_all());
            let _ = p.icon.set_tooltip(Some(view.title()));
            // macOS simgeyi cubugun rengine boyar; oteki sistemlerde bu cagri yok
            #[cfg(target_os = "macos")]
            let _ = p.icon.set_icon_templated(icon(view));
            #[cfg(not(target_os = "macos"))]
            let _ = p.icon.set_icon(icon(view));
        }
    }

    enum Wake {
        View(Option<View>),
        Menu(MenuEvent),
        Icon(TrayIconEvent),
    }

    impl ApplicationHandler<Wake> for Tray {
        fn resumed(&mut self, _: &ActiveEventLoop) {
            if self.parts.is_none() {
                self.parts = self.build();
            }
        }
        fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
        fn user_event(&mut self, events: &ActiveEventLoop, wake: Wake) {
            match wake {
                Wake::View(None) => events.exit(),
                Wake::View(Some(v)) if v != self.view => self.refresh(v),
                Wake::View(_) => {}
                Wake::Icon(TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }) => spawn(None),
                Wake::Icon(_) => {}
                Wake::Menu(e) => match &self.parts {
                    Some(p) if e.id == p.switch.id() => self.view.toggle(),
                    Some(p) if e.id == p.update.id() => open_update(),
                    Some(p) if e.id == p.open.id() => spawn(None),
                    Some(p) if e.id == p.quit.id() => events.exit(),
                    Some(p) if e.id == p.quit_all.id() => {
                        let events = self.events.clone();
                        self.view.shut_down(move || {
                            let _ = events.send_event(Wake::View(None));
                        });
                    }
                    _ => {}
                },
            }
        }
    }

    let (Some(_lock), Some(view)) = (lock("tray.lock"), View::now()) else { return };
    watch_updates();
    let mut builder = EventLoop::<Wake>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory); // Dock'ta gorunmez
    }
    let Ok(events) = builder.build() else { return };
    events.set_control_flow(ControlFlow::Wait);
    let send = || events.create_proxy();
    let (menu, click, poll, quit) = (send(), send(), send(), send());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e| {
        let _ = menu.send_event(Wake::Menu(e));
    })));
    TrayIconEvent::set_event_handler(Some(move |e| {
        let _ = click.send_event(Wake::Icon(e));
    }));
    std::thread::spawn(move || loop {
        std::thread::sleep(POLL);
        let view = View::now();
        if poll.send_event(Wake::View(view)).is_err() || view.is_none() {
            return;
        }
    });
    let _ = events.run_app(&mut Tray { view, parts: None, events: quit });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_running_copy_blocks_the_lock() {
        let dir = std::env::temp_dir().join(format!("unhush-lock-{}", std::process::id()));
        let first = lock_in(&dir, "window.lock").expect("ilk surec kilidi alir");
        assert!(matches!(lock_in(&dir, "window.lock"), Err(TryLockError::WouldBlock)));
        drop(first);
        assert!(lock_in(&dir, "window.lock").is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn icon_is_decoded_and_shows_the_state() {
        for on in [true, false] {
            assert_eq!(pixels(on, 32).len(), 32 * 32 * 4);
            assert!(pixels(on, 32).chunks(4).any(|p| p[3] == 255));
        }
        assert_ne!(pixels(true, 32), pixels(false, 32));
    }
}
