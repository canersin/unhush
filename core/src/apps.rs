//! Hangi uygulamalara dokunulacagi: secilebilecekler ve adlarin sistemdeki karsiliklari.
//! Ad, Windows'ta "discord.exe", Linux'ta masaustu dosyasinin adi, Android'de paket adidir.
#[cfg(target_os = "linux")]
use std::{collections::BTreeMap, fs, path::Path, path::PathBuf};

#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct AppInfo {
    pub id: String,
    pub name: String,
    /// Ayni uygulamanin sistemdeki oteki adlari. Bir uygulamanin menude gorunmeyen ikinci bir kisayolu olabilir ve
    /// o adla calisabilir; hangisiyle acildigi bilinemez.
    pub also: Vec<String>,
}

impl AppInfo {
    pub fn is(&self, id: &str) -> bool {
        self.ids().any(|i| i.eq_ignore_ascii_case(id))
    }

    fn ids(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.id).chain(&self.also)
    }

    pub fn pick(&self, apps: &mut Vec<String>) {
        for id in self.ids() {
            if !apps.iter().any(|a| a.eq_ignore_ascii_case(id)) {
                apps.push(id.clone());
            }
        }
    }

    pub fn drop_from(&self, apps: &mut Vec<String>) {
        apps.retain(|a| !self.is(a));
    }
}

/// Secilmis adlarin uygulamalari; kurulu olmayan kendi adiyla gorunur.
pub fn picked(all: &[AppInfo], apps: &[String]) -> Vec<AppInfo> {
    let mut out: Vec<AppInfo> = vec![];
    for id in apps {
        if !out.iter().any(|a| a.is(id)) {
            out.push(all.iter().find(|a| a.is(id)).cloned().unwrap_or_else(|| AppInfo { id: id.clone(), name: id.clone(), also: vec![] }));
        }
    }
    out
}

/// Motorun ayarina girebilecek ad mi. Tirnak, virgul ve yol ayirici gecmez: ad kurala ve motorun listesine yazilir.
pub fn valid(id: &str) -> bool {
    !id.is_empty() && id.len() <= 150 && id.trim() == id && !id.starts_with(['-', '@']) && !id.chars().any(|c| c.is_control() || "\"'`,;/\\{}<>|*".contains(c))
}

/// Uygulama secimi bu bilgisayarda yapilabilir mi
#[cfg(target_os = "linux")]
pub fn supported() -> bool {
    // Uygulamalari ayri ayri gruplayan systemd oturumudur; kural nftables ister
    crate::system::program("nft").is_some() && Path::new("/sys/fs/cgroup/cgroup.controllers").exists() && Path::new("/run/systemd/system").exists()
}

#[cfg(not(target_os = "linux"))]
pub fn supported() -> bool {
    cfg!(any(windows, target_os = "android"))
}

/// Kurulu uygulamalar, ada gore sirali
#[cfg(target_os = "linux")]
pub fn installed(l: crate::i18n::Lang) -> Vec<AppInfo> {
    let var = |k: &str, or: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or_else(|| or.into());
    let home = var("HOME", "/root");
    let mut dirs: Vec<PathBuf> =
        vec![var("XDG_DATA_HOME", &format!("{home}/.local/share")).into(), format!("{home}/.local/share/flatpak/exports/share").into()];
    dirs.extend(var("XDG_DATA_DIRS", "/usr/local/share:/usr/share").split(':').map(PathBuf::from));
    dirs.extend(["/var/lib/flatpak/exports/share", "/var/lib/snapd/desktop"].map(PathBuf::from));
    let mut found = BTreeMap::new();
    for dir in dirs {
        read_entries(&dir.join("applications"), "", l, &mut found);
    }
    merged(found.into_iter().filter_map(|(id, e)| Some((id, e?))).collect())
}

/// Ayni adi tasiyanlar tek uygulamadir; menude hic gorunmeyenler listeye girmez.
#[cfg(target_os = "linux")]
fn merged(entries: Vec<(String, Entry)>) -> Vec<AppInfo> {
    let mut apps: BTreeMap<String, AppInfo> = BTreeMap::new();
    let (shown, hidden): (Vec<_>, Vec<_>) = entries.into_iter().partition(|(_, e)| e.shown);
    for (id, e) in shown {
        match apps.get_mut(&e.name) {
            Some(app) => app.also.push(id),
            None => drop(apps.insert(e.name.clone(), AppInfo { id, name: e.name, also: vec![] })),
        }
    }
    for (id, e) in hidden {
        if let Some(app) = apps.get_mut(&e.name) {
            app.also.push(id);
        }
    }
    sorted(apps.into_values().collect())
}

#[cfg(target_os = "linux")]
#[derive(PartialEq, Debug)]
struct Entry {
    name: String,
    /// Menude gorunur mu
    shown: bool,
}

/// Alt klasorun adi kimlige katilir ("kde/x.desktop" -> "kde-x"). Once okunan klasor onceliklidir; uygulama olmayanlar None.
#[cfg(target_os = "linux")]
fn read_entries(dir: &Path, prefix: &str, l: crate::i18n::Lang, found: &mut BTreeMap<String, Option<Entry>>) {
    for e in fs::read_dir(dir).into_iter().flatten().flatten() {
        let (path, file) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if path.is_dir() && prefix.len() < 100 {
            read_entries(&path, &format!("{prefix}{file}-"), l, found);
        } else if let Some(id) = file.strip_suffix(".desktop") {
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let (id, entry) = desktop_entry(&format!("{prefix}{id}"), &text, l);
            found.entry(id).or_insert(entry);
        }
    }
}

#[cfg(target_os = "linux")]
fn desktop_entry(id: &str, text: &str, l: crate::i18n::Lang) -> (String, Option<Entry>) {
    let main = text.lines().skip_while(|l| l.trim() != "[Desktop Entry]").skip(1).take_while(|l| !l.starts_with('['));
    let keys: BTreeMap<&str, &str> = main.filter_map(|l| l.split_once('=')).map(|(k, v)| (k.trim(), v.trim())).collect();
    let get = |k: &str| keys.get(k).copied().unwrap_or_default();
    // Steam oyunu kendi numarasiyla ayri bir grupta calisir
    let id = match get("Exec").split_once("steam://rungameid/") {
        Some((_, n)) => format!("steam-app{}", n.chars().take_while(|c| c.is_ascii_digit()).collect::<String>()),
        None => id.to_owned(),
    };
    let app = get("Type") == "Application" && get("Hidden") != "true" && valid(&id);
    let name = Some(get(l.t("Name[tr]", "Name"))).filter(|n| !n.is_empty()).unwrap_or(get("Name"));
    (id, (app && !name.is_empty()).then(|| Entry { name: name.to_owned(), shown: get("NoDisplay") != "true" }))
}

/// Oturumda calisan programlar: kurulu olanlarin tam listesi Windows'ta yoktur
#[cfg(windows)]
pub fn installed(_: crate::i18n::Lang) -> Vec<AppInfo> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    // Windows'un kendi parcalari ve biz
    const NOT_APPS: &[&str] = &[
        "applicationframehost",
        "cmd",
        "conhost",
        "csrss",
        "ctfmon",
        "dllhost",
        "dwm",
        "explorer",
        "fontdrvhost",
        "openconsole",
        "runtimebroker",
        "searchhost",
        "securityhealthsystray",
        "shellexperiencehost",
        "sihost",
        "smartscreen",
        "startmenuexperiencehost",
        "svchost",
        "system",
        "system idle process",
        "systemsettings",
        "taskhostw",
        "tasklist",
        "taskmgr",
        "textinputhost",
        "unhush",
        "unhush-app",
        "winlogon",
        "winws2",
    ];
    let out = std::process::Command::new("tasklist").args(["/fo", "csv", "/nh", "/fi", "SESSION ge 1"]).creation_flags(CREATE_NO_WINDOW).output();
    let text = out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let first = |l: &str| l.split("\",\"").next().unwrap_or_default().trim_matches('"').to_owned();
    let mut apps: Vec<AppInfo> =
        text.lines().map(first).filter_map(|id| Some(AppInfo { name: id.to_lowercase().strip_suffix(".exe")?.to_owned(), id, also: vec![] })).collect();
    apps.retain(|a| valid(&a.id) && !NOT_APPS.contains(&a.name.as_str()));
    apps.iter_mut().for_each(|a| a.name = a.id[..a.id.len() - 4].to_owned());
    sorted(apps)
}

/// Android'de listeyi uygulama kendisi sorar
#[cfg(not(any(target_os = "linux", windows)))]
pub fn installed(_: crate::i18n::Lang) -> Vec<AppInfo> {
    vec![]
}

#[cfg(any(target_os = "linux", windows))]
fn sorted(mut apps: Vec<AppInfo>) -> Vec<AppInfo> {
    apps.sort_by_cached_key(|a| (a.name.to_lowercase(), a.id.clone()));
    apps.dedup_by(|a, b| a.id.eq_ignore_ascii_case(&b.id));
    apps
}

/// Yazilan ada uyan uygulama: tam ad ya da kimlik, yoksa adinda gecen tek uygulama. Hata: uyanlarin hepsi.
pub fn resolve(all: &[AppInfo], text: &str) -> Result<AppInfo, Vec<AppInfo>> {
    let text = text.trim().to_lowercase();
    let is = |s: &str| s.to_lowercase() == text;
    if let Some(a) = all.iter().find(|a| a.is(&text) || is(&a.name)) {
        return Ok(a.clone());
    }
    // Windows'ta liste yalniz acik programlardir: kapali olan dosya adiyla eklenir
    if cfg!(windows) && text.ends_with(".exe") && valid(&text) {
        return Ok(AppInfo { name: text[..text.len() - 4].into(), id: text, also: vec![] });
    }
    let close: Vec<AppInfo> =
        all.iter().filter(|a| !text.is_empty() && (a.name.to_lowercase().contains(&text) || a.id.to_lowercase().contains(&text))).cloned().collect();
    if close.len() == 1 {
        Ok(close[0].clone())
    } else {
        Err(close)
    }
}

/// systemd'nin oturumdaki uygulamaya actigi birim bu uygulamanin mi.
/// `app[-baslatan]-KIMLIK-SAYI.scope`, `app[-baslatan]-KIMLIK@SAYI.service`, `snap.PAKET.PROGRAM-SAYI.scope`
pub fn is_unit_of(unit: &str, app: &str) -> bool {
    let end = |unit: &str| {
        let scope = unit.strip_suffix(".scope").and_then(|u| Some(u.rsplit_once('-')?.0.to_owned()));
        scope.or_else(|| unit.strip_suffix(".service").map(|u| u.rsplit_once('@').map_or(u, |(u, _)| u).to_owned()))
    };
    let Some(name) = end(unit) else { return false };
    if let Some(snap) = name.strip_prefix("snap.") {
        // Snap'in son eki tire iceren bir UUID'dir
        let mut parts = snap.split('.');
        let (Some(package), Some(program)) = (parts.next(), parts.next()) else { return false };
        return app
            .strip_prefix(package)
            .and_then(|a| a.strip_prefix('_'))
            .is_some_and(|a| program == a || program.strip_prefix(a).is_some_and(|r| r.starts_with('-')));
    }
    let Some(name) = name.strip_prefix("app-") else { return false };
    let same = |part: &str| unescape(part).eq_ignore_ascii_case(app);
    // Tire kimligin icindeyse "\x2d" yazilir; yazmayan baslaticilar icin butunu de denenir
    same(name) || name.rsplit('-').next().is_some_and(same) || name.split_once('-').is_some_and(|(_, rest)| same(rest))
}

fn unescape(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("\\x") {
        out += before;
        match after.get(..2).and_then(|h| u8::from_str_radix(h, 16).ok()).filter(u8::is_ascii) {
            Some(b) => {
                out.push(b.into());
                rest = &after[2..];
            }
            None => {
                out += "\\x";
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_belong_to_their_apps() {
        for (unit, app) in [
            (r"app-com.anthropic.Claude-14491.scope", "com.anthropic.Claude"),
            (r"app-antigravity\x2dapp-77.scope", "antigravity-app"),
            (r"app-flatpak-com.discordapp.Discord-123.scope", "com.discordapp.Discord"),
            (r"app-gnome-visual\x2dstudio\x2dcode-9.scope", "visual-studio-code"),
            (r"app-discord@autostart.service", "discord"),
            (r"app-firefox@0123abcd.service", "Firefox"),
            (r"app-steam-app1422450-5.scope", "steam-app1422450"),
            (r"snap.discord.discord-0a1b-22.scope", "discord_discord"),
        ] {
            assert!(is_unit_of(unit, app), "{unit} {app}");
        }
        for (unit, app) in [
            (r"app-org.kde.konsole-1.scope", "discord"),
            (r"app-discord\x2dcanary-1.scope", "discord"),
            (r"app-discord\x2dcanary-1.scope", "canary"),
            ("session-2.scope", "2"),
            ("dbus.service", "dbus"),
            (r"snap.discord\x2dx.discord-1.scope", "discord_discord"),
        ] {
            assert!(!is_unit_of(unit, app), "{unit} {app}");
        }
    }

    #[test]
    fn typed_names_are_resolved() {
        let all = [("com.discordapp.Discord", "Discord"), ("discord-canary", "Discord Canary"), ("org.mozilla.firefox", "Firefox")].map(|(i, n)| AppInfo {
            id: i.into(),
            name: n.into(),
            also: vec![],
        });
        assert_eq!(resolve(&all, " discord ").unwrap().id, "com.discordapp.Discord");
        assert_eq!(resolve(&all, "fire").unwrap().name, "Firefox");
        assert_eq!(resolve(&all, "disc").unwrap_err().len(), 2);
        assert!(resolve(&all, "").unwrap_err().is_empty() && resolve(&all, "steam").unwrap_err().is_empty());
    }

    #[test]
    fn only_plain_names_pass() {
        assert!(["discord.exe", "com.discordapp.Discord", "Epic Games Launcher.exe", "steam-app1"].iter().all(|a| valid(a)));
        assert!(["", " a", "a,b", "a\"b", "../a", r"a\b", "a\nb", "@file", "--new", "a{b"].iter().all(|a| !valid(a)));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn reads_desktop_entries() {
        use crate::i18n::Lang;
        let text = "# x\n[Desktop Entry]\nType=Application\nName=Files\nName[tr]=Dosyalar\nExec=files %U\n[Desktop Action new]\nName=New\n";
        assert_eq!(desktop_entry("files", text, Lang::Tr), ("files".into(), Some(Entry { name: "Dosyalar".into(), shown: true })));
        assert_eq!(desktop_entry("files", text, Lang::En).1.unwrap().name, "Files");
        let game = "[Desktop Entry]\nType=Application\nName=Game\nExec=steam steam://rungameid/42\n";
        assert_eq!(desktop_entry("Game", game, Lang::En).0, "steam-app42");
        assert!(desktop_entry("x", &(text.replace("[Desktop Action new]", "Hidden=true")), Lang::En).1.is_none());
        assert!(!desktop_entry("x", &(text.replace("[Desktop Action new]", "NoDisplay=true")), Lang::En).1.unwrap().shown);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn entries_with_one_name_are_one_app() {
        let e = |id: &str, name: &str, shown| (id.to_owned(), Entry { name: name.into(), shown });
        let all = merged(vec![e("com.discord.lib", "Discord", false), e("discord", "Discord", true), e("gizli", "Hidden thing", false)]);
        assert_eq!((all.len(), all[0].id.as_str()), (1, "discord"));
        let mut apps = vec!["firefox".to_owned()];
        all[0].pick(&mut apps);
        all[0].pick(&mut apps);
        assert_eq!(apps, ["firefox", "discord", "com.discord.lib"]);
        assert_eq!(picked(&all, &apps).iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["firefox", "Discord"]);
        all[0].drop_from(&mut apps);
        assert_eq!(apps, ["firefox"]);
    }
}
