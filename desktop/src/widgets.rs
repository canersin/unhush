use crate::{
    motion::{self, FAST, MEDIUM},
    theme::*,
};
use eframe::egui::{self, accesskit::Role, vec2, Align, Align2, Color32, Layout, Margin, Rect, Response, RichText, Sense, Stroke, StrokeKind, Ui, WidgetInfo};

pub fn heading(ui: &mut Ui, title: &str, subtitle: &str) {
    motion::appear(ui, |ui| {
        ui.label(RichText::new(title).size(24.0));
        ui.add(egui::Label::new(RichText::new(subtitle).color(pal().muted)).wrap());
    });
    ui.add_space(8.0);
}

pub fn muted(ui: &mut Ui, text: impl Into<String>) {
    ui.add(egui::Label::new(RichText::new(text).size(12.5).color(pal().muted)).wrap());
}

pub fn card_frame() -> egui::Frame {
    egui::Frame::new().fill(pal().card).stroke(Stroke::new(1.0, pal().line)).corner_radius(CARD_RADIUS).inner_margin(Margin::same(16))
}

/// Tam genislikte kart; sayfa acilirken sirasi gelince kayarak gelir.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    motion::appear(ui, |ui| {
        card_frame()
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                add(ui)
            })
            .inner
    })
}

fn hover(ui: &Ui, r: &Response) -> f32 {
    motion::fade(ui, r.id.with("hover"), ui.is_enabled() && (r.hovered() || r.has_focus()), FAST)
}

/// Basilinca hafifce cokup birakinca yaylanir.
pub fn pressed(ui: &Ui, r: &Response, depth: f32) -> Rect {
    r.rect.shrink(depth * motion::spring(ui.ctx(), r.id.with("press"), if r.is_pointer_button_down_on() { 1.0 } else { 0.0 }, 0.45))
}

pub fn focus_ring(ui: &Ui, r: &Response, radius: egui::CornerRadius) {
    if r.has_focus() {
        ui.painter().rect_stroke(r.rect.expand(2.0), radius, Stroke::new(1.5, pal().accent), StrokeKind::Outside);
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Filled,
    Tonal,
    Outline,
    Danger,
}

/// Hap dugme. `min_width` 0 ise yazisi kadar yer kaplar; yer yetmezse yazi "…" ile kisalir.
pub fn pill(ui: &mut Ui, kind: Kind, icon: Option<Icon>, text: &str, min_width: f32) -> Response {
    let (bg, fg, over) = match kind {
        Kind::Filled => (pal().accent, pal().on_accent, Color32::WHITE),
        Kind::Tonal => (pal().raised, pal().text, pal().accent_dim),
        Kind::Outline => (Color32::TRANSPARENT, pal().text, pal().raised),
        Kind::Danger => (pal().err, pal().on_err, Color32::WHITE),
    };
    let icon_w = if icon.is_some() { 24.0 } else { 0.0 };
    let max = ui.available_width().max(48.0);
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font(13.5), Color32::PLACEHOLDER);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max - icon_w - 32.0);
    let galley = ui.fonts_mut(|f| f.layout_job(job));
    let inner = galley.size().x + icon_w;
    let (rect, resp) = ui.allocate_exact_size(vec2((inner + 32.0).max(min_width).min(max), 36.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), text));
    let h = hover(ui, &resp);
    let strength = if matches!(kind, Kind::Filled | Kind::Danger) { 0.25 } else { 1.0 };
    let mut fill = if kind == Kind::Outline { over.gamma_multiply(h) } else { mix(bg, over, h * strength) };
    // egui pasif denetimi zaten soluklastirir; dolu dugmede yazi okunur kalsin diye zemin de sadelesir
    let fg = if ui.is_enabled() { fg } else { pal().text };
    if !ui.is_enabled() {
        fill = pal().raised;
    }
    let body = pressed(ui, &resp, 2.0);
    let p = ui.painter();
    p.rect_filled(body, PILL, fill);
    if matches!(kind, Kind::Outline | Kind::Tonal) {
        p.rect_stroke(body, PILL, Stroke::new(1.0, pal().line), StrokeKind::Inside);
    }
    let x = rect.center().x - inner / 2.0;
    if let Some(i) = icon {
        p.text(egui::pos2(x + 8.0, rect.center().y), Align2::CENTER_CENTER, i.text(), icon_font(18.0), fg);
    }
    p.galley(egui::pos2(x + icon_w, rect.center().y - galley.size().y / 2.0), galley, fg);
    focus_ring(ui, &resp, PILL);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Yalniz simgeli yuvarlak dugme; `label` ipucu ve ekran okuyucu icindir.
pub fn icon_button(ui: &mut Ui, icon: Icon, label: &str, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), label));
    let h = hover(ui, &resp);
    ui.painter().rect_filled(pressed(ui, &resp, 3.0), PILL, pal().raised.gamma_multiply(h));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon.text(), icon_font(18.0), color);
    focus_ring(ui, &resp, PILL);
    resp.on_hover_text(label).on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Durum etiketi: renkli nokta ve kisa yazi.
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font(11.5), color);
    let (rect, resp) = ui.allocate_exact_size(vec2(galley.size().x + 30.0, 24.0), Sense::hover());
    resp.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let p = ui.painter();
    p.rect_filled(rect, PILL, color.gamma_multiply(0.12));
    p.rect_stroke(rect, PILL, Stroke::new(1.0, color.gamma_multiply(0.45)), StrokeKind::Inside);
    p.circle_filled(egui::pos2(rect.left() + 12.0, rect.center().y), 3.0, color);
    p.galley(egui::pos2(rect.left() + 20.0, rect.center().y - galley.size().y / 2.0), galley, color);
    resp
}

/// Durum simgesi: degisince yaylanarak gelir. `None` donen halkadir (is suruyor).
pub fn state_icon(ui: &mut Ui, id: egui::Id, icon: Option<Icon>, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(19.0, 19.0), Sense::hover());
    let scale = motion::pop(ui.ctx(), id, icon.map_or(0, |i| i as u32));
    let Some(icon) = icon else { return arc(ui, rect.center(), 6.5, 2.0, color, spin(ui), 0.3) };
    let galley = ui.painter().layout_no_wrap(icon.text(), icon_font(19.0), color);
    let mut shape = egui::Shape::galley(rect.center() - galley.size() / 2.0, galley, color);
    shape.transform(egui::emath::TSTransform::new(rect.center().to_vec2() * (1.0 - scale), scale));
    ui.painter().add(shape);
}

/// Donen halkanin acisi (0..1 tur)
pub fn spin(ui: &Ui) -> f32 {
    ui.ctx().request_repaint();
    (ui.input(|i| i.time) * 0.8).fract() as f32
}

/// Halka parcasi; aci ve uzunluk tur cinsinden, tepeden baslar.
pub fn arc(ui: &Ui, center: egui::Pos2, radius: f32, width: f32, color: Color32, from: f32, len: f32) {
    let n = (len * 72.0).ceil().max(2.0) as usize;
    let at = |i: usize| center + radius * egui::Vec2::angled((from + len * i as f32 / n as f32 - 0.25) * std::f32::consts::TAU);
    ui.painter().add(egui::Shape::line((0..=n).map(at).collect(), Stroke::new(width, color)));
}

pub fn toggle(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let (rect, mut resp) = ui.allocate_exact_size(vec2(46.0, 26.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    resp.widget_info(|| WidgetInfo::selected(Role::Switch, ui.is_enabled(), *on, label));
    let t = motion::fade(ui, resp.id.with("on"), *on, MEDIUM);
    let x = egui::lerp(rect.left() + 13.0..=rect.right() - 13.0, motion::spring(ui.ctx(), resp.id.with("x"), f32::from(u8::from(*on)), 0.6).clamp(-0.1, 1.1));
    let h = hover(ui, &resp);
    let p = ui.painter();
    p.rect_filled(rect, PILL, mix(pal().bg, pal().accent, t));
    p.rect_stroke(rect, PILL, Stroke::new(1.0, mix(pal().muted, pal().accent, t)), StrokeKind::Inside);
    p.circle_filled(egui::pos2(x, rect.center().y), 16.0, pal().text.gamma_multiply(0.08 * h));
    p.circle_filled(egui::pos2(x, rect.center().y), 6.0 + h + 2.0 * t, mix(pal().muted, pal().on_accent, t));
    focus_ring(ui, &resp, PILL);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Tek secimli hap sirasi; vurgu secilene kayar. Dar yerde secenekler esit daralir, sigmazsa alt satira gecer.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, id: &str, value: &mut T, options: &[(T, &str)]) -> bool {
    let widest = options.iter().map(|(_, l)| ui.painter().layout_no_wrap((*l).to_owned(), font(13.0), pal().text).size().x).fold(0.0, f32::max) + 28.0;
    let room = ui.available_width() - 8.0;
    let cols = ((room / widest).floor() as usize).clamp(1, options.len());
    let cell = if cols < options.len() { room / cols as f32 } else { widest };
    let rows = options.len().div_ceil(cols);
    let (rect, _) = ui.allocate_exact_size(vec2(cell * cols as f32 + 8.0, 28.0 * rows as f32 + 8.0), Sense::hover());
    let radius = egui::CornerRadius::same(18);
    ui.painter().rect_filled(rect, radius, pal().bg);
    ui.painter().rect_stroke(rect, radius, Stroke::new(1.0, pal().line), StrokeKind::Inside);
    let base = ui.scope_id().with(id);
    let at = |i: usize| rect.min + vec2(4.0 + (i % cols) as f32 * cell, 4.0 + (i / cols) as f32 * 28.0);
    if let Some(i) = options.iter().position(|(v, _)| v == value) {
        let highlight = motion::slide(ui.ctx(), base.with("highlight"), Rect::from_min_size(at(i), vec2(cell, 28.0)), rect.shrink(2.0));
        ui.painter().rect_filled(highlight, PILL, pal().accent);
    }
    let mut changed = false;
    for (i, (v, label)) in options.iter().enumerate() {
        let r = Rect::from_min_size(at(i), vec2(cell, 28.0));
        let resp = ui.interact(r, base.with(i), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
        if resp.clicked() && v != value {
            *value = *v;
            changed = true;
        }
        let sel = v == value;
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, sel, *label));
        let t = motion::fade(ui, resp.id.with("sel"), sel, MEDIUM);
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *label, font(13.0), mix(mix(pal().muted, pal().text, hover(ui, &resp)), pal().on_accent, t));
        focus_ring(ui, &resp, PILL);
    }
    changed
}

/// Ayar satiri: solda baslik ve aciklama, sagda denetim. Dar pencerede denetim alta iner.
pub fn setting<R>(ui: &mut Ui, title: &str, desc: &str, control_width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let texts = |ui: &mut Ui| {
        ui.spacing_mut().item_spacing.y = 3.0;
        ui.add(egui::Label::new(title).wrap());
        if !desc.is_empty() {
            muted(ui, desc);
        }
    };
    let w = ui.available_width();
    if w < control_width + 200.0 && control_width > 60.0 {
        ui.vertical(texts);
        return add(ui);
    }
    if desc.is_empty() {
        // Once denetim yerlesir ki baslik onun yuksekligine gore ortalansin
        return ui
            .horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let r = add(ui);
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.label(title));
                    r
                })
                .inner
            })
            .inner;
    }
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(w - control_width - 16.0);
            texts(ui);
        });
        ui.with_layout(Layout::right_to_left(Align::Center), add).inner
    })
    .inner
}

pub fn divider(ui: &mut Ui) {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, pal().line);
    ui.add_space(4.0);
}

pub fn text_field(ui: &mut Ui, value: &mut String, hint: &str, width: f32) -> Response {
    let r = ui.add(egui::TextEdit::singleline(value).hint_text(RichText::new(hint).color(pal().muted)).desired_width(width).margin(Margin::symmetric(12, 9)));
    // Telefonda ekran klavyesi acilinca pencere kisalir: yazilan alan gorunur kalsin
    let height = ui.ctx().content_rect().height();
    let before = ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(r.id.with("height"), height), height));
    if r.has_focus() && height < before {
        r.scroll_to_me(Some(egui::Align::Center));
    }
    r
}

/// Renkli kenarli bilgi kutusu.
pub fn notice(ui: &mut Ui, icon: Icon, color: Color32, text: &str) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.08))
        .stroke(Stroke::new(1.0, color.gamma_multiply(0.4)))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(icon.text()).font(icon_font(18.0)).color(color));
                ui.vertical(|ui| ui.add(egui::Label::new(RichText::new(text).size(12.5)).wrap()));
            });
        });
}

/// Renk secenegi: renk noktasi, ad ve istenirse aciklama. `color` yoksa bos halka cizer.
pub fn swatch(ui: &mut Ui, width: f32, color: Option<Color32>, title: &str, note: &str, selected: bool) -> Response {
    let text_w = (width - if selected { 68.0 } else { 50.0 }).max(20.0);
    let layout = |ui: &Ui, text: &str, size: f32, color: Color32, rows: usize| {
        let mut job = egui::text::LayoutJob::simple(text.to_owned(), font(size), color, text_w);
        job.wrap.max_rows = rows;
        ui.fonts_mut(|f| f.layout_job(job))
    };
    let name = layout(ui, title, 13.0, pal().text, 1);
    let note = (!note.is_empty()).then(|| layout(ui, note, 12.0, pal().muted, 4));
    let text_h = name.size().y + note.as_ref().map_or(0.0, |n| n.size().y + 2.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, text_h + 24.0), Sense::click());
    resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, title));
    let h = hover(ui, &resp);
    let t = motion::fade(ui, resp.id.with("s"), selected, MEDIUM);
    let p = ui.painter();
    p.rect_filled(rect, 12, mix(pal().raised.gamma_multiply(0.5 + 0.5 * h), pal().accent_dim, t * 0.7));
    p.rect_stroke(rect, 12, Stroke::new(1.0 + 0.5 * t, mix(pal().line, pal().accent, t)), StrokeKind::Inside);
    let dot = egui::pos2(rect.left() + 21.0, rect.center().y);
    match color {
        Some(c) => p.circle(dot, 9.0 + h, c, Stroke::new(1.0, Color32::from_black_alpha(80))),
        None => p.circle_stroke(dot, 8.0, Stroke::new(1.5, pal().muted)),
    };
    let top = rect.center().y - text_h / 2.0;
    let name_h = name.size().y;
    let elided = name.elided;
    p.galley(egui::pos2(rect.left() + 40.0, top), name, pal().text);
    if let Some(n) = note {
        p.galley(egui::pos2(rect.left() + 40.0, top + name_h + 2.0), n, pal().muted);
    }
    if selected {
        p.text(egui::pos2(rect.right() - 18.0, rect.center().y), Align2::CENTER_CENTER, Icon::Check.text(), icon_font(18.0), pal().accent);
    }
    focus_ring(ui, &resp, egui::CornerRadius::same(12));
    let resp = if elided { resp.on_hover_text(title) } else { resp };
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Esit genislikte sutunlar: (sutun sayisi, sutun genisligi).
pub fn columns_for(ui: &Ui, min: f32, max_cols: usize, gap: f32) -> (usize, f32) {
    let w = ui.available_width();
    let n = (((w + gap) / (min + gap)).floor() as usize).clamp(1, max_cols);
    (n, (w - gap * (n - 1) as f32) / n as f32)
}
