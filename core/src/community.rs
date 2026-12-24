//! Topluluk listeleri: hazir listeler sunucudan gelir (server/share/lists.json), herkes kendi listesini baglantiyla verebilir.
//! Baglantidaki siteler "#"den sonradir: tarayici onlari sunucuya yollamaz. Liste yalniz site adi tasir, yontem ya da ayar tasimaz.
use crate::{
    config::{parse_domain, ListMode},
    i18n::Lang,
    settings::Settings,
    share::HOST,
};
use serde::Deserialize;

/// Bir listede en cok bu kadar site
const MAX_SITES: usize = 2000;
const MAX_LISTS: usize = 50;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Text {
    tr: String,
    en: String,
}

impl Text {
    pub fn get(&self, l: Lang) -> &str {
        if l == Lang::Tr {
            &self.tr
        } else {
            &self.en
        }
    }

    /// Disaridan gelen yazi: kisa ve tek satir
    fn clean(&mut self) {
        for s in [&mut self.tr, &mut self.en] {
            *s = s.chars().filter(|c| !c.is_control()).take(120).collect();
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct List {
    #[serde(default)]
    pub name: Text,
    #[serde(default)]
    pub about: Text,
    /// Siteler hangi listeye gider
    pub mode: ListMode,
    pub sites: Vec<String>,
}

/// Son eklenen; geri alinabilir
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    pub mode: ListMode,
    pub sites: Vec<String>,
}

fn target(settings: &mut Settings, mode: ListMode) -> &mut Vec<String> {
    match mode {
        ListMode::Only => &mut settings.sites,
        ListMode::Except => &mut settings.except,
    }
}

impl List {
    /// Kullanicida olmayanlar
    pub fn missing(&self, settings: &Settings) -> Vec<String> {
        let have = if self.mode == ListMode::Only { &settings.sites } else { &settings.except };
        self.sites.iter().filter(|s| !have.contains(s)).cloned().collect()
    }

    /// Kullanicinin listesine katar; oradakilere dokunmaz.
    pub fn add(&self, settings: &mut Settings) -> Added {
        let sites = self.missing(settings);
        target(settings, self.mode).splice(0..0, sites.iter().cloned());
        Added { mode: self.mode, sites }
    }

    pub fn link(&self) -> String {
        link(self.mode, &self.sites)
    }
}

impl Added {
    pub fn undo(&self, settings: &mut Settings) {
        target(settings, self.mode).retain(|s| !self.sites.contains(s));
    }
}

/// Yalniz gecerli ve yalin yazilmis alan adlari, birer kez
fn clean<'a>(sites: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    sites.filter(|s| parse_domain(s).as_deref() == Some(s)).filter(|s| seen.insert(*s)).take(MAX_SITES).map(String::from).collect()
}

/// Sunucudan gelene guvenilmez: bozuk site ve bos liste atilir. None: yanit anlasilmadi.
pub fn parse(body: &[u8]) -> Option<Vec<List>> {
    let mut lists: Vec<List> = serde_json::from_slice(body).ok()?;
    for l in &mut lists {
        l.name.clean();
        l.about.clean();
        l.sites = clean(l.sites.iter().map(String::as_str));
    }
    lists.retain(|l| !l.sites.is_empty() && !l.name.tr.is_empty());
    lists.truncate(MAX_LISTS);
    Some(lists)
}

/// Listeyi baskasina verecek baglanti
pub fn link(mode: ListMode, sites: &[String]) -> String {
    let mode = if mode == ListMode::Only { "only" } else { "except" };
    format!("https://{HOST}/l#{mode},{}", sites.join(","))
}

/// `text` icindeki liste baglantisi; cevresinde baska yazi olabilir.
pub fn from_link(text: &str) -> Option<List> {
    let rest = text.split_once(&format!("{HOST}/l#"))?.1;
    let mut parts = rest.split(char::is_whitespace).next()?.split(',');
    let mode = match parts.next()? {
        "only" => ListMode::Only,
        "except" => ListMode::Except,
        _ => return None,
    };
    let sites = clean(parts);
    (!sites.is_empty()).then(|| List { name: Text::default(), about: Text::default(), mode, sites })
}

/// Kullanicinin bildirdigi sorun
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Problem {
    /// Unhush acikken de acilmiyor
    Blocked,
    /// Unhush acikken bozuluyor
    Broken,
}

/// Sunucuya giden metnin tamami
pub fn problem_report(site: &str, problem: Problem) -> String {
    let kind = if problem == Problem::Blocked { "blocked" } else { "broken" };
    let os = format!("{} {}", std::env::consts::OS, std::env::consts::ARCH);
    serde_json::json!({ "app": crate::VERSION, "os": os, "site": site, "kind": kind }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_published_lists_are_good() {
        let raw = include_bytes!("../../server/share/lists.json");
        let all: Vec<List> = serde_json::from_slice(raw).unwrap();
        assert_eq!(parse(raw).unwrap(), all, "yayindaki listede temizlenecek bir sey olmamali");
    }

    #[test]
    fn adding_keeps_the_own_list_and_can_be_undone() {
        let mut s = Settings { sites: vec!["mine.com".into(), "x.com".into()], ..Settings::default() };
        let before = s.sites.clone();
        let list = from_link(&format!("al kanka {} iste", link(ListMode::Only, &["x.com".into(), "new.com".into()]))).unwrap();
        assert_eq!(list.missing(&s), ["new.com"]);
        let added = list.add(&mut s);
        assert_eq!(s.sites, ["new.com", "mine.com", "x.com"]);
        assert!(list.missing(&s).is_empty());
        added.undo(&mut s);
        assert_eq!(s.sites, before, "onceden olan x.com kalir");

        let except = from_link(&link(ListMode::Except, &["bank.com".into()])).unwrap();
        except.add(&mut s);
        assert_eq!((s.sites, s.except), (before, vec!["bank.com".to_owned()]));
    }

    #[test]
    fn harmful_lists_are_cleaned_or_refused() {
        let at = |x: &str| from_link(&format!("https://{HOST}/l#{x}"));
        assert_eq!(at("only,a.com,--exec=x,a.com,B.com,1.2.3.4,../x").unwrap().sites, ["a.com"]);
        assert!(at("only").is_none() && at("only,<b>").is_none() && at("method,a.com").is_none() && from_link("https://a.com/l#only,a.com").is_none());
        assert!(parse(b"<html>").is_none());
        let got = parse(
            r#"[{"name":{"tr":"A\nB","en":"C"},"mode":"Only","sites":["a.com","x\ny.com"]},{"name":{"tr":"bos","en":""},"mode":"Only","sites":["-"]}]"#
                .as_bytes(),
        )
        .unwrap();
        assert_eq!((got.len(), got[0].name.get(Lang::Tr), got[0].sites.as_slice()), (1, "AB", &["a.com".to_owned()][..]));
        let many: Vec<String> = (0..5000).map(|i| format!("s{i}.com")).collect();
        assert_eq!(from_link(&link(ListMode::Only, &many)).unwrap().sites.len(), MAX_SITES);
    }
}
