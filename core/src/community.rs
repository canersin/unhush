//! Topluluk listeleri: hazir listeler sunucudan gelir (server/share/lists.json), herkes kendi listesini baglantiyla verebilir.
//! Baglantidaki siteler "#"den sonradir: tarayici onlari sunucuya yollamaz. Liste yalniz site adi tasir, yontem ya da ayar tasimaz.
use crate::{
    config::{parse_domain, ListMode},
    i18n::Lang,
    presets::Preset,
    settings::Settings,
    share::HOST,
};
use serde::{Deserialize, Serialize};

/// Bir listede en cok bu kadar site
const MAX_SITES: usize = 2000;
const MAX_LISTS: usize = 300;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
        self.tr = line(&self.tr);
        self.en = line(&self.en);
    }
}

fn line(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(120).collect::<String>().trim().to_owned()
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct List {
    pub id: String,
    #[serde(default)]
    pub name: Text,
    #[serde(default)]
    pub about: Text,
    /// Tek uygulamanin siteleri; degilse bircok siteyi toplayan liste
    #[serde(default)]
    pub app: bool,
    /// Siteler hangi listeye gider
    pub mode: ListMode,
    pub sites: Vec<String>,
    #[serde(flatten)]
    pub show: Show,
}

/// Yalniz gorunus
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Show {
    /// Kullanicilardan gelen, gelistiricinin onayladigi liste; degilse gelistiricinin kendisininki
    #[serde(default)]
    pub community: bool,
    /// Listeyi yapanin adi
    #[serde(default)]
    pub by: String,
    /// Sunucudaki yolu; `share::logo` denetler
    #[serde(default)]
    pub logo: String,
    /// "#RRGGBB"
    #[serde(default)]
    pub color: String,
}

/// Liste ne yapar; her yerde ayni sozlerle
pub fn effect(mode: ListMode, l: Lang) -> &'static str {
    match mode {
        ListMode::Only => l.t("Whitelist: engeli açar", "Whitelist: unblocks"),
        ListMode::Except => l.t("Blacklist: dokunmaz", "Blacklist: leaves alone"),
    }
}

/// Eklenen liste oteki modunkiyse neden bir sey degismedigi
pub fn other_mode(list: ListMode, now: ListMode, l: Lang) -> Option<&'static str> {
    (list != now).then(|| match now {
        ListMode::Only => l.t(
            "Şu an whitelist modundasın: listende olmayan sitelere zaten dokunulmuyor. Bu liste blacklist moduna geçince işler.",
            "You are in whitelist mode: sites not on your list are already left alone. This list works in blacklist mode.",
        ),
        ListMode::Except => l.t(
            "Şu an blacklist modundasın: engel zaten bütün sitelerde açılıyor. Bu liste whitelist moduna geçince işler.",
            "You are in blacklist mode: every site is already unblocked. This list works in whitelist mode.",
        ),
    })
}

/// Kullanicinin actigi liste. Hangi sitenin nereden geldigi bilinir: liste kapatilinca yalniz onun getirdikleri silinir.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Taken {
    pub id: String,
    pub name: Text,
    pub mode: ListMode,
    pub sites: Vec<String>,
    /// Liste acilmadan once de kullanicida olanlar
    kept: Vec<String>,
}

/// Bir liste acilinca ya da kapatilinca ne oldu
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub added: usize,
    pub removed: usize,
    /// Baska listede ya da kullanicinin kendisinde de oldugu icin silinmeyen
    pub shared: usize,
}

impl std::iter::Sum for Change {
    fn sum<I: Iterator<Item = Self>>(all: I) -> Self {
        all.fold(Self::default(), |a, b| Self { added: a.added + b.added, removed: a.removed + b.removed, shared: a.shared + b.shared })
    }
}

/// "Discord, Roblox"
pub fn names(lists: &[List], l: Lang) -> String {
    lists.iter().map(|x| x.name.get(l)).collect::<Vec<_>>().join(", ")
}

/// Birden cok listenin siteleri, birer kez
pub fn all_sites(lists: &[List]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    lists.iter().flat_map(|x| &x.sites).filter(|s| seen.insert(s.as_str())).cloned().collect()
}

impl List {
    /// Kullanicida olmayanlar
    pub fn missing(&self, settings: &Settings) -> Vec<String> {
        let have = settings.list(self.mode);
        self.sites.iter().filter(|s| !have.contains(s)).cloned().collect()
    }

    pub fn link(&self) -> String {
        link(self.mode, &self.name.en, &self.sites)
    }
}

impl From<&Preset> for List {
    fn from(p: &Preset) -> Self {
        let name = Text { tr: p.name.into(), en: p.name.into() };
        Self {
            id: p.id(),
            name,
            about: Text::default(),
            app: true,
            mode: ListMode::Only,
            sites: p.sites.iter().map(|s| s.to_string()).collect(),
            show: Show::default(),
        }
    }
}

impl From<&Taken> for List {
    fn from(t: &Taken) -> Self {
        Self { id: t.id.clone(), name: t.name.clone(), about: Text::default(), app: false, mode: t.mode, sites: t.sites.clone(), show: Show::default() }
    }
}

impl Settings {
    pub fn list(&self, mode: ListMode) -> &Vec<String> {
        match mode {
            ListMode::Only => &self.sites,
            ListMode::Except => &self.except,
        }
    }

    pub fn list_mut(&mut self, mode: ListMode) -> &mut Vec<String> {
        match mode {
            ListMode::Only => &mut self.sites,
            ListMode::Except => &mut self.except,
        }
    }

    pub fn has_list(&self, list: &List) -> bool {
        self.lists.iter().any(|t| t.id == list.id && t.mode == list.mode)
    }

    /// Kullanicinin kendi sitesi: hicbir listeden gelmedi ya da listeden once de vardi
    fn own(&self, site: &String, mode: ListMode) -> bool {
        let mut from = self.lists.iter().filter(|t| t.mode == mode && t.sites.contains(site)).peekable();
        self.list(mode).contains(site) && (from.peek().is_none() || from.any(|t| t.kept.contains(site)))
    }

    /// Listeyi kullanicininkine katar; zaten olan site ikinci kez eklenmez. Acik liste yeniden eklenirse guncellenir.
    pub fn add_list(&mut self, list: &List) -> Change {
        let missing = list.missing(self);
        let kept = list.sites.iter().filter(|s| self.own(s, list.mode)).cloned().collect();
        self.lists.retain(|t| !(t.id == list.id && t.mode == list.mode));
        self.lists.push(Taken { id: list.id.clone(), name: list.name.clone(), mode: list.mode, sites: list.sites.clone(), kept });
        let added = missing.len();
        self.list_mut(list.mode).splice(0..0, missing);
        Change { added, ..Change::default() }
    }

    /// Yalniz bu listenin getirdiklerini siler. `own`: kullanici bu siteleri hic istemiyor, kendi ekledikleri de gitsin.
    pub fn drop_list(&mut self, list: &List, own: bool) -> Change {
        let here = |t: &Taken| t.id == list.id && t.mode == list.mode;
        let (gone, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.lists).into_iter().partition(here);
        self.lists = rest;
        let sites: Vec<String> = list.sites.iter().chain(gone.iter().flat_map(|t| &t.sites)).cloned().collect();
        if own {
            self.lists.iter_mut().filter(|t| t.mode == list.mode).for_each(|t| t.kept.retain(|s| !sites.contains(s)));
        }
        let stays = |s: &String| (!own && gone.iter().any(|t| t.kept.contains(s))) || self.lists.iter().any(|t| t.mode == list.mode && t.sites.contains(s));
        let have = self.list(list.mode);
        let (mut keep, mut change) = (vec![], Change::default());
        for s in have {
            match (sites.contains(s), stays(s)) {
                (true, false) => change.removed += 1,
                (both, _) => {
                    change.shared += usize::from(both);
                    keep.push(s.clone());
                }
            }
        }
        *self.list_mut(list.mode) = keep;
        change
    }

    /// Uygulama grubu tek dokunusla acilir, kapanir.
    pub fn toggle_app(&mut self, list: &List) -> Change {
        let list = List { mode: self.list_mode, ..list.clone() };
        if list.missing(self).is_empty() {
            self.drop_list(&list, true)
        } else {
            self.add_list(&list)
        }
    }

    /// Kullanici siteyi eliyle sildi: hangi listeden gelirse gelsin gider.
    pub fn remove_site(&mut self, site: &str) {
        let mode = self.list_mode;
        self.list_mut(mode).retain(|s| s != site);
        self.lists.iter_mut().filter(|t| t.mode == mode).for_each(|t| t.kept.retain(|s| s != site));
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
        l.show.by = line(&l.show.by);
        l.sites = clean(l.sites.iter().map(String::as_str));
    }
    lists.retain(|l| !l.sites.is_empty() && !l.name.tr.is_empty() && !l.id.is_empty() && l.id.len() <= 80);
    let mut seen = std::collections::HashSet::new();
    lists.retain(|l| seen.insert(l.id.clone()));
    lists.truncate(MAX_LISTS);
    Some(lists)
}

/// Uygulamayi acan baglantilarin basi; web sayfasindaki dugme bunu kullanir
const SCHEME: &str = "unhush:";

/// Topluluk sitesi
pub fn page() -> String {
    format!("https://{HOST}/")
}

/// Listeyi baskasina verecek baglanti: "…/l#only:Ad,a.com,b.com"
pub fn link(mode: ListMode, name: &str, sites: &[String]) -> String {
    let mode = if mode == ListMode::Only { "only" } else { "except" };
    let mut code = String::new();
    for b in name.bytes() {
        match b {
            b if b.is_ascii_alphanumeric() => code.push(b.into()),
            b => code += &format!("%{b:02X}"),
        }
    }
    let name = if code.is_empty() { code } else { format!(":{code}") };
    format!("https://{HOST}/l#{mode}{name},{}", sites.join(","))
}

fn decode(code: &str) -> String {
    let (mut out, mut rest) = (vec![], code.as_bytes());
    while let [first, tail @ ..] = rest {
        let hex = (*first == b'%').then(|| tail.get(..2).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())).flatten();
        out.push(hex.unwrap_or(*first));
        rest = if hex.is_some() { &tail[2..] } else { tail };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// `text` icindeki baglantinin listeleri, "…#only:Ad,a.com;Oteki,b.com"; cevresinde baska yazi olabilir. Bos: liste baglantisi degil.
pub fn from_link(text: &str) -> Vec<List> {
    parse_link(text).unwrap_or_default()
}

fn parse_link(text: &str) -> Option<Vec<List>> {
    let rest = text.split_once(&format!("{HOST}/l#")).or_else(|| text.split_once(SCHEME))?.1;
    let rest = rest.split(char::is_whitespace).next()?;
    let (mode, rest) = rest.split_at(rest.find([':', ','])?);
    let mode = match mode {
        "only" => ListMode::Only,
        "except" => ListMode::Except,
        _ => return None,
    };
    let one = |part: &str| {
        let (name, sites) = part.split_once(',')?;
        let sites = clean(sites.split(','));
        let mut name = Text { tr: decode(name), en: decode(name) };
        name.clean();
        if name.tr.is_empty() {
            name = Text { tr: sites.first()?.clone(), en: sites.first()?.clone() };
        }
        // Basi "link:": sunucudaki bir listenin yerine gecemez
        (!sites.is_empty()).then(|| List { id: format!("link:{}", name.en), name, about: Text::default(), app: false, mode, sites, show: Show::default() })
    };
    // Adsiz: "only,a.com"
    Some(rest.strip_prefix(':').unwrap_or(rest).split(';').take(MAX_LISTS).filter_map(one).collect())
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
        for p in crate::presets::PRESETS {
            assert!(all.iter().any(|l| l.app && l.id == p.id() && l.sites == p.sites), "{} sitede de ayni olmali", p.name);
        }
    }

    fn given(id: &str, sites: &[&str]) -> List {
        let name = Text { tr: id.into(), en: id.into() };
        List {
            id: id.into(),
            name,
            about: Text::default(),
            app: false,
            mode: ListMode::Only,
            sites: sites.iter().map(|s| s.to_string()).collect(),
            show: Show::default(),
        }
    }

    fn with(sites: &[&str]) -> Settings {
        Settings { sites: sites.iter().map(|s| s.to_string()).collect(), ..Settings::default() }
    }

    #[test]
    fn dropping_a_list_keeps_the_shared_sites() {
        let mut s = with(&["mine.com", "a.com"]);
        let (one, two) = (given("one", &["a.com", "b.com", "c.com"]), given("two", &["c.com", "d.com"]));
        assert_eq!(s.add_list(&one).added, 2, "a.com zaten vardi");
        assert_eq!(s.add_list(&two).added, 1, "c.com ilk listeden geldi");
        assert_eq!(s.sites, ["d.com", "b.com", "c.com", "mine.com", "a.com"]);
        assert_eq!(s.drop_list(&one, false), Change { added: 0, removed: 1, shared: 2 });
        assert_eq!(s.sites, ["d.com", "c.com", "mine.com", "a.com"], "a.com kullanicinin, c.com ikinci listenin");
        s.drop_list(&two, false);
        assert_eq!(s.sites, ["mine.com", "a.com"]);
        assert!(s.lists.is_empty());
    }

    #[test]
    fn an_own_site_survives_any_order() {
        let mut s = with(&["x.com"]);
        let lists = [given("one", &["x.com", "a.com"]), given("two", &["x.com", "a.com"]), given("three", &["x.com"])];
        lists.iter().for_each(|l| {
            s.add_list(l);
        });
        s.add_list(&lists[0]); // guncelleme sahipligi bozmaz
        for l in [&lists[0], &lists[2], &lists[1]] {
            s.drop_list(l, false);
        }
        assert_eq!(s.sites, ["x.com"]);
    }

    #[test]
    fn an_updated_list_brings_and_takes_its_new_sites() {
        let mut s = with(&[]);
        s.add_list(&given("one", &["a.com"]));
        let newer = given("one", &["a.com", "b.com"]);
        assert_eq!(newer.missing(&s), ["b.com"]);
        s.add_list(&newer);
        assert_eq!(s.lists.len(), 1);
        s.drop_list(&newer, false);
        assert!(s.sites.is_empty());
    }

    #[test]
    fn app_groups_follow_the_same_rule() {
        let discord = List::from(&crate::presets::PRESETS[0]);
        let mut s = with(&["mine.com"]);
        s.toggle_app(&discord);
        s.add_list(&given("country", &["discord.com", "wattpad.com"]));
        assert_eq!(s.toggle_app(&discord).shared, 1);
        assert_eq!(s.sites, ["wattpad.com", "discord.com", "mine.com"]);
        s.drop_list(&given("country", &["discord.com", "wattpad.com"]), false);
        assert_eq!(s.sites, ["mine.com"]);
        // Ilk kurulumda gelen Discord da kapatilabilir
        let mut fresh = Settings::default();
        fresh.toggle_app(&discord);
        assert!(!fresh.sites.contains(&"discord.com".to_owned()));
        // Elle silinen site, listesi kapaninca geri gelmez
        s.add_list(&given("one", &["mine.com", "a.com"]));
        s.remove_site("mine.com");
        s.drop_list(&given("one", &[]), false);
        assert!(s.sites.is_empty());
    }

    #[test]
    fn links_carry_the_name_and_the_mode() {
        let mut list = given("Türkçe, ad: %", &["a.com", "b.com"]);
        let got = from_link(&format!("al kanka {} iste", list.link())).remove(0);
        assert_eq!((got.name.clone(), got.sites, got.id.as_str()), (list.name.clone(), list.sites.clone(), "link:Türkçe, ad: %"));
        list.mode = ListMode::Except;
        let app = list.link().replace(&format!("https://{HOST}/l#"), SCHEME);
        let mut s = with(&[]);
        s.add_list(&from_link(&app)[0]);
        assert_eq!((s.sites.len(), s.except.len()), (0, 2));
        assert_eq!(from_link(&link(ListMode::Only, "", &["a.com".into()]))[0].name.get(Lang::Tr), "a.com");
        // Bir baglantida birden cok liste; bozuk olani otekileri dusurmez
        let many = from_link(&format!("{SCHEME}except:Discord,discord.com;;Bos,<b>;%C5%9Eey,a.com,discord.com"));
        assert_eq!((names(&many, Lang::Tr).as_str(), all_sites(&many).len()), ("Discord, Şey", 2));
        assert!(many.iter().all(|x| x.mode == ListMode::Except));
        for odd in ["only:%", "only:%4", "only:%ZZ", "only:%FF%FE"] {
            assert!(from_link(&format!("{SCHEME}{odd},a.com")).len() == 1);
        }
    }

    #[test]
    fn harmful_lists_are_cleaned_or_refused() {
        let at = |x: &str| from_link(&format!("https://{HOST}/l#{x}"));
        assert_eq!(at("only,a.com,--exec=x,a.com,B.com,1.2.3.4,../x")[0].sites, ["a.com"]);
        assert!(at("only").is_empty() && at("only,<b>").is_empty() && at("method,a.com").is_empty() && from_link("https://a.com/l#only,a.com").is_empty());
        assert!(parse(b"<html>").is_none());
        let got = parse(r#"[{"id":"x","name":{"tr":"A\nB","en":"C"},"mode":"Only","sites":["a.com","x\ny.com"]},{"id":"y","name":{"tr":"bos","en":""},"mode":"Only","sites":["-"]},{"id":"x","name":{"tr":"ikinci","en":""},"mode":"Only","sites":["b.com"]}]"#.as_bytes()).unwrap();
        assert_eq!((got.len(), got[0].name.get(Lang::Tr), got[0].sites.as_slice()), (1, "AB", &["a.com".to_owned()][..]));
        let many: Vec<String> = (0..5000).map(|i| format!("s{i}.com")).collect();
        assert_eq!(from_link(&link(ListMode::Only, "", &many))[0].sites.len(), MAX_SITES);
    }
}
