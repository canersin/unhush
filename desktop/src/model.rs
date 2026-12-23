//! Durum makinesi `core`dadir; burasi yalniz ayarlarin renk kismini ekler.
use crate::theme::{system_color, MonetPaletteKind, MonetTheme};
use eframe::egui;
pub use unhush_core::model::*;

/// Ayarlarin renk kismi; komut satiri bunlari kullanmaz.
pub trait Look {
    fn palette(&self) -> MonetPaletteKind;
    fn set_palette(&mut self, kind: MonetPaletteKind);
    fn theme(&self) -> MonetTheme;
}

impl Look for Settings {
    fn palette(&self) -> MonetPaletteKind {
        MonetPaletteKind::from_config_name(&self.theme_palette)
    }

    fn set_palette(&mut self, kind: MonetPaletteKind) {
        self.theme_palette = format!("{kind:?}");
    }

    fn theme(&self) -> MonetTheme {
        match self.palette() {
            kind @ (MonetPaletteKind::Wallpaper | MonetPaletteKind::System) => MonetTheme { kind, ..MonetTheme::from_seed(swatch(kind)) },
            kind => MonetTheme::with_custom(kind, &self.theme_custom_color),
        }
    }
}

/// Paletin ornek rengi; masaustunu izleyenlerde o an bulunan renk
fn swatch(kind: MonetPaletteKind) -> egui::Color32 {
    let found = match kind {
        MonetPaletteKind::Wallpaper => system_color::wallpaper(),
        MonetPaletteKind::System => system_color::accent(),
        _ => None,
    };
    found.unwrap_or(kind.swatch_color())
}
