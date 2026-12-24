//! Tek dokunusla eklenen site gruplari ve bir site listesini sinamak icin baglanilacak adresler.
pub struct Preset {
    pub name: &'static str,
    /// Ilki grubun asil adresidir
    pub sites: &'static [&'static str],
    /// Acilip acilmadigina bakilan adresler
    test: &'static [&'static str],
}

pub const PRESETS: &[Preset] = &[
    Preset {
        name: "Discord",
        sites: &["discord.com", "discord.gg", "discordapp.com", "discordapp.net", "discord.media", "discordcdn.com", "discord.dev", "discordstatus.com"],
        test: &["discord.com", "cdn.discordapp.com"],
    },
    // Uygulama (Sober dahil) ayarlarini ikinci adresten alir; o baska sunuculardadir ve ayrica engellenir
    Preset { name: "Roblox", sites: &["roblox.com", "rbxcdn.com", "rbx.com"], test: &["www.roblox.com", "clientsettingscdn.roblox.com"] },
    Preset { name: "YouTube", sites: &["youtube.com", "youtu.be", "ytimg.com", "googlevideo.com", "ggpht.com"], test: &["www.youtube.com", "i.ytimg.com"] },
    Preset { name: "Instagram", sites: &["instagram.com", "cdninstagram.com"], test: &["www.instagram.com"] },
    Preset { name: "Facebook", sites: &["facebook.com", "fbcdn.net", "fb.com", "messenger.com"], test: &["www.facebook.com"] },
    Preset { name: "X", sites: &["x.com", "twitter.com", "t.co", "twimg.com"], test: &["x.com"] },
    Preset { name: "Reddit", sites: &["reddit.com", "redd.it", "redditmedia.com", "redditstatic.com"], test: &["www.reddit.com"] },
    Preset { name: "Wikipedia", sites: &["wikipedia.org", "wikimedia.org"], test: &["www.wikipedia.org"] },
    Preset { name: "LinkedIn", sites: &["linkedin.com", "licdn.com"], test: &["www.linkedin.com"] },
    Preset { name: "SoundCloud", sites: &["soundcloud.com", "sndcdn.com"], test: &["soundcloud.com"] },
    Preset { name: "Medium", sites: &["medium.com"], test: &["medium.com"] },
    Preset { name: "Wattpad", sites: &["wattpad.com"], test: &["www.wattpad.com"] },
];

/// Sinanacak bir site
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    pub host: String,
}

/// Hazir gruplardan birinin adresi mi: degilse kullanicinin kendi ekledigidir
pub fn is_test(host: &str) -> bool {
    PRESETS.iter().any(|p| p.test.contains(&host))
}

/// Cok site sinamak aramayi uzatir; ilk birkaci yeterince fikir verir.
const MAX_TARGETS: usize = 6;

/// Kullanicinin listesinden sinanacaklar: taninan gruplarin bilinen adresleri, sonra elle eklenen siteler.
pub fn targets(sites: &[String]) -> Vec<Target> {
    let has = |s: &str| sites.iter().any(|l| l == s);
    // Listede olmayan bir adres motordan gecmez: sinamak yaniltir
    let covered = |h: &str| sites.iter().any(|s| h == s || h.strip_suffix(s.as_str()).is_some_and(|p| p.ends_with('.')));
    let from = |p: &Preset| -> Vec<Target> {
        let name = |h: &str| if h == p.test[0] { p.name.to_owned() } else { h.to_owned() };
        p.test.iter().filter(|h| sites.is_empty() || covered(h)).map(|h| Target { name: name(h), host: h.to_string() }).collect()
    };
    let mut out: Vec<Target> = PRESETS.iter().filter(|p| has(p.sites[0])).flat_map(from).collect();
    let own = sites.iter().filter(|s| !PRESETS.iter().any(|p| p.sites.contains(&s.as_str())));
    let own: Vec<Target> = own.map(|s| Target { name: s.clone(), host: s.clone() }).collect();
    // Elle eklenen, gruplar yuzunden disarida kalmasin
    out.truncate(MAX_TARGETS - own.len().min(2));
    out.extend(own);
    out.truncate(MAX_TARGETS);
    if out.is_empty() {
        out = from(&PRESETS[0]);
    }
    out
}

impl Preset {
    pub fn complete(&self, list: &[String]) -> bool {
        self.sites.iter().all(|s| list.iter().any(|l| l == s))
    }

    pub fn add(&self, list: &mut Vec<String>) {
        let missing: Vec<_> = self.sites.iter().filter(|s| !list.iter().any(|l| l == *s)).map(|s| s.to_string()).collect();
        list.splice(0..0, missing);
    }

    pub fn remove(&self, list: &mut Vec<String>) {
        list.retain(|l| !self.sites.contains(&l.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_reversible() {
        let mut list = vec!["example.com".to_owned(), "x.com".to_owned()];
        for p in PRESETS {
            assert!(p.sites.iter().all(|s| crate::config::parse_domain(s).as_deref() == Some(s)), "{}", p.name);
            // Sinanan adres gercekten listenin kapsaminda olmali, yoksa motor ona dokunmaz
            assert!(p.test.iter().all(|h| p.sites.iter().any(|s| h == s || h.ends_with(&format!(".{s}")))), "{}", p.name);
            p.add(&mut list);
            assert!(p.complete(&list));
        }
        PRESETS.iter().for_each(|p| p.remove(&mut list));
        assert_eq!(list, ["example.com"]);
    }

    #[test]
    fn targets_follow_the_list() {
        let hosts = |l: &[&str]| targets(&l.iter().map(|s| s.to_string()).collect::<Vec<_>>()).into_iter().map(|t| t.host).collect::<Vec<_>>();
        assert_eq!(hosts(&["roblox.com", "rbxcdn.com", "example.com"]), ["www.roblox.com", "clientsettingscdn.roblox.com", "example.com"]);
        assert_eq!(hosts(&["discord.com"]), ["discord.com"]);
        assert_eq!(hosts(&[]), ["discord.com", "cdn.discordapp.com"]);
        let all: Vec<&str> = PRESETS.iter().flat_map(|p| p.sites.iter().copied()).chain(["example.com"]).collect();
        let h = hosts(&all);
        assert!(h.len() == MAX_TARGETS && h.contains(&"example.com".to_owned()));
    }
}
