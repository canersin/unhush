//! Sayfalar
pub mod community;
pub mod console;
pub mod system;

use crate::{
    app::{App, Page},
    file_pick,
    i18n::Lang,
    model::*,
    motion,
    theme::{
        custom_color::{parse_hex, to_hex},
        *,
    },
    widgets::*,
};
use eframe::egui::{self, vec2, Layout, RichText, Sense, Ui};
use unhush_core::{
    apps,
    community::{self as lists, Change, Problem},
    config::AppMode,
    diagnose, names, strategy, transfer,
    update::{self, Download},
    why::{Cause, Fix},
};

pub fn show(app: &mut App, ui: &mut Ui) {
    let l = app.settings.lang;
    if let Some(e) = &app.save_error {
        notice(ui, Icon::Warning, pal().warn, &format!("{} {e}", l.t("Ayarlar kaydedilemedi:", "Settings could not be saved:")));
    }
    match app.page {
        Page::Home => home(app, ui, l),
        Page::Sites => sites(app, ui, l),
        Page::Community => community::show(app, ui, l),
        Page::Strategies => strategies(app, ui, l),
        Page::Settings => settings(app, ui, l),
        Page::Appearance => appearance(app, ui, l),
        Page::Advanced => advanced(app, ui, l),
        Page::About => about(app, ui, l),
        Page::System => system::show(app, ui, l),
        Page::Console => console::show(app, ui, l),
    }
}

/// Ne oldu, ne yapmali; ilk satirdan sonrasi "Ayrintilar" altinda.
fn problem(ui: &mut Ui, l: Lang, id: &str, text: &str) {
    let (head, rest) = text.split_once('\n').unwrap_or((text, ""));
    notice(ui, Icon::Warning, pal().err, head);
    details(ui, l, id, rest);
}

fn details(ui: &mut Ui, l: Lang, id: &str, text: &str) {
    if !text.is_empty() {
        egui::CollapsingHeader::new(RichText::new(l.t("Ayrıntılar", "Details")).size(12.5).color(pal().muted)).id_salt(id).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(text).monospace().size(11.5).color(pal().muted)).wrap().selectable(true));
        });
    }
}

fn home(app: &mut App, ui: &mut Ui, l: Lang) {
    let (state, color) = app.status();
    let hint = match app.model.power {
        _ if app.model.finding() => l.t("Bitince en iyisi seçilecek.", "The best one will be picked when done."),
        _ if app.model.reachable == Some(false) => l.t("Arka plan servisi çalışmıyor.", "The background service is not running."),
        _ if app.model.adapting => {
            l.t("Yeni ağa uygun ayar aranıyor, birkaç dakika sürebilir.", "Looking for a setup that fits this network. It may take a few minutes.")
        }
        Power::Off => l.t("Engelli siteleri açmak için düğmeye bas.", "Press the button to open blocked sites."),
        Power::Starting | Power::Stopping => l.t("Birkaç saniye sürer.", "This takes a few seconds."),
        Power::On if app.model.any(SiteState::Dns) => {
            if app.settings.dns {
                l.t("Bazı sitelerin adresi hâlâ yanlış geliyor. Tarayıcını yeniden aç.", "Some sites still get a wrong address. Restart your browser.")
            } else {
                l.t("Bazı sitelere yanlış adres veriliyor. Ayarlardan şifreli DNS'i aç.", "Some sites get a wrong address. Turn on encrypted DNS in Settings.")
            }
        }
        Power::On if app.model.any(SiteState::Blocked) => l.t("Bazı siteler açılmadı. Başka bir ayar dene.", "Some sites did not open. Try another setup."),
        Power::On => l.t("Siteler açık. Pencereyi kapatabilirsin.", "Sites are open. You can close the window."),
    };
    let top = |ui: &mut Ui| {
        ui.add_space(6.0);
        app.power_dial(ui);
        ui.label(RichText::new(state).size(26.0).color(if app.model.power == Power::Off { pal().text } else { color }));
        muted(ui, hint);
        ui.add_space(12.0);
    };
    motion::appear(ui, |ui| ui.vertical_centered(top));
    update_notice(app, ui, l);
    if app.model.reachable == Some(false) {
        notice(
            ui,
            Icon::Warning,
            pal().warn,
            l.t(
                "Servis, siteleri açan yetkili kısımdır. Uygulama kurulunca kendiliğinden çalışır.",
                "The service is the privileged part that opens sites. It runs by itself once the app is installed.",
            ),
        );
        if cfg!(target_os = "linux") {
            ui.vertical_centered(|ui| {
                if pill(ui, Kind::Filled, None, l.t("Eksikleri göster ve kur", "See what is missing and install"), 0.0).clicked() {
                    app.page = Page::System;
                }
            });
        }
    }
    // Neden sorulduysa yaniti asagidaki kartta
    for f in app.model.conflicts.iter().filter(|f| f.kind == diagnose::Kind::Dns && app.model.why.is_none()) {
        notice(ui, Icon::Warning, pal().warn, &f.text(l));
    }
    if let Some(e) = &app.model.error {
        problem(ui, l, "error", &names::error(e, l));
    } else if let Some(log) = &app.model.crashed {
        problem(ui, l, "crash", &format!("{}\n{log}", l.t("Motor kendiliğinden kapandı.", "The engine stopped by itself.")));
    } else if app.model.reverted {
        let text = l
            .t("Son ayar interneti kestiği için geri alındı. Başka bir yöntem dene.", "The last setup cut the internet, so it was undone. Try another method.");
        notice(ui, Icon::Warning, pal().warn, text);
    }

    if ui.available_width() >= 560.0 {
        ui.spacing_mut().item_spacing.x = 12.0;
        ui.columns(2, |c| {
            home_sites(app, &mut c[0], l);
            home_method(app, &mut c[1], l);
        });
    } else {
        home_sites(app, ui, l);
        home_method(app, ui, l);
    }
    why(app, ui, l);
}

/// "Neden acilmiyor?": tek neden, varsa tek dugmelik cozum. Sorun yokken gorunmez.
fn why(app: &mut App, ui: &mut Ui, l: Lang) {
    let m = &app.model;
    let blocked = m.power == Power::On && (m.any(SiteState::Blocked) || m.any(SiteState::Dns));
    let dead = m.conflicts.iter().any(|f| f.kind == diagnose::Kind::Dns);
    let trouble = blocked || dead || m.error.is_some() || m.crashed.is_some() || m.reachable == Some(false) || m.why.is_some();
    if !trouble || m.finding() || m.adapting || m.reachable.is_none() {
        return;
    }
    let (found, looking) = match &m.why {
        Some(Why::Found(c)) => (Some(c.clone()), false),
        Some(Why::Looking) => (None, true),
        None => (None, false),
    };
    let fix = m.fix_offered();
    let stop_error = m.stop_error.clone();
    let free = !m.busy();
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Neden açılmıyor?", "Why won't it open?")).size(15.0));
        match &found {
            Some(c) => {
                let (icon, color) = if *c == Cause::Fine { (Icon::CheckCircle, pal().ok) } else { (Icon::Warning, pal().warn) };
                notice(ui, icon, color, &c.text(l));
            }
            None if looking => muted(ui, l.t("Bakılıyor, birkaç saniye sürer…", "Looking, this takes a few seconds…")),
            None => muted(ui, l.t("Bütün kontrolleri yapar, sorunu ve çözümünü söyler.", "Runs every check, then tells you the problem and how to fix it.")),
        }
        if let Some(e) = &stop_error {
            problem(ui, l, "stop", &names::root_error(e, l));
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(free, |ui| {
                if let Some(fix) = &fix {
                    if pill(ui, Kind::Filled, None, fix.label(l), 0.0).clicked() {
                        match app.model.fix(&mut app.settings) {
                            Some(Fix::Setup) => app.page = Page::System,
                            Some(Fix::Find { .. }) => app.page = Page::Strategies,
                            Some(Fix::Stop(command)) => app.model.stop_program(command, &app.settings),
                            _ => {}
                        }
                    }
                }
                let again = if found.is_some() { l.t("Yeniden bak", "Look again") } else { l.t("Nedenini bul", "Find out why") };
                let kind = if fix.is_some() { Kind::Outline } else { Kind::Filled };
                if pill(ui, kind, None, again, 0.0).clicked() {
                    app.model.explain(&app.settings);
                }
            });
        });
    });
}

/// Iki ana sayfa karti yan yanayken esit boyda dursun: baslik ve site satirlari kadar.
fn home_card_height(app: &App) -> f32 {
    35.0 + 33.0 * app.model.sites.len().max(3) as f32
}

fn home_sites(app: &mut App, ui: &mut Ui, l: Lang) {
    card(ui, |ui| {
        ui.set_min_height(home_card_height(app));
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!app.model.busy(), |ui| {
                    if icon_button(ui, Icon::Refresh, l.t("Yeniden dene", "Check again"), pal().muted).clicked() {
                        app.model.check_sites(&app.settings);
                    }
                });
                ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new(l.t("Siteler açılıyor mu?", "Do the sites open?")).size(15.0))
                });
            });
        });
        for (target, state) in &app.model.sites {
            let (icon, color, text) = match state {
                SiteState::Unknown => (Some(Icon::Globe), pal().muted, l.t("Denenmedi", "Not checked")),
                SiteState::Checking => (None, pal().warn, l.t("Deneniyor…", "Checking…")),
                SiteState::Open => (Some(Icon::CheckCircle), pal().ok, l.t("Açılıyor", "Opens")),
                SiteState::Dns => (Some(Icon::Warning), pal().warn, l.t("DNS engeli", "DNS block")),
                SiteState::Blocked => (Some(Icon::Cancel), pal().err, l.t("Açılmıyor", "Blocked")),
            };
            ui.horizontal(|ui| {
                state_icon(ui, egui::Id::unique(("site", &target.host)), icon, color);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(text).size(12.5).color(color));
                    ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(&target.name).truncate()).on_hover_text(&target.host);
                    });
                });
            });
        }
    });
}

fn home_method(app: &mut App, ui: &mut Ui, l: Lang) {
    card(ui, |ui| {
        ui.set_min_height(home_card_height(app));
        let s = app.settings.strategy();
        muted(ui, l.t("Kullanılan ayar", "Current setup"));
        ui.label(RichText::new(names::strategy(s, l)).size(17.0));
        muted(ui, names::description(s, l));
        ui.add_space(4.0);
        ui.add_enabled_ui(app.model.can_toggle() && !app.model.busy(), |ui| {
            if pill(ui, Kind::Tonal, Some(Icon::Search), l.t("Bana uygun ayarı bul", "Find what works for me"), 0.0).clicked() {
                app.page = Page::Strategies;
                app.model.find(&app.settings, false);
            }
        });
    });
}

fn sites(app: &mut App, ui: &mut Ui, l: Lang) {
    app.model.load_lists(false);
    heading(ui, l.t("Siteler", "Sites"), l.t("Hangi sitelerin engelden geçirileceğini seç.", "Choose which sites get unblocked."));
    card(ui, |ui| {
        segmented(
            ui,
            "mode",
            &mut app.settings.list_mode,
            &[(ListMode::Only, l.t("Yalnız bu siteler", "Only these sites")), (ListMode::Except, l.t("Bunlar hariç hepsi", "All except these"))],
        );
        muted(
            ui,
            match app.settings.list_mode {
                ListMode::Only => {
                    l.t("Whitelist, önerilen. Listede olmayan sitelere hiç dokunulmaz.", "Whitelist, recommended. Sites not on the list are left alone.")
                }
                ListMode::Except => l.t(
                    "Blacklist. Bütün sitelere uygulanır. Bozulan bir site olursa buraya ekle.",
                    "Blacklist. Applies to every site. If one breaks, add it here.",
                ),
            },
        );
        if app.model.open_link(&app.new_site, &mut app.settings) {
            app.new_site.clear();
        }
        let parsed = parse_domain(&app.new_site);
        let list = match app.settings.list_mode {
            ListMode::Only => &mut app.settings.sites,
            ListMode::Except => &mut app.settings.except,
        };
        let already = parsed.as_ref().is_some_and(|d| list.contains(d));
        let mut add = false;
        ui.horizontal(|ui| {
            let w = ui.available_width() - 108.0;
            let r = text_field(ui, &mut app.new_site, l.t("Site adresi ya da liste bağlantısı", "Site address or list link"), w);
            add = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_enabled_ui(parsed.is_some() && !already, |ui| add |= pill(ui, Kind::Filled, Some(Icon::Add), l.t("Ekle", "Add"), 92.0).clicked());
        });
        if already {
            muted(ui, l.t("Bu site zaten listede.", "This site is already on the list."));
        } else if !app.new_site.trim().is_empty() && parsed.is_none() {
            ui.label(RichText::new(l.t("Geçerli bir site adresi yaz.", "Enter a valid site address.")).size(12.5).color(pal().warn));
        }
        if let (true, Some(d), false) = (add, parsed, already) {
            list.insert(0, d);
            app.new_site.clear();
        }
    });
    arrived(app, ui, l);
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Hazır gruplar", "Ready-made groups")).size(15.0));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for list in app.model.apps(&app.settings) {
                let on = list.missing(&app.settings).is_empty();
                let (kind, icon) = if on { (Kind::Filled, Icon::Check) } else { (Kind::Tonal, Icon::Add) };
                if pill(ui, kind, Some(icon), list.name.get(l), 0.0).clicked() {
                    app.model.toggle_app(&list, &mut app.settings);
                }
            }
        });
    });
    community_lists(app, ui, l);
    problem_site(app, ui, l);
    if apps::supported() {
        app_choice(app, ui, l);
    }
    let mode = app.settings.list_mode;
    let list = app.settings.list(mode).clone();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            muted(ui, count(list.len(), l));
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                if !list.is_empty()
                    && pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Liste bağlantısı", "List link"), 0.0)
                        .on_hover_text(l.t("Bu listeyi birine vermek için bağlantısını kopyalar.", "Copies a link to give this list to someone."))
                        .clicked()
                {
                    ui.ctx().copy_text(lists::link(mode, "", &list));
                }
            });
        });
        if list.is_empty() {
            ui.label(l.t("Liste boş.", "The list is empty."));
        }
        let mut remove = None;
        for (i, d) in list.iter().enumerate() {
            if i > 0 {
                divider(ui);
            }
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    if icon_button(ui, Icon::Delete, &format!("{}: {d}", l.t("Sil", "Remove")), pal().muted).clicked() {
                        remove = Some(i);
                    }
                    ui.with_layout(Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.label(RichText::new(Icon::Globe.text()).font(icon_font(18.0)).color(pal().muted));
                        ui.add(egui::Label::new(d).truncate());
                    });
                });
            });
        }
        if let Some(site) = remove.map(|i| list[i].clone()) {
            app.settings.remove_site(&site);
        }
    });
}

fn count(n: usize, l: Lang) -> String {
    format!("{n} {}", l.t("site", if n == 1 { "site" } else { "sites" }))
}

/// Baglantiyla gelip eklenen liste: ne geldigi gorunur, istenmezse tek dokunusla gider
fn arrived(app: &mut App, ui: &mut Ui, l: Lang) {
    let lists = app.model.arrived.clone();
    let Some(mode) = lists.first().map(|x| x.mode) else { return };
    card(ui, |ui| {
        ui.label(RichText::new(format!("{} {}", l.t("Eklendi:", "Added:"), lists::names(&lists, l))).size(15.0));
        ui.label(RichText::new(lists::effect(mode, l)).size(12.5).color(effect_color(mode)));
        if let Some(c) = app.model.change {
            muted(ui, change_text(c, l));
        }
        if let Some(note) = lists::other_mode(mode, app.settings.list_mode, l) {
            muted(ui, note);
            let go = if mode == ListMode::Only {
                l.t("Whitelist moduna geç", "Switch to whitelist mode")
            } else {
                l.t("Blacklist moduna geç", "Switch to blacklist mode")
            };
            if pill(ui, Kind::Tonal, None, go, 0.0).clicked() {
                app.settings.list_mode = mode;
            }
        }
        site_names(ui, &lists::all_sites(&lists), l);
        ui.horizontal_wrapped(|ui| {
            if pill(ui, Kind::Filled, None, l.t("Tamam", "OK"), 0.0).clicked() {
                app.model.arrived.clear();
            }
            if pill(ui, Kind::Outline, Some(Icon::Close), l.t("Kaldır", "Remove"), 0.0).clicked() {
                app.model.drop_arrived(&mut app.settings);
            }
        });
    });
}

fn effect_color(mode: ListMode) -> egui::Color32 {
    if mode == ListMode::Only {
        pal().ok
    } else {
        pal().warn
    }
}

fn site_names(ui: &mut Ui, sites: &[String], l: Lang) {
    const SHOWN: usize = 40;
    let more = sites.len().saturating_sub(SHOWN);
    let mut text = sites[..sites.len() - more].join(", ");
    if more > 0 {
        text += &format!(" +{more} {}", l.t("site daha", "more"));
    }
    ui.add(egui::Label::new(RichText::new(text).size(12.5)).wrap());
}

/// Son degisiklikte ne oldu: ortak siteler neden durdu, kullanici bilsin
fn change_text(c: Change, l: Lang) -> String {
    let mut out = vec![];
    if c.added > 0 {
        out.push(format!("{} {}", count(c.added, l), l.t("eklendi.", "added.")));
    }
    if c.removed > 0 {
        out.push(format!("{} {}", count(c.removed, l), l.t("silindi.", "removed.")));
    }
    if c.shared > 0 {
        out.push(format!(
            "{} {}",
            count(c.shared, l),
            l.t("kaldı: başka listende de var ya da önceden sendeydi.", "kept: also in another list, or yours from before.")
        ));
    }
    if out.is_empty() {
        out.push(l.t("Bu siteler zaten listende.", "You already have these sites.").into());
    }
    out.join(" ")
}

/// Hazir listeler: "Ekle" kullanicininkine katar, "Kaldır" yalniz o listenin getirdiklerini siler
fn community_lists(app: &mut App, ui: &mut Ui, l: Lang) {
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Topluluk listeleri", "Community lists")).size(15.0));
        muted(ui, l.t("Kendi listene eklenir. Kaldırınca ortak siteler kalır.", "Added to your own list. Shared sites stay when you remove one."));
        if let (Some(c), None) = (app.model.change, app.model.arrived.first()) {
            ui.label(RichText::new(change_text(c, l)).size(12.5).color(pal().ok));
        }
        for (i, list) in app.model.packs(&app.settings).into_iter().enumerate() {
            if i > 0 {
                divider(ui);
            }
            let on = app.settings.has_list(&list);
            let new = list.missing(&app.settings).len();
            let about = list.about.get(l);
            let about = if about.is_empty() { count(list.sites.len(), l) } else { format!("{} · {about}", count(list.sites.len(), l)) };
            setting(ui, list.name.get(l), &about, 210.0, |ui| {
                if on && !app.model.arrived.contains(&list) && pill(ui, Kind::Tonal, Some(Icon::Close), l.t("Kaldır", "Remove"), 0.0).clicked() {
                    app.model.drop_list(&list, &mut app.settings);
                }
                if new > 0 && pill(ui, Kind::Filled, Some(Icon::Add), &format!("{} ({new})", l.t("Ekle", "Add")), 0.0).clicked() {
                    app.model.add_list(&list, &mut app.settings);
                }
                if !on && new == 0 {
                    muted(ui, l.t("Zaten listende", "Already on your list"));
                }
                if icon_button(ui, Icon::Copy, &format!("{}: {}", l.t("Bağlantıyı kopyala", "Copy link"), list.name.get(l)), pal().muted).clicked() {
                    ui.ctx().copy_text(list.link());
                }
            });
            // Oteki moda eklenmis: burada neden etkisiz oldugu gorunsun
            if list.mode != app.settings.list_mode {
                ui.label(RichText::new(lists::effect(list.mode, l)).size(12.5).color(effect_color(list.mode)));
            }
            egui::CollapsingHeader::new(RichText::new(l.t("Siteleri gör", "Show the sites")).size(12.5).color(pal().muted))
                .id_salt(("community", &list.id))
                .show(ui, |ui| site_names(ui, &list.sites, l));
        }
        match app.model.lists {
            Lists::Ready(_) => {}
            Lists::Unasked | Lists::Loading => muted(ui, l.t("Yükleniyor…", "Loading…")),
            Lists::Failed => {
                muted(ui, l.t("Listelere ulaşılamadı.", "The lists could not be loaded."));
                if pill(ui, Kind::Tonal, None, l.t("Yeniden dene", "Try again"), 0.0).clicked() {
                    app.model.load_lists(true);
                }
            }
        }
        if pill(ui, Kind::Tonal, None, l.t("Topluluğa göz at", "Browse the community"), 0.0).clicked() {
            app.page = Page::Community;
        }
    });
}

/// Bir sitenin acilmadigini ya da bozuldugunu tek dokunusla bildirme; bildirilenler incelenip topluluk listelerine girer
fn problem_site(app: &mut App, ui: &mut Ui, l: Lang) {
    if !app.model.share_open {
        return;
    }
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Sorunlu bir site mi var?", "Trouble with a site?")).size(15.0));
        muted(
            ui,
            l.t(
                "Bildir, topluluk listelerine ekleyelim. Sitenin adı, uygulama sürümü, sistemin, ülken ve sağlayıcının adı kaydedilir; IP adresin kaydedilmez.",
                "Report it so we can add it to the community lists. The site's name, app version, your system, country and provider are saved; your IP address is not.",
            ),
        );
        let width = ui.available_width();
        if text_field(ui, &mut app.problem_site, l.t("Site adresi, örn. example.com", "Site address, e.g. example.com"), width).changed()
            && app.model.problem != Share::Sending
        {
            app.model.problem = Share::Ask;
        }
        let site = parse_domain(&app.problem_site);
        ui.add_enabled_ui(site.is_some() && !matches!(app.model.problem, Share::Sending | Share::Sent), |ui| {
            ui.horizontal_wrapped(|ui| {
                for (text, kind) in
                    [(l.t("Açılmıyor", "Won't open"), Problem::Blocked), (l.t("Unhush açıkken bozuluyor", "Breaks with Unhush on"), Problem::Broken)]
                {
                    if let (true, Some(site)) = (pill(ui, Kind::Tonal, None, text, 0.0).clicked(), &site) {
                        app.model.report_problem(site, kind);
                    }
                }
            });
        });
        match app.model.problem {
            Share::Ask => {}
            Share::Sending => muted(ui, l.t("Gönderiliyor…", "Sending…")),
            Share::Sent => muted(ui, l.t("Gönderildi, teşekkürler!", "Sent, thank you!")),
            Share::Failed => {
                ui.label(RichText::new(l.t("Gönderilemedi. Biraz sonra yeniden dene.", "Could not be sent. Try again later.")).size(12.5).color(pal().err));
            }
        }
    });
}

/// Hangi uygulamalara dokunulacagi
fn app_choice(app: &mut App, ui: &mut Ui, l: Lang) {
    const SHOWN: usize = 8;
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Uygulamalar", "Apps")).size(15.0));
        segmented(
            ui,
            "app-mode",
            &mut app.settings.app_mode,
            &[
                (AppMode::All, l.t("Hepsi", "All apps")),
                (AppMode::Only, l.t("Yalnız bu uygulamalar", "Only these apps")),
                (AppMode::Except, l.t("Bu uygulamalar hariç", "All except these apps")),
            ],
        );
        let mode = app.settings.app_mode;
        muted(
            ui,
            match mode {
                AppMode::All => l.t("Hangi uygulamadan girdiğin fark etmez.", "It does not matter which app you use."),
                _ if app.settings.apps.is_empty() => l.t("Uygulama seçene kadar hepsine uygulanır.", "Applies to every app until you pick one."),
                AppMode::Only => l.t("Diğer uygulamalara hiç dokunulmaz.", "Other apps are left alone."),
                AppMode::Except => l.t("Bozulan ya da takılan bir uygulama olursa buraya ekle.", "Add an app here if it breaks or lags."),
            },
        );
        if mode == AppMode::All {
            return;
        }
        let known = app.apps.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let asked = ui.scope_id().with("asked");
        if known.is_none() && !ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(asked, false), true)) {
            app.load_apps(ui.ctx());
        }
        let known = known.unwrap_or_default();
        let picked = &mut app.settings.apps;
        let mut drop = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for a in apps::picked(&known, picked) {
                if pill(ui, Kind::Filled, Some(Icon::Close), &a.name, 0.0).on_hover_text(l.t("Çıkar", "Remove")).clicked() {
                    drop = Some(a);
                }
            }
        });
        if let Some(a) = drop {
            a.drop_from(picked);
        }
        let hint = if cfg!(windows) {
            l.t("Açık programlarda ara ya da yaz: discord.exe", "Search open programs, or type: discord.exe")
        } else {
            l.t("Uygulama ara, örn. Discord", "Search apps, e.g. Discord")
        };
        let width = ui.available_width();
        let enter = text_field(ui, &mut app.new_app, hint, width).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let word = app.new_app.trim().to_lowercase();
        let mut add = if enter { apps::resolve(&known, &word).ok() } else { None };
        let free = known.iter().filter(|a| !picked.iter().any(|p| a.is(p)));
        let found: Vec<_> = free.filter(|a| a.name.to_lowercase().contains(&word) || a.id.to_lowercase().contains(&word)).collect();
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            for a in found.iter().take(SHOWN) {
                if pill(ui, Kind::Tonal, Some(Icon::Add), &a.name, 0.0).on_hover_text(&a.id).clicked() {
                    add = Some((*a).clone());
                }
            }
        });
        if found.len() > SHOWN {
            muted(ui, format!("{} {}", found.len() - SHOWN, l.t("uygulama daha var, adını yaz.", "more, type a name to find them.")));
        }
        if let Some(a) = add {
            a.pick(picked);
            app.new_app.clear();
        }
        let note = if cfg!(windows) {
            l.t("Program listede yoksa önce onu aç.", "If a program is missing, open it first.")
        } else {
            l.t("Uygulamayı menüden aç; terminalden açılanlar tanınmaz.", "Open the app from your menu; apps started in a terminal are not recognized.")
        };
        muted(ui, note);
        if cfg!(windows) && pill(ui, Kind::Tonal, Some(Icon::Refresh), l.t("Listeyi yenile", "Refresh the list"), 0.0).clicked() {
            app.load_apps(ui.ctx());
        }
    });
}

fn strategies(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(
        ui,
        l.t("Stratejiler", "Strategies"),
        l.t("Her internet sağlayıcısında farklı bir yöntem işe yarar.", "Different methods work on different internet providers."),
    );
    let mut deep = app.model.finder.as_ref().is_some_and(|f| f.deep);
    card(ui, |ui| {
        let (title, desc, progress) = match &app.model.finder {
            Some(f) if f.outcome.is_none() => {
                let (i, n) = (f.results.len(), f.total());
                (
                    format!("{} {}/{n}", l.t("Deneniyor", "Trying"), (i + 1).min(n)),
                    if app.model.cancelling() { l.t("Durduruluyor…", "Stopping…").to_owned() } else { names::strategy(f.current(), l) },
                    Some(i as f32 / n as f32),
                )
            }
            Some(Finder { outcome: Some(o), deep, .. }) => {
                let (title, desc) = names::outcome(*o, *deep, l);
                let found = format!("{}: {}", l.t("Seçilen", "Selected"), names::strategy(app.settings.strategy(), l));
                (title.to_owned(), if desc.is_empty() { found } else { desc.to_owned() }, None)
            }
            _ => (
                l.t("Bana uygun ayarı bul", "Find what works for me").to_owned(),
                l.t("Yöntemleri senin sitelerinle dener, en iyisini seçer.", "Tries each method on your sites and picks the best one.").to_owned(),
                None,
            ),
        };
        let finding = progress.is_some();
        setting(ui, &title, &desc, 170.0, |ui| {
            if finding {
                if pill(ui, Kind::Tonal, Some(Icon::Close), l.t("Vazgeç", "Cancel"), 0.0).clicked() {
                    app.model.cancel_find();
                }
            } else {
                let again = app.model.finder.is_some();
                // Hizli liste yetmediyse sonraki adim derin aramadir
                let offer = matches!(&app.model.finder, Some(f) if !f.deep && f.outcome == Some(Outcome::NoneWorked));
                deep |= offer;
                ui.add_enabled_ui(app.model.can_toggle() && !app.model.busy(), |ui| {
                    if pill(
                        ui,
                        Kind::Filled,
                        Some(Icon::Search),
                        if offer {
                            l.t("Derin ara", "Deep search")
                        } else if again {
                            l.t("Yeniden ara", "Search again")
                        } else {
                            l.t("Aramaya başla", "Start search")
                        },
                        0.0,
                    )
                    .clicked()
                    {
                        app.model.find(&app.settings, deep);
                    }
                });
            }
        });
        if let Some(p) = progress {
            let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
            let t = ui.ctx().animate_value_with_time(egui::Id::unique("progress"), p, 0.3);
            ui.painter().rect_filled(r, PILL, pal().raised);
            ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2((r.width() * t).max(6.0), 6.0)), PILL, pal().accent);
            // Uzun suren denemede de is yurudugu belli olsun
            let glow = motion::pulse(ui, 1.6);
            ui.painter().circle_filled(
                r.left_center() + vec2((r.width() * t).max(6.0) - 3.0, 0.0),
                4.0 + 3.0 * glow,
                pal().accent.gamma_multiply(0.35 * (1.0 - glow)),
            );
        }
    });
    for f in &app.model.conflicts {
        notice(ui, Icon::Warning, pal().warn, &f.text(l));
    }
    share(app, ui, l);
    card(ui, |ui| {
        // Derin aramaninkiler yalniz secildiyse ya da denendiyse gorunur
        let finder = app.model.finder.as_ref();
        let chosen = app.settings.strategy().id;
        let extra = strategy::all()[quick().len()..].iter().filter(|s| s.id == chosen || finder.is_some_and(|f| f.result(s.id).is_some()));
        for (i, s) in extra.chain(quick()).enumerate() {
            if i > 0 {
                divider(ui);
            }
            let selected = chosen == s.id;
            let result = finder.and_then(|f| f.result(s.id));
            setting(ui, &names::strategy(s, l), names::description(s, l), 190.0, |ui| {
                ui.horizontal(|ui| {
                    if selected {
                        chip(ui, l.t("Seçili", "Selected"), pal().accent);
                    } else {
                        ui.add_enabled_ui(!app.model.finding(), |ui| {
                            if pill(ui, Kind::Outline, None, l.t("Seç", "Select"), 0.0).clicked() {
                                app.settings.strategy = s.id.into();
                            }
                        });
                    }
                    if let Some(t) = result {
                        let color = if t.opened == t.of {
                            pal().ok
                        } else if t.opened > 0 {
                            pal().warn
                        } else {
                            pal().err
                        };
                        chip(ui, &format!("{}/{} {}", t.opened, t.of, l.t("açıldı", "opened")), color);
                    }
                });
            });
        }
    });
}

fn settings(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(ui, l.t("Ayarlar", "Settings"), l.t("Değişiklikler kendiliğinden kaydedilir.", "Changes are saved automatically."));
    let s = &mut app.settings;
    card(ui, |ui| {
        let row = |ui: &mut Ui, v: &mut bool, title: &str, desc: &str| {
            setting(ui, title, desc, 50.0, |ui| toggle(ui, v, title));
        };
        let mut autostart = app.model.autostart;
        ui.add_enabled_ui(app.model.reachable == Some(true), |ui| {
            row(
                ui,
                &mut autostart,
                l.t("Bilgisayar açılınca başlat", "Start with the computer"),
                l.t("Siteler sen bir şey yapmadan açılır.", "Sites open without you doing anything."),
            );
        });
        divider(ui);
        row(
            ui,
            &mut s.ask_share,
            l.t("Arama sonucunu paylaşmayı sor", "Ask to share search results"),
            l.t("Sorulur, sen göndermeden bir şey gitmez.", "You are asked; nothing is sent until you press Send."),
        );
        if autostart != app.model.autostart {
            app.model.set_autostart(autostart);
        }
        divider(ui);
        row(
            ui,
            &mut s.adapt,
            l.t("Ağ değişince uyum sağla", "Adapt when the network changes"),
            l.t(
                "Yeni ağda siteler açılmazsa uygun ayarı kendisi bulur ve hatırlar.",
                "If sites stop opening on a new network, it finds and remembers a setup that works.",
            ),
        );
        divider(ui);
        row(
            ui,
            &mut s.dns,
            l.t("Şifreli DNS", "Encrypted DNS"),
            l.t(
                "Site adresleri Cloudflare'e şifreli sorulur; sağlayıcı yanlış adres veremez.",
                "Site addresses are asked from Cloudflare over encryption, so your provider cannot fake them.",
            ),
        );
        divider(ui);
        row(
            ui,
            &mut s.tray,
            l.t("Saatin yanındaki simge", "Tray icon"),
            l.t("Pencere kapalıyken durumu gösterir, oradan açıp kapatırsın.", "Shows the status and lets you turn it on or off while the window is closed."),
        );
        divider(ui);
        // macOS'taki motor yalniz TCP tasir
        if cfg!(not(target_os = "macos")) {
            row(
                ui,
                &mut s.voice,
                l.t("Discord sesli sohbet ve yayın", "Discord voice and streams"),
                l.t("Ses ve yayın bağlantılarını da açar.", "Unblocks voice and stream connections too."),
            );
            divider(ui);
        }
        let desc = l.t("PS5, Xbox ve TV siteleri bu bilgisayar üzerinden açar.", "PS5, Xbox and TVs open sites through this computer.");
        setting(ui, l.t("Konsol ve TV", "Console and TV"), desc, 130.0, |ui| {
            if pill(ui, Kind::Tonal, None, l.t("Ayarla", "Set up"), 0.0).clicked() {
                app.page = Page::Console;
            }
            if app.model.console {
                ui.label(RichText::new(l.t("Açık", "On")).size(12.5).color(pal().ok));
            }
        });
        divider(ui);
        setting(ui, l.t("Dil", "Language"), "", 200.0, |ui| segmented(ui, "lang", &mut s.lang, &[(Lang::Tr, "Türkçe"), (Lang::En, "English")]));
    });
    exchange(app, ui, l);
}

fn appearance(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(ui, l.t("Görünüm", "Appearance"), l.t("Uygulamanın rengini seç.", "Choose the app's color."));
    let s = &mut app.settings;
    let current = s.palette();
    const GAP: f32 = 8.0;
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Hazır renkler", "Ready-made colors")).size(15.0));
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let (cols, w) = columns_for(ui, 150.0, 4, GAP);
        for row in MonetPaletteKind::ALL.chunks(cols) {
            ui.horizontal(|ui| {
                for kind in row {
                    if swatch(ui, w, Some(kind.swatch_color()), kind.display_name(l), "", current == *kind).clicked() {
                        s.set_palette(*kind);
                    }
                }
            });
        }
    });

    const PICK: &str = "theme_wallpaper_pick";
    if let Some(picked) = file_pick::take(PICK) {
        s.theme_wallpaper = picked.to_string_lossy().into_owned();
        system_color::set_picked(&s.theme_wallpaper);
        s.set_palette(MonetPaletteKind::Wallpaper);
    }
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Kendiliğinden değişen", "Changes by itself")).size(15.0));
        let picture = std::path::Path::new(&s.theme_wallpaper).file_name().map(|n| format!("{} {}", l.t("Resim:", "Picture:"), n.to_string_lossy()));
        let missing = l.t("Bu bilgisayarda henüz bulunamadı.", "Not found on this computer yet.");
        let (wall, accent) = (system_color::wallpaper(), system_color::accent());
        let wall_note = match &picture {
            Some(p) => p.as_str(),
            None if wall.is_some() => l.t("Duvar kâğıdının ana rengini izler.", "Follows the main color of your wallpaper."),
            None => missing,
        };
        let accent_note = if accent.is_some() { l.t("Sistemde seçtiğin rengi izler.", "Follows the color set in your system.") } else { missing };
        ui.spacing_mut().item_spacing = vec2(GAP, GAP);
        let (cols, w) = columns_for(ui, 240.0, 2, GAP);
        let options = [(MonetPaletteKind::Wallpaper, wall, wall_note), (MonetPaletteKind::System, accent, accent_note)];
        for row in options.chunks(cols) {
            ui.horizontal_top(|ui| {
                for (kind, color, note) in row {
                    if swatch(ui, w, *color, kind.display_name(l), note, current == *kind).clicked() {
                        s.set_palette(*kind);
                    }
                }
            });
        }
        // Duvar kagidi bulunamiyorsa yerine resim secilebilir
        if picture.is_some() || wall.is_none() {
            ui.horizontal_wrapped(|ui| {
                if pill(ui, Kind::Tonal, None, l.t("Resim seç…", "Choose picture…"), 0.0).clicked() {
                    file_pick::open(ui.ctx(), PICK, move || {
                        rfd::FileDialog::new()
                            .set_title(l.t("Duvar kâğıdını seç", "Choose your wallpaper"))
                            .add_filter(l.t("Resimler", "Images"), &["png", "PNG", "jpg", "JPG", "jpeg", "JPEG", "webp", "WEBP", "bmp", "BMP"])
                            .pick_file()
                    });
                }
                if picture.is_some() && pill(ui, Kind::Outline, None, l.t("Kendiliğinden bul", "Find automatically"), 0.0).clicked() {
                    s.theme_wallpaper.clear();
                    system_color::set_picked("");
                }
            });
        }
    });

    card(ui, |ui| custom_color(ui, s, l));
    card(ui, |ui| {
        let title = l.t("Animasyonlar", "Animations");
        setting(ui, title, l.t("Kapatınca geçişler sade olur.", "Turn off for plain transitions."), 60.0, |ui| toggle(ui, &mut s.motion, title));
    });
}

/// Renk secici ve kod kutusu; ikisi de degisince kendi rengine gecer.
fn custom_color(ui: &mut Ui, s: &mut Settings, l: Lang) {
    let selected = s.palette() == MonetPaletteKind::Custom;
    let current = parse_hex(&s.theme_custom_color).unwrap_or(MonetPaletteKind::Custom.swatch_color());
    // Yazilan, gecerli bir renk olana kadar oldugu gibi durur
    let text_id = egui::Id::unique("custom_theme_hex");
    let mut text: String = ui.data(|d| d.get_temp(text_id)).unwrap_or_else(|| to_hex(current));
    let desc = l.t("Bir renk seç ya da kodunu yaz, örn. #4C9BFF.", "Pick a color or type its code, e.g. #4C9BFF.");
    setting(ui, MonetPaletteKind::Custom.display_name(l), desc, 250.0, |ui| {
        ui.horizontal(|ui| {
            let mut color = current;
            ui.spacing_mut().interact_size = vec2(36.0, 32.0);
            let button = egui::color_picker::color_edit_button_srgba(ui, &mut color, egui::color_picker::Alpha::Opaque);
            let typed = text_field(ui, &mut text, "#4C9BFF", 100.0);
            let valid = parse_hex(&text);
            if valid.is_none() {
                ui.painter().rect_stroke(typed.rect, 12, egui::Stroke::new(1.0, pal().err), egui::StrokeKind::Outside);
            }
            if selected {
                chip(ui, l.t("Seçili", "Selected"), pal().accent);
            } else if pill(ui, Kind::Outline, None, l.t("Kullan", "Use"), 0.0).clicked() {
                s.set_palette(MonetPaletteKind::Custom);
            }
            if button.changed() {
                text = to_hex(color);
                s.theme_custom_color = text.clone();
                s.set_palette(MonetPaletteKind::Custom);
            } else if let (true, Some(c)) = (typed.changed(), valid) {
                s.theme_custom_color = to_hex(c);
                s.set_palette(MonetPaletteKind::Custom);
            } else if !typed.has_focus() && !typed.changed() {
                text = to_hex(current); // yarim birakildi: kullanilan rengi goster
            }
        });
    });
    ui.data_mut(|d| d.insert_temp(text_id, text));
}

fn advanced(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(
        ui,
        l.t("Gelişmiş", "Advanced"),
        l.t("Ne yaptığını biliyorsan değiştir. Bozulursa sıfırlayabilirsin.", "Change these only if you know what they do. You can always reset."),
    );
    let s = &mut app.settings;
    card(ui, |ui| {
        let current = s.strategy();
        setting(ui, l.t("Motor parametreleri", "Engine parameters"), &names::strategy(current, l), 120.0, |ui| {
            if pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Kopyala", "Copy"), 0.0).clicked() {
                ui.ctx().copy_text(current.params.to_owned());
            }
        });
        egui::Frame::new().fill(pal().bg).corner_radius(12).inner_margin(12).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add(egui::Label::new(RichText::new(current.params).monospace().size(11.5).color(pal().muted)).wrap().selectable(true));
        });
    });
    card(ui, |ui| {
        let bad = l.t("Örnek: 443 ya da 50000-50100", "Example: 443 or 50000-50100");
        for (v, title, desc) in [
            (
                &mut s.tcp_ports,
                l.t("TCP portları", "TCP ports"),
                l.t("Web siteleri 443 kullanır. Discord'unkiler kendiliğinden eklenir.", "Websites use 443. Discord's are added by themselves."),
            ),
            (&mut s.udp_ports, l.t("UDP portları", "UDP ports"), l.t("Discord sesli sohbet için.", "For Discord voice chat.")),
        ] {
            let ok = valid_ports(v);
            setting(ui, title, if ok { desc } else { bad }, 180.0, |ui| {
                let r = text_field(ui, v, "443", 170.0);
                if !ok {
                    ui.painter().rect_stroke(r.rect, 12, egui::Stroke::new(1.0, pal().err), egui::StrokeKind::Outside);
                }
            });
            divider(ui);
        }
        setting(
            ui,
            l.t("Bekleme süresi", "Timeout"),
            l.t("Bir sitenin yanıtı en çok bu kadar beklenir.", "How long to wait for a site to answer."),
            200.0,
            |ui| {
                segmented(ui, "timeout", &mut s.timeout, &[(3, l.t("3 sn", "3 s")), (5, l.t("5 sn", "5 s")), (10, l.t("10 sn", "10 s"))]);
            },
        );
    });
    card(ui, |ui| {
        if cfg!(target_os = "linux") {
            let desc = l.t("Eksikleri gösterir, servisi kurar ya da kaldırır.", "Shows what is missing; installs or removes the service.");
            setting(ui, l.t("Sistem kontrolü", "System check"), desc, 130.0, |ui| {
                if pill(ui, Kind::Tonal, None, l.t("Aç", "Open"), 0.0).clicked() {
                    app.page = Page::System;
                }
            });
            divider(ui);
        }
        setting(
            ui,
            l.t("Sorun raporu", "Problem report"),
            l.t("Yardım isterken paylaş. IP adresin ve site listen içinde yok.", "Share it when asking for help. It has no IP address or site list."),
            130.0,
            |ui| {
                if pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Kopyala", "Copy"), 0.0).clicked() {
                    ui.ctx().copy_text(problem_report(s, &app.model));
                }
            },
        );
        divider(ui);
        setting(
            ui,
            l.t("Sorun bildir", "Report a problem"),
            l.t(
                "Raporla dolu GitHub sayfası açılır. Okuyup kendin gönderirsin, herkes görebilir.",
                "Opens a GitHub page filled with the report. You read it and send it yourself; anyone can see it.",
            ),
            130.0,
            |ui| {
                if pill(ui, Kind::Tonal, None, l.t("GitHub'da aç", "Open GitHub"), 0.0).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(issue_url(&problem_report(s, &app.model), l)));
                }
            },
        );
        divider(ui);
        setting(
            ui,
            l.t("Ayarları sıfırla", "Reset settings"),
            l.t("Site listeni de ilk haline döndürür.", "Also restores the original site list."),
            130.0,
            |ui| {
                if pill(ui, Kind::Outline, Some(Icon::Refresh), l.t("Sıfırla", "Reset"), 0.0).clicked() {
                    *s = Settings { lang: s.lang, ..Settings::default() };
                }
            },
        );
    });
}

fn about(app: &mut App, ui: &mut Ui, l: Lang) {
    heading(ui, l.t("Hakkında", "About"), l.t("Engelli siteleri açan ücretsiz bir uygulama.", "A free app that opens blocked sites."));
    card(ui, |ui| {
        setting(ui, l.t("Sürüm", "Version"), "", 160.0, |ui| ui.label(RichText::new(unhush_core::VERSION).color(pal().muted)));
        divider(ui);
        setting(
            ui,
            l.t("Motor", "Engine"),
            l.t("bol-van'ın resmî sürümü, MIT lisanslı.", "The official release by bol-van, MIT licensed."),
            160.0,
            |ui| ui.label(RichText::new(unhush_core::engine_version()).color(pal().muted)),
        );
        divider(ui);
        ui.hyperlink_to("github.com/bol-van/zapret2", "https://github.com/bol-van/zapret2");
    });
    update_notice(app, ui, l);
}

fn update_notice(app: &App, ui: &mut Ui, l: Lang) {
    if let Some(v) = app.update.get() {
        card(ui, |ui| {
            let title = format!("{} {v}", l.t("Yeni sürüm var:", "New version available:"));
            let state = update::download_state();
            let text = match &state {
                Download::Loading(n) => format!("{} %{n}", l.t("İndiriliyor…", "Downloading…")),
                Download::Ready(_) => l.t("İndi. Kurulum başlayınca Unhush kapanır.", "Downloaded. Unhush closes when the installer starts.").into(),
                Download::Failed => l.t("İndirilemedi. Yeniden dene ya da sayfadan indir.", "The download failed. Try again, or use the download page.").into(),
                Download::Idle if update::FILE.is_some() => l.t("İndirilir ve kurulum başlar.", "Downloads it and starts the installer.").into(),
                Download::Idle => l.t("İndirme sayfası tarayıcıda açılır.", "Opens the download page in your browser.").to_owned(),
            };
            let ctx = ui.ctx().clone();
            setting(ui, &title, &text, 120.0, |ui| {
                let label = if matches!(state, Download::Ready(_)) { l.t("Kur", "Install") } else { l.t("İndir", "Download") };
                ui.add_enabled_ui(!matches!(state, Download::Loading(_)), |ui| {
                    if pill(ui, Kind::Filled, None, label, 0.0).clicked() {
                        match &state {
                            Download::Ready(file) => crate::app::open_installer(file),
                            _ if update::FILE.is_some() => update::download(move || {
                                if let Download::Ready(file) = update::download_state() {
                                    crate::app::open_installer(&file);
                                }
                                ctx.request_repaint();
                            }),
                            _ => ctx.open_url(egui::OpenUrl::new_tab(update::page())),
                        }
                    }
                });
            });
            if state == Download::Failed && pill(ui, Kind::Outline, None, l.t("İndirme sayfası", "Download page"), 0.0).clicked() {
                ui.ctx().open_url(egui::OpenUrl::new_tab(update::page()));
            }
        });
    }
}

/// Arama bitince: sonucu bize yollamak ister misin
fn share(app: &mut App, ui: &mut Ui, l: Lang) {
    if !app.model.asks_share(&app.settings) {
        return;
    }
    card(ui, |ui| match app.model.share {
        Share::Sent => muted(ui, l.t("Gönderildi, teşekkürler!", "Sent, thank you!")),
        now => {
            let title = l.t("Sonucu paylaşmak ister misin?", "Share the result?");
            let text = l.t(
                "Aynı sağlayıcıyı kullananlara yardım eder. Sağlayıcının adı ve ülken de kaydedilir; IP adresin ve kendi eklediğin siteler kaydedilmez.",
                "It helps others on your provider. Your provider's name and country are saved too; your IP address and the sites you added yourself are not.",
            );
            ui.label(RichText::new(title).size(15.0));
            muted(ui, text);
            if now == Share::Failed {
                ui.label(RichText::new(l.t("Gönderilemedi. Biraz sonra yeniden dene.", "Could not be sent. Try again later.")).size(12.5).color(pal().err));
            }
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(now != Share::Sending, |ui| {
                    let label = if now == Share::Sending { l.t("Gönderiliyor…", "Sending…") } else { l.t("Gönder", "Send") };
                    if pill(ui, Kind::Filled, None, label, 0.0).clicked() {
                        app.model.send_share(&app.settings);
                    }
                    if pill(ui, Kind::Outline, None, l.t("Bir daha sorma", "Don't ask again"), 0.0).clicked() {
                        app.settings.ask_share = false;
                        app.model.share = Share::Ask;
                    }
                });
            });
            details(ui, l, "share", &share_report(&app.settings, &app.model));
        }
    });
}

/// Calisan ayari baskasina vermek ya da baskasininkini almak
fn exchange(app: &mut App, ui: &mut Ui, l: Lang) {
    const OPEN: &str = "settings_open";
    const SAVE: &str = "settings_save";
    if let Some(path) = file_pick::take(OPEN) {
        // Ayar dosyasi kucuktur: yanlislikla secilen koca dosya okunmaz
        let small = std::fs::metadata(&path).is_ok_and(|m| m.len() < 300_000);
        app.code = small.then(|| std::fs::read_to_string(&path).ok()).flatten().unwrap_or_else(|| "?".into());
    }
    if let Some(path) = file_pick::take(SAVE) {
        app.save_error = std::fs::write(path, transfer::export(&app.settings)).err().map(|e| e.to_string());
    }
    card(ui, |ui| {
        ui.label(RichText::new(l.t("Ayarları aktar", "Move settings")).size(15.0));
        muted(
            ui,
            l.t(
                "Çalışan ayarını arkadaşına ya da başka cihazına ver. Yöntem ve site listen gider; tema ve uygulama seçimi gitmez.",
                "Give your working setup to a friend or another device. It has your method and site list, not your theme or picked apps.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            if pill(ui, Kind::Tonal, Some(Icon::Copy), l.t("Kodu kopyala", "Copy code"), 0.0).clicked() {
                ui.ctx().copy_text(transfer::export(&app.settings));
            }
            if pill(ui, Kind::Tonal, None, l.t("Dosyaya kaydet…", "Save to file…"), 0.0).clicked() {
                file_pick::open(ui.ctx(), SAVE, || rfd::FileDialog::new().set_file_name(transfer::FILE).save_file());
            }
            if pill(ui, Kind::Tonal, None, l.t("Dosyadan al…", "Open file…"), 0.0).clicked() {
                file_pick::open(ui.ctx(), OPEN, || rfd::FileDialog::new().add_filter("Unhush", &["txt"]).pick_file());
            }
        });
        let width = ui.available_width();
        text_field(ui, &mut app.code, l.t("Sana verilen kodu buraya yapıştır", "Paste a code you were given"), width);
        if app.code.trim().is_empty() {
            return;
        }
        let Some(new) = transfer::import(&app.code, &app.settings) else {
            ui.label(RichText::new(l.t("Bu geçerli bir ayar kodu değil.", "This is not a valid settings code.")).size(12.5).color(pal().err));
            return;
        };
        let list = if new.list_mode == ListMode::Only { &new.sites } else { &new.except };
        let method = if transfer::same_method(&app.code, &app.settings) {
            names::strategy(new.strategy(), l)
        } else {
            l.t("bu cihazda yok, seninki kalır", "not on this device, yours stays").into()
        };
        muted(ui, format!("{}: {method}, {} {}", l.t("Yöntem", "Method"), list.len(), l.t("site", "sites")));
        if pill(ui, Kind::Filled, None, l.t("Bu ayarı kullan", "Use this setup"), 0.0)
            .on_hover_text(l.t("Şimdiki site listenin yerine geçer.", "Replaces your current site list."))
            .clicked()
        {
            app.settings = new;
            app.code.clear();
        }
    });
}
