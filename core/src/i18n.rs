use serde::{Deserialize, Serialize};

/// Metinler kullanildiklari yerde iki dilde birden yazilir: `l.t("Türkçe", "English")`.
/// Boylece bir dilde eksik kalan metin derlenmez.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Tr,
    En,
}

impl Lang {
    pub fn t(self, tr: &'static str, en: &'static str) -> &'static str {
        match self {
            Lang::Tr => tr,
            Lang::En => en,
        }
    }

    /// Ilk acilista sistem dili; Turkce degilse Ingilizce.
    pub fn system() -> Self {
        match sys_locale::get_locale() {
            Some(tag) if tag.to_lowercase().starts_with("tr") => Lang::Tr,
            _ => Lang::En,
        }
    }
}
