//! Topluluk: hazir listeler logolariyla, cok secmeli. Sitedekinin aynisi, tarayici acmadan.
use crate::{
    app::{App, Page},
    i18n::Lang,
    model::{ListMode, Lists},
    motion,
    theme::*,
    widgets::*,
};
use eframe::egui::{self, vec2, Align2, Color32, Rect, RichText, Role, Sense, Stroke, StrokeKind, Ui, WidgetInfo};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc, Mutex,
    },
};
use unhush_core::{
    community::{List, Served},
    share,
};

#[derive(Default)]
pub struct Community {
    /// Kullanicilarinkiler mi gosteriliyor
    theirs: bool,
    /// Yalniz gelistiricinin bu liste icin onerdikleri
    advice: Option<ListMode>,
    search: String,
    picked: HashSet<String>,
    /// Arka planda inen resimler; sonra `drawn`a gecer
    came: Arc<Mutex<Vec<(String, egui::ColorImage)>>>,
    drawn: HashMap<String, egui::TextureHandle>,
    asked: HashSet<String>,
}

/// Bir resim en cok bu kadar genis; buyugu bizim degildir
const LOGO_MAX: u32 = 256;

impl Community {
    /// Gelen resmi cizilecekler arasina koyar
    pub fn picture(&self, path: &str, png: &[u8]) {
        if let Some(image) = decode(png) {
            self.came.lock().unwrap_or_else(|e| e.into_inner()).push((path.into(), image));
        }
    }

    fn load(&mut self, ctx: &egui::Context, shelves: &[Vec<List>]) {
        for (path, image) in self.came.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            let options = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..Default::default() };
            self.drawn.insert(path.clone(), ctx.load_texture(path, image, options));
        }
        let new: Vec<String> = shelves.iter().flatten().map(|x| x.show.logo.clone()).filter(|p| !p.is_empty() && self.asked.insert(p.clone())).collect();
        if new.is_empty() {
            return;
        }
        let (new, next) = (Arc::new(new), Arc::new(AtomicUsize::new(0)));
        for _ in 0..6 {
            let (new, next, came, ctx) = (new.clone(), next.clone(), self.came.clone(), ctx.clone());
            std::thread::spawn(move || {
                while let Some(path) = new.get(next.fetch_add(1, Ordering::Relaxed)) {
                    if let Some(image) = share::logo(path).and_then(|b| decode(&b)) {
                        came.lock().unwrap_or_else(|e| e.into_inner()).push((path.clone(), image));
                        ctx.request_repaint();
                    }
                }
            });
        }
    }
}

fn decode(png: &[u8]) -> Option<egui::ColorImage> {
    let mut reader = image::ImageReader::with_format(std::io::Cursor::new(png), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(LOGO_MAX), Some(LOGO_MAX));
    reader.limits(limits);
    let image = reader.decode().ok()?.into_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], &image))
}

fn found(list: &List, words: &str) -> bool {
    let all = format!("{} {} {} {}", list.name.get(Lang::Tr), list.name.get(Lang::En), list.show.by, list.sites.join(" ")).to_lowercase();
    words.split_whitespace().all(|w| all.contains(w))
}

/// Hangi ulkenin listeleri gorunsun. Secilene kadar bulundugu ulke; VPN onu yanlis gosterebilir.
fn country(ui: &mut Ui, served: &Served, choice: &mut Option<String>, l: Lang) {
    let places = served.places(l);
    if places.is_empty() {
        return;
    }
    let (now, title) = (served.place(choice).map(str::to_owned), l.t("Ülke", "Country"));
    setting(ui, title, l.t("Başka ülkelere özel listeler gizlenir.", "Lists made for other countries are hidden."), 190.0, |ui| {
        let shown = egui::ComboBox::from_id_salt("country").selected_text(served.place_name(choice, l)).width(180.0).show_ui(ui, |ui| {
            for (code, name) in places {
                let on = now.as_deref().unwrap_or_default() == code && (now.is_none() || !code.is_empty());
                if ui.selectable_label(on, name).clicked() {
                    *choice = Some(code);
                }
            }
        });
        shown.response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, title));
    });
}

pub fn show(app: &mut App, ui: &mut Ui, l: Lang) {
    app.model.load_lists(false);
    heading(ui, l.t("Topluluk", "Community"), l.t("Uygulamalarını seç, tek dokunuşla ekle.", "Pick your apps and add them with one tap."));
    let c = &mut app.community;
    let words = c.search.trim().to_lowercase();
    // Arama iki tarafa da bakar
    let all = [app.model.shelf(false, &app.settings), app.model.shelf(true, &app.settings)];
    let shown: Vec<&List> = if words.is_empty() {
        all[usize::from(c.theirs)].iter().filter(|x| c.theirs || c.advice.is_none_or(|m| x.mode == m)).collect()
    } else {
        all.iter().flatten().filter(|x| found(x, &words)).collect()
    };
    // Testlerde ag yok
    c.load(ui.ctx(), if app.persist { &all } else { &[] });
    card(ui, |ui| {
        segmented(ui, "shelf", &mut c.theirs, &[(false, l.t("Resmî", "Official")), (true, l.t("Topluluk", "Community"))]);
        muted(
            ui,
            if c.theirs {
                l.t("Kullanıcıların gönderdiği, geliştiricinin onayladığı listeler.", "Sent by users, approved by the developer.")
            } else {
                l.t("Unhush geliştiricisinin hazırladıkları.", "Made by the developer of Unhush.")
            },
        );
        if !c.theirs && words.is_empty() {
            ui.label(RichText::new(l.t("Geliştiricinin önerisi", "The developer suggests")).size(14.0));
            let options = [
                (None, l.t("Hepsi", "All")),
                (Some(ListMode::Only), l.t("Whitelist için", "For the whitelist")),
                (Some(ListMode::Except), l.t("Blacklist için", "For the blacklist")),
            ];
            segmented(ui, "advice", &mut c.advice, &options);
            match c.advice {
                Some(ListMode::Only) => muted(
                    ui,
                    l.t(
                        "Engellenebilen siteler. Whitelist'e eklersen Unhush engellerini aşar.",
                        "Sites that get blocked. On your whitelist, Unhush unblocks them.",
                    ),
                ),
                Some(ListMode::Except) => muted(
                    ui,
                    l.t(
                        "Zaten açılan siteler. Blacklist'e eklersen Unhush onlara dokunmaz, bozulmazlar.",
                        "Sites that already open. On your blacklist, Unhush leaves them alone so they don't break.",
                    ),
                ),
                None => {}
            }
        }
        if let Some(served) = app.model.ready_lists() {
            country(ui, served, &mut app.settings.country, l);
        }
        let width = ui.available_width();
        text_field(ui, &mut c.search, l.t("Uygulama, liste ya da site ara", "Search apps, lists or sites"), width);
    });
    if c.theirs && words.is_empty() {
        card(ui, |ui| {
            let text =
                l.t("Logonu koy, sitelerini yaz, gönder. Onaylanınca burada çıkar.", "Add your logo, write your sites, send. It appears here once approved.");
            setting(ui, l.t("Senin listen de burada olsun", "Put your own list here"), text, 150.0, |ui| {
                if pill(ui, Kind::Filled, Some(Icon::Send), l.t("Liste gönder", "Submit a list"), 0.0).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(unhush_core::community::page()));
                }
            });
        });
    }
    match app.model.lists {
        Lists::Ready(_) => {}
        Lists::Unasked | Lists::Loading => muted(ui, l.t("Yükleniyor…", "Loading…")),
        Lists::Failed => {
            muted(ui, l.t("Listelere ulaşılamadı.", "The lists could not be loaded."));
            if pill(ui, Kind::Tonal, Some(Icon::Refresh), l.t("Yeniden dene", "Try again"), 0.0).clicked() {
                app.model.load_lists(true);
            }
        }
    }
    let c = &mut app.community;
    if shown.is_empty() && matches!(app.model.lists, Lists::Ready(_)) {
        muted(ui, if words.is_empty() { l.t("Burası henüz boş.", "Nothing here yet.") } else { l.t("Buna uyan bir şey yok.", "Nothing matches that.") });
    }
    let (cols, width) = columns_for(ui, 220.0, 3, 8.0);
    for row in shown.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for list in row {
                let logo = c.drawn.get(&list.show.logo);
                if tile(ui, width, list, logo, c.picked.contains(&list.id), l).clicked() && !c.picked.remove(&list.id) {
                    c.picked.insert(list.id.clone());
                }
            }
        });
    }
    let picked: Vec<List> = all.concat().into_iter().filter(|x| c.picked.contains(&x.id)).collect();
    let shift = motion::fade(ui, ui.scope_id().with("bar"), !picked.is_empty(), 0.25);
    if picked.is_empty() {
        return;
    }
    // Cubuk son kartlari kapatmasin
    ui.add_space(96.0);
    let content = ui.ctx().content_rect();
    let mut chosen = None;
    egui::Area::new(egui::Id::unique("community-bar")).anchor(Align2::CENTER_BOTTOM, vec2(0.0, -88.0 + 40.0 * (1.0 - shift))).show(ui.ctx(), |ui| {
        ui.multiply_opacity(shift);
        let shadow = egui::Shadow { offset: [0, 6], blur: 24, spread: 0, color: Color32::from_black_alpha(120) };
        egui::Frame::new().fill(pal().raised).stroke(Stroke::new(1.0, pal().line)).corner_radius(20).inner_margin(12).shadow(shadow).show(ui, |ui| {
            ui.set_max_width((content.width() - 44.0).min(620.0));
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("{} {}", picked.len(), l.t("seçildi", "selected"))).size(14.0));
                if pill(ui, Kind::Outline, None, l.t("Temizle", "Clear"), 0.0).clicked() {
                    c.picked.clear();
                }
                if pill(ui, Kind::Filled, Some(Icon::Add), l.t("Whitelist'e ekle", "Add to whitelist"), 0.0).clicked() {
                    chosen = Some(ListMode::Only);
                }
                if pill(ui, Kind::Tonal, Some(Icon::Add), l.t("Blacklist'e ekle", "Add to blacklist"), 0.0).clicked() {
                    chosen = Some(ListMode::Except);
                }
            });
        });
    });
    if let Some(mode) = chosen {
        c.picked.clear();
        app.model.arrive(picked.into_iter().map(|x| List { mode, ..x }).collect(), &mut app.settings);
        app.page = Page::Sites; // ne eklendigi orada yazar
    }
}

fn color(list: &List) -> Color32 {
    Color32::from_hex(&list.show.color).unwrap_or(pal().accent_dim)
}

fn tile(ui: &mut Ui, width: f32, list: &List, logo: Option<&egui::TextureHandle>, on: bool, l: Lang) -> egui::Response {
    let (_, resp) = ui.allocate_exact_size(vec2(width, 68.0), Sense::click());
    let name = list.name.get(l);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, ui.is_enabled(), on, name));
    let h = motion::fade(ui, resp.id.with("h"), resp.hovered() || resp.has_focus(), 0.15);
    let t = motion::fade(ui, resp.id.with("s"), on, 0.2);
    let rect = pressed(ui, &resp, 2.0).translate(vec2(0.0, -2.0 * h));
    let p = ui.painter();
    p.rect(rect, 16, mix(pal().card, pal().raised, h.max(t)), Stroke::new(1.0 + 0.5 * t, mix(pal().line, pal().accent, t)), StrokeKind::Inside);
    let badge = Rect::from_center_size(rect.left_center() + vec2(34.0, 0.0), egui::Vec2::splat(44.0 + 3.0 * h));
    let back = color(list);
    p.rect_filled(badge, 13, back);
    match logo {
        Some(t) => {
            egui::Image::new(t).corner_radius(13).paint_at(ui, badge);
        }
        None => {
            let ink = if back.intensity() > 0.6 { Color32::BLACK } else { Color32::WHITE };
            p.text(badge.center(), Align2::CENTER_CENTER, name.chars().next().unwrap_or('?').to_uppercase(), font(20.0), ink);
        }
    }
    let line = |text: &str, size: f32, color: Color32| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font(size), color, width - 108.0);
        job.wrap.max_rows = 1;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let sites = format!("{} {}", list.sites.len(), l.t("site", if list.sites.len() == 1 { "site" } else { "sites" }));
    let below = if list.show.by.is_empty() { sites } else { format!("{} · {sites}", list.show.by) };
    let left = rect.left() + 66.0;
    p.galley(egui::pos2(left, rect.center().y - 19.0), line(name, 15.0, pal().text), pal().text);
    p.galley(egui::pos2(left, rect.center().y + 2.0), line(&below, 12.0, pal().muted), pal().muted);
    let mark = rect.right_center() - vec2(24.0, 0.0);
    p.circle(mark, 11.0, mix(pal().card, pal().accent, t), Stroke::new(1.5, mix(pal().line, pal().accent, t)));
    if t > 0.0 {
        p.text(mark, Align2::CENTER_CENTER, Icon::Check.text(), icon_font(17.0 * t), pal().on_accent);
    }
    focus_ring(ui, &resp, egui::CornerRadius::same(16));
    resp.on_hover_text(list.sites.join(", ")).on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_small_png_pictures_are_drawn() {
        let png = |side| {
            let mut out = std::io::Cursor::new(vec![]);
            image::RgbaImage::new(side, side).write_to(&mut out, image::ImageFormat::Png).unwrap();
            out.into_inner()
        };
        assert_eq!(decode(&png(128)).unwrap().resolution(), [128, 128]);
        assert!(decode(&png(4000)).is_none() && decode(b"<svg/>").is_none() && decode(b"\x89PNG\r\n\x1a\n").is_none());
    }
}
