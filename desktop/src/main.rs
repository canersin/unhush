#![cfg_attr(windows, windows_subsystem = "windows")]
use eframe::egui::{self, ViewportCommand};
use std::sync::{Arc, Mutex};
use unhush_app::{app::App, model::Settings, tray};
use unhush_core::{backend::Real, NAME};

fn main() -> eframe::Result {
    // Tarayicidan "unhush:…" ile acildi. Icerigi `community::from_link` denetler, kullanici onaylar.
    let link = std::env::args().skip(1).find(|a| a.starts_with("unhush:"));
    match std::env::args().nth(1).as_deref() {
        // Oturum acildi: "bilgisayar acilinca baslat" kapaliysa hicbir sey gorunmez
        Some("--login") if !tray::wanted_at_login() => return Ok(()),
        Some("--login" | "--tray") => {
            tray::run();
            return Ok(());
        }
        _ => {}
    }
    let Some(lock) = tray::lock("window.lock") else {
        // Pencere zaten acik: one gelsin
        if let Some(f) = tray::show_request() {
            let _ = std::fs::write(f, link.unwrap_or_default());
        }
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    register_service();
    // Ekran karti kodu cokerse de sessizce kapanmasin
    #[cfg(windows)]
    let result = std::panic::catch_unwind(|| window(link)).unwrap_or_else(|p| {
        let text = p.downcast_ref::<String>().cloned().or_else(|| p.downcast_ref::<&str>().map(|s| (*s).to_owned()));
        Err(eframe::Error::AppCreation(text.unwrap_or_default().into()))
    });
    #[cfg(not(windows))]
    let result = window(link);
    drop(lock);
    #[cfg(windows)]
    if let Err(e) = &result {
        without_opengl(e);
    }
    result
}

/// OpenGL surucusu yoksa pencere Direct3D 12 ile yeniden acilir (olay dongusu ayni surecte ikinci kez kurulamaz).
#[cfg(windows)]
const DIRECT3D: &str = "--direct3d";

#[cfg(windows)]
fn without_opengl(error: &eframe::Error) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    let retried = std::env::args().any(|a| a == DIRECT3D);
    if !retried && std::env::current_exe().and_then(|exe| std::process::Command::new(exe).arg(DIRECT3D).spawn()).is_ok() {
        return;
    }
    let l = Settings::load().lang;
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let text =
        format!("{}\n\n{error}", l.t("Pencere açılamadı. Ekran kartı sürücünü güncelle.", "The window could not be opened. Update your graphics driver."));
    unsafe { MessageBoxW(std::ptr::null_mut(), wide(&text).as_ptr(), wide(NAME).as_ptr(), MB_ICONERROR) };
}

fn window(link: Option<String>) -> eframe::Result {
    let settings = Settings::load();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(NAME)
            .with_app_id("unhush")
            .with_icon(eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap_or_default())
            .with_inner_size([1000.0, 680.0])
            // Linux telefonlar 360 genisliktedir; ekran klavyesi acilinca yukseklik yariya iner
            .with_min_inner_size([340.0, 300.0]),
        #[cfg(windows)]
        renderer: if std::env::args().any(|a| a == DIRECT3D) { eframe::Renderer::Wgpu } else { eframe::Renderer::Glow },
        ..Default::default()
    };
    eframe::run_native(
        NAME,
        options,
        Box::new(|cc| {
            let app = App::new(&cc.egui_ctx, settings, true, Real);
            *app.link.lock().unwrap_or_else(|e| e.into_inner()) = link;
            obey_requests(cc.egui_ctx.clone(), app.link.clone());
            Ok(Box::new(app))
        }),
    )
}

/// Ikinci kez acilan uygulama pencereyi one getirtir ve varsa liste baglantisini verir, simgenin menusu kapattirir.
fn obey_requests(ctx: egui::Context, link: Arc<Mutex<Option<String>>>) {
    let (Some(show), Some(close)) = (tray::show_request(), tray::close_request()) else { return };
    let _ = std::fs::remove_file(&show);
    let _ = std::fs::remove_file(&close);
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_millis(300));
        let text = std::fs::read_to_string(&show).unwrap_or_default();
        if std::fs::remove_file(&show).is_ok() {
            if !text.is_empty() {
                *link.lock().unwrap_or_else(|e| e.into_inner()) = Some(text);
            }
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            ctx.request_repaint();
        }
        if std::fs::remove_file(&close).is_ok() {
            ctx.send_viewport_cmd(ViewportCommand::Close);
            ctx.request_repaint();
            // Kucultulmus pencere yeniden cizilmeyebilir, o zaman istegi de gormez
            std::thread::sleep(std::time::Duration::from_secs(2));
            std::process::exit(0);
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
