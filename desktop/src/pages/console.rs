//! Konsol ve TV: bu bilgisayar onlar icin proxy olur. Adres, port ve PS5'teki adimlar burada yazar.
use super::problem;
use crate::{app::App, i18n::Lang, model::Power, theme::*, widgets::*};
use eframe::egui::{self, RichText, Ui};
use unhush_core::console;

pub fn show(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(ui, l.t("Konsol ve TV", "Console and TV"), console::about(l));
    let m = &mut app.model;
    let mut on = m.console;
    card(ui, |ui| {
        let title = l.t("Konsol ve TV'lerle paylaş", "Share with consoles and TVs");
        ui.add_enabled_ui(m.reachable == Some(true), |ui| {
            setting(ui, title, console::limits(l), 50.0, |ui| toggle(ui, &mut on, title));
        });
    });
    if on != m.console {
        m.set_console(on);
    }
    if m.reachable == Some(false) {
        notice(ui, Icon::Warning, pal().warn, l.t("Arka plan servisi çalışmıyor.", "The background service is not running."));
    }
    if !on {
        return;
    }
    if let Some(e) = &m.console_error {
        return problem(ui, l, "console", &console::failed(e, l));
    }
    let Some(ip) = console::address() else {
        let text = l.t("Ev ağındaki adres bulunamadı. VPN açıksa kapat.", "No home network address was found. If a VPN is on, turn it off.");
        return notice(ui, Icon::Warning, pal().warn, text);
    };
    if m.power == Power::Off {
        let text = l
            .t("Unhush kapalı: konsol internete çıkar ama engelli siteler açılmaz.", "Unhush is off: the console gets online, but blocked sites stay blocked.");
        notice(ui, Icon::Warning, pal().warn, text);
    }
    card(ui, |ui| {
        for (name, value) in [(l.t("Adres", "Address"), ip.to_string()), (l.t("Port", "Port"), console::PORT.to_string())] {
            setting(ui, name, "", 260.0, |ui| ui.add(egui::Label::new(RichText::new(value).monospace().size(20.0).color(pal().accent)).selectable(true)));
        }
        divider(ui);
        for (i, step) in console::steps(l).iter().enumerate() {
            ui.label(RichText::new(format!("{}. {step}", i + 1)).size(13.5));
        }
        divider(ui);
        if m.console_seen.is_empty() {
            muted(ui, l.t("Henüz bağlanan cihaz yok.", "No device has connected yet."));
        } else {
            let text = format!("{} {}", l.t("Bağlı cihaz:", "Connected device:"), m.console_seen.join(", "));
            notice(ui, Icon::CheckCircle, pal().ok, &text);
        }
    });
    if let (Some(command), true) = (console::firewall(ip), m.console_seen.is_empty()) {
        card(ui, |ui| {
            muted(
                ui,
                l.t(
                    "Güvenlik duvarın açık. Konsol bağlanamazsa bu komutu terminalde çalıştır:",
                    "Your firewall is on. If the console cannot connect, run this in a terminal:",
                ),
            );
            ui.add(egui::Label::new(RichText::new(&command).monospace().size(11.5)).wrap().selectable(true));
            if pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Kopyala", "Copy"), 0.0).clicked() {
                ui.ctx().copy_text(command);
            }
        });
    }
}
