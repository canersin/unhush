//! Renkler Lapse'tan (github: Lapse, GPL-3.0-only) alindi: hazir paletler, kendi rengin, masaustunu izleme.
//! Bilesenler `pal()` ile o an secili renkleri okur.
pub mod colors;
pub mod custom_color;
pub mod system_color;

pub use colors::{MonetPaletteKind, MonetTheme};

use std::cell::Cell;

use eframe::egui::{self, Color32, CornerRadius, FontFamily, FontId, Stroke};

/// Uygulamanin kullandigi renkler; MonetTheme'in alt kumesi.
#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub card: Color32,
    pub raised: Color32,
    pub line: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub accent_dim: Color32,
    pub ok: Color32,
    pub err: Color32,
    pub on_err: Color32,
    pub warn: Color32,
}

impl From<&MonetTheme> for Pal {
    fn from(t: &MonetTheme) -> Self {
        Self {
            bg: t.background,
            card: t.surface_container,
            raised: t.surface_container_high,
            line: t.surface_container_highest,
            text: t.on_surface,
            muted: t.on_surface_variant,
            accent: t.primary,
            on_accent: t.on_primary,
            accent_dim: t.primary_container,
            ok: t.success,
            err: t.error,
            on_err: t.on_error,
            warn: t.warning,
        }
    }
}

thread_local! {
    // Arayuz tek iste calisir; renkleri her islevden gecirmek yerine burada durur.
    static CURRENT: Cell<Pal> = Cell::new((&MonetTheme::from_kind(MonetPaletteKind::Midnight)).into());
}

pub fn pal() -> Pal {
    CURRENT.get()
}

pub const CARD_RADIUS: CornerRadius = CornerRadius::same(16);
pub const PILL: CornerRadius = CornerRadius::same(255);
pub const ANIM: f32 = 0.16;

/// Material Symbols (Apache 2.0). Yeni simge icin tools/subset_icons.py ile assets/icons.ttf yenilenir.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Icon {
    Home = 0xe9b2,
    Globe = 0xe80b,
    Tune = 0xe429,
    Settings = 0xe8b8,
    Info = 0xe88e,
    Power = 0xf8c7,
    Play = 0xe037,
    Stop = 0xe047,
    CheckCircle = 0xf0be,
    Cancel = 0xe888,
    Search = 0xef7a,
    Shield = 0xe9e0,
    Bolt = 0xea0b,
    Refresh = 0xe5d5,
    Add = 0xe145,
    Close = 0xe5cd,
    Warning = 0xf083,
    Feedback = 0xe87f,
    Copy = 0xe14d,
    Delete = 0xe92e,
    Send = 0xe163,
    Check = 0xe668,
    Code = 0xe86f,
    Palette = 0xe40a,
}

impl Icon {
    pub fn text(self) -> String {
        char::from_u32(self as u32).unwrap_or(' ').to_string()
    }
}

pub fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

pub fn font(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t)
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("icons".into(), egui::FontData::from_static(include_bytes!("../../assets/icons.ttf")).into());
    let mut family = vec!["icons".to_owned()];
    family.extend(fonts.families[&FontFamily::Proportional].clone());
    fonts.families.insert(FontFamily::Name("icons".into()), family);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.scroll = egui::style::ScrollStyle::solid();
        s.spacing.scroll.bar_width = 6.0;
        s.spacing.scroll.floating = true;
        s.text_styles.insert(egui::TextStyle::Body, font(13.5));
        s.text_styles.insert(egui::TextStyle::Button, font(13.5));
        s.interaction.selectable_labels = false;
    });
}

/// Secilen renkleri bilesenlere ve egui'nin kendi denetimlerine uygular.
pub fn apply(ctx: &egui::Context, theme: &MonetTheme) {
    let c = Pal::from(theme);
    CURRENT.set(c);
    ctx.all_styles_mut(|s| {
        let v = &mut s.visuals;
        *v = egui::Visuals::dark();
        v.override_text_color = Some(c.text);
        v.panel_fill = c.bg;
        v.window_fill = c.card;
        v.window_stroke = Stroke::new(1.0, c.line);
        v.window_corner_radius = CornerRadius::same(20);
        v.extreme_bg_color = c.bg;
        v.selection.bg_fill = c.accent.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0, c.accent);
        v.hyperlink_color = c.accent;
        for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.corner_radius = CornerRadius::same(12);
            w.bg_stroke = Stroke::new(1.0, c.line);
            w.expansion = 0.0;
        }
    });
}
