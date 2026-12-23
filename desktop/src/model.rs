//! Durum makinesi `core`dadir; burasi yalniz ayarlarin renk kismini ekler.
use crate::theme::{MonetPaletteKind, MonetTheme};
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
        MonetTheme::with_custom(self.palette(), &self.theme_custom_color)
    }
}
