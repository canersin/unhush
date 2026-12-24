#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::{self, ViewportCommand};
use unhush_app::{app::App, model::Settings, tray};
use unhush_core::{backend::Real, NAME};

fn main() -> eframe::Result {
    match std::env::args().nth(1).as_deref() {
        // Oturum acildi: "bilgisayar acilinca baslat" kapaliysa hicbir sey gorunmez
        Some("--login") if !tray::wanted_at_login() => return Ok(()),
        Some("--login" | "--tray") => {
            tray::run();
            return Ok(());
        }
        _ => {}
    }
    let Some(_lock) = tray::lock("window.lock") else {
        // Pencere zaten acik: one gelsin
        if let Some(f) = tray::show_request() {
            let _ = std::fs::write(f, "");
        }
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    register_service();
    let settings = Settings::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(NAME)
            .with_app_id("unhush")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default())
            .with_inner_size([1000.0, 680.0])
            // Linux telefonlar 360 genisliktedir; ekran klavyesi acilinca yukseklik yariya iner
            .with_min_inner_size([340.0, 300.0]),
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|cc| {
            come_forward_when_asked(cc.egui_ctx.clone());
            Ok(Box::new(App::new(&cc.egui_ctx, settings, true, Real)))
        }),
    )
}

fn come_forward_when_asked(ctx: egui::Context) {
    let Some(request) = tray::show_request() else { return };
    let _ = std::fs::remove_file(&request);
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        if std::fs::remove_file(&request).is_ok() {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
    });
}

/// macOS'ta kurulum programi yoktur: servis, uygulama ilk acildiginda (ve guncellenince) oturuma kaydedilir.
#[cfg(target_os = "macos")]
fn register_service() {
    use unhush_core::{client, proto::Request, VERSION};
    let current = matches!(client::call(&Request::Status), Ok(Ok(s)) if s.version == VERSION);
    let service = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("unhush-service")));
    if let (false, Some(service)) = (current, service.filter(|s| s.exists())) {
        let _ = std::process::Command::new(service).arg("install").status();
    }
}
