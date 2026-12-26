//! Sistem kontrolu (Linux): eksikler, nedenleri ve duzeltmesi. Root isini pkexec ile servis programi yapar.
use super::{details, problem};
use crate::{app::App, i18n::Lang, theme::*, widgets::*};
use eframe::egui::{self, RichText, Ui};
use std::sync::mpsc::{self, Receiver};
use unhush_core::system::{self, Check, Item, RootError, State};

#[derive(Default)]
pub struct System {
    /// Bos: sayfa ilk acildiginda bakilir
    pub checks: Vec<Check>,
    /// Bakildiginda uygulama secilmis miydi
    apps: bool,
    /// Kurulumdan once neyin degisecegi gosterilir
    pub confirm: Option<Vec<String>>,
    job: Option<Receiver<Result<(), RootError>>>,
    pub error: Option<RootError>,
}

impl System {
    fn start(&mut self, ctx: &egui::Context, command: Vec<String>) {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(system::as_root(&command));
            ctx.request_repaint();
        });
        (self.job, self.error) = (Some(rx), None);
    }
}

pub fn show(app: &mut App, ui: &mut Ui, l: Lang) {
    let running = app.model.reachable == Some(true);
    let apps = app.settings.selects_apps();
    let s = &mut app.system;
    if let Some(result) = s.job.as_ref().and_then(|j| j.try_recv().ok()) {
        (s.job, s.error) = (None, result.err());
        s.checks.clear();
    }
    // Servis yanit vermeye baslayinca ya da kesilince satiri eskimesin
    let stale = s.apps != apps || s.checks.first().is_none_or(|c| (c.state == State::Ok) != running);
    if stale {
        (s.checks, s.apps) = (system::checks(running, apps), apps);
    }

    heading(ui, l.t("Sistem kontrolü", "System check"), l.t("Çalışması için gerekenler ve eksikler.", "What it needs to work, and what is missing."));
    let mut wanted = None;
    card(ui, |ui| {
        ui.add_enabled_ui(s.job.is_none(), |ui| {
            for (i, c) in s.checks.iter().enumerate() {
                if i > 0 {
                    divider(ui);
                }
                let (icon, color, state) = match c.state {
                    State::Ok => (Icon::CheckCircle, pal().ok, l.t("Tamam", "OK")),
                    State::Warn => (Icon::Warning, pal().warn, l.t("Dikkat", "Note")),
                    State::Missing => (Icon::Cancel, pal().err, l.t("Eksik", "Missing")),
                };
                setting(ui, c.title(l), &c.message(l), 120.0, |ui| {
                    if let Some(fix) = &c.fix {
                        let label = if c.item == Item::Service { l.t("Kur", "Install") } else { l.t("Düzelt", "Fix") };
                        if pill(ui, Kind::Tonal, None, label, 0.0).clicked() {
                            wanted = Some(fix.clone());
                        }
                    } else {
                        ui.label(RichText::new(state).size(12.5).color(color));
                        ui.label(RichText::new(icon.text()).font(icon_font(19.0)).color(color));
                    }
                });
            }
        });
        details(ui, l, "system", &s.checks.iter().map(|c| format!("{}: {:?} {}", c.title(l), c.state, c.detail)).collect::<Vec<_>>().join("\n"));
    });

    if let Some(command) = wanted {
        if s.confirm.as_ref() == Some(&command) || command.last().map(String::as_str) != Some("install") {
            s.start(ui.ctx(), command);
        } else {
            s.confirm = Some(command);
        }
    }
    if s.job.is_some() {
        notice(
            ui,
            Icon::Info,
            pal().accent,
            l.t("Açılan pencerede izin ver. Parolanı bu uygulama görmez.", "Allow it in the window that opens. This app never sees your password."),
        );
    }
    if let (Some(command), None) = (s.confirm.clone(), &s.job) {
        card(ui, |ui| {
            let install = command.last().map(String::as_str) == Some("install");
            ui.label(
                RichText::new(if install {
                    l.t("Kurulunca ne değişecek?", "What will installing change?")
                } else {
                    l.t("Servis kaldırılsın mı?", "Remove the service?")
                })
                .size(15.0),
            );
            if install {
                system::changes(l).iter().for_each(|c| muted(ui, format!("• {c}")));
                if let Some(p) = system::other_zapret() {
                    notice(
                        ui,
                        Icon::Warning,
                        pal().warn,
                        &format!(
                            "{} {p}",
                            l.t(
                                "Sistemde başka bir zapret var, dokunulmayacak. Önce onu kapat:",
                                "Another zapret is on this system and will be left alone. Turn it off first:"
                            )
                        ),
                    );
                }
            } else {
                muted(
                    ui,
                    l.t(
                        "Engelli siteler yeniden kapanır. Kurulumun eklediği her şey silinir, ayarların kalır.",
                        "Blocked sites will be blocked again. Everything the installation added is deleted; your settings stay.",
                    ),
                );
            }
            ui.horizontal(|ui| {
                if pill(ui, Kind::Filled, None, if install { l.t("Devam et", "Continue") } else { l.t("Kaldır", "Remove") }, 0.0).clicked() {
                    s.confirm = None;
                    s.start(ui.ctx(), command);
                }
                if pill(ui, Kind::Outline, None, l.t("Vazgeç", "Cancel"), 0.0).clicked() {
                    s.confirm = None;
                }
            });
        });
    } else if let (true, None, Some(exe)) = (system::registered(), &s.job, system::service_exe()) {
        ui.horizontal(|ui| {
            if pill(ui, Kind::Outline, None, l.t("Servisi kaldır", "Remove the service"), 0.0).clicked() {
                s.confirm = Some(vec![exe.display().to_string(), "uninstall".into()]);
            }
        });
    }
    match &s.error {
        Some(RootError::Manual(command)) => {
            notice(
                ui,
                Icon::Info,
                pal().warn,
                l.t("İzin penceresi açılamadı. Şu komutu terminalde çalıştır:", "The permission window could not be opened. Run this in a terminal:"),
            );
            card(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(command).monospace().size(11.5)).wrap().selectable(true));
                if pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Kopyala", "Copy"), 0.0).clicked() {
                    ui.ctx().copy_text(command.clone());
                }
            });
        }
        Some(RootError::Cancelled) => {
            notice(ui, Icon::Info, pal().muted, l.t("İzin verilmedi, bir şey değişmedi.", "Permission was not given; nothing changed."))
        }
        Some(RootError::Failed(e)) => problem(
            ui,
            l,
            "root",
            &format!("{}\n{e}", l.t("Yapılamadı. Raporu kopyalayıp yardım isteyebilirsin.", "It did not work. You can copy the report and ask for help.")),
        ),
        None => {}
    }
}
