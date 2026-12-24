//! Saatin yanindaki simge. Pencereden ayri, kucuk bir surectir: pencere kapaninca da kalir, ekran karti kullanmaz.
use crate::i18n::Lang;
use std::{fs::File, path::PathBuf, process::Command, time::Duration};
use unhush_core::{
    backend::{self, Real},
    client,
    proto::Request,
    settings::Settings,
    NAME,
};

const POLL: Duration = Duration::from_secs(3);

/// Ayni isi yapan ikinci surec acilmasin. Dosya acik kaldikca kilit durur; surec olunce sistem birakir.
pub fn lock(name: &str) -> Option<File> {
    let dir = Settings::dir()?;
    std::fs::create_dir_all(&dir).ok()?;
    let file = File::options().create(true).append(true).open(dir.join(name)).ok()?;
    file.try_lock().is_ok().then_some(file)
}

/// Acik pencereden one gelmesini isteyen dosya
pub fn show_request() -> Option<PathBuf> {
    Some(Settings::dir()?.join("window.show"))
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
        s.tray.then_some(Self { state, lang: s.lang })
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

    fn quit(self) -> &'static str {
        self.lang.t("Simgeyi kapat", "Close this icon")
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
            vec![
                item(v.status(), false, |_| {}),
                item(v.switch(), v.state != State::Gone, View::toggle),
                MenuItem::Separator,
                item(v.open(), true, |_| spawn(None)),
                item(v.quit(), true, |_| std::process::exit(0)),
            ]
        }
    }

    let (Some(_lock), Some(mut view)) = (lock("tray.lock"), View::now()) else { return };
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
        event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
        window::WindowId,
    };

    struct Parts {
        icon: TrayIcon,
        status: MenuItem,
        switch: MenuItem,
        open: MenuItem,
        quit: MenuItem,
    }

    struct Tray {
        view: View,
        parts: Option<Parts>,
    }

    fn icon(view: View) -> Option<Icon> {
        Icon::from_rgba(pixels(matches!(view.state, State::On | State::Adapting), 32), 32, 32).ok()
    }

    impl Tray {
        fn build(&self) -> Option<Parts> {
            let v = self.view;
            let status = MenuItem::new(v.status(), false, None);
            let [switch, open, quit] = [v.switch(), v.open(), v.quit()].map(|t| MenuItem::new(t, true, None));
            let menu = Menu::with_items(&[&status, &switch, &PredefinedMenuItem::separator(), &open, &quit]).ok()?;
            let builder = TrayIconBuilder::new().with_menu(Box::new(menu)).with_menu_on_left_click(cfg!(target_os = "macos")).with_tooltip(v.title());
            #[cfg(target_os = "macos")]
            let builder = builder.with_icon_templated(icon(v)?);
            #[cfg(not(target_os = "macos"))]
            let builder = builder.with_icon(icon(v)?);
            Some(Parts { icon: builder.build().ok()?, status, switch, open, quit })
        }

        fn refresh(&mut self, view: View) {
            self.view = view;
            let Some(p) = &self.parts else { return };
            p.status.set_text(view.status());
            p.switch.set_text(view.switch());
            p.switch.set_enabled(view.state != State::Gone);
            p.open.set_text(view.open());
            p.quit.set_text(view.quit());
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
                    Some(p) if e.id == p.open.id() => spawn(None),
                    Some(p) if e.id == p.quit.id() => events.exit(),
                    _ => {}
                },
            }
        }
    }

    let (Some(_lock), Some(view)) = (lock("tray.lock"), View::now()) else { return };
    let mut builder = EventLoop::<Wake>::with_user_event();
    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder.with_activation_policy(ActivationPolicy::Accessory); // Dock'ta gorunmez
    }
    let Ok(events) = builder.build() else { return };
    events.set_control_flow(ControlFlow::Wait);
    let send = || events.create_proxy();
    let (menu, click, poll) = (send(), send(), send());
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
    let _ = events.run_app(&mut Tray { view, parts: None });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_decoded_and_shows_the_state() {
        for on in [true, false] {
            assert_eq!(pixels(on, 32).len(), 32 * 32 * 4);
            assert!(pixels(on, 32).chunks(4).any(|p| p[3] == 255));
        }
        assert_ne!(pixels(true, 32), pixels(false, 32));
    }
}
