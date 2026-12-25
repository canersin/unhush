//! Servisi isletim sistemine kaydeder: acilista baslar, coker ya da oldurulurse yeniden baslar.
//! Hangi init sistemi olursa olsun servis on planda calisir ve TERM ile temizlenip kapanir.
use std::{
    fs, io,
    path::Path,
    process::{Command, Stdio},
};

#[cfg(not(target_os = "macos"))]
const NAME: &str = "unhush";
#[cfg(not(target_os = "macos"))]
const DESC: &str = "Unhush background service";

type Done = Result<(), String>;

fn run(program: &str, args: &[&str]) -> Done {
    let out = Command::new(program).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&out.stderr).into_owned() + &String::from_utf8_lossy(&out.stdout);
    Err(format!("{program} {}: {}", args.join(" "), text.trim()))
}

fn exe() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe = exe.to_str().ok_or("path")?.to_owned();
    // Init dosyalarina tirnaksiz yazilir
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-".contains(c);
    if cfg!(any(target_os = "linux", target_os = "freebsd")) && !exe.chars().all(plain) {
        return Err(format!("{exe}: klasor adinda yalniz harf, rakam, nokta, tire olabilir"));
    }
    Ok(exe)
}

#[cfg(target_os = "linux")]
pub use linux::{install, refresh, uninstall};

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use crate::platform;
    use std::{
        os::unix::fs::{symlink, MetadataExt, PermissionsExt},
        path::PathBuf,
        sync::Mutex,
        thread::sleep,
        time::Duration,
    };
    use unhush_core::system::{init, program, registered, Init, PACKAGED_EXE, PACKAGED_UNIT};

    const UNIT: &str = "/etc/systemd/system/unhush.service";
    const ENTWARE_SCRIPT: &str = "/opt/etc/init.d/S95unhush";

    /// Eklenen dosyalar; kaldirirken yalniz bunlar silinir
    static ADDED: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);

    fn record() -> PathBuf {
        platform::state_dir().join("installed.json")
    }

    fn added(path: &Path) {
        ADDED.lock().unwrap_or_else(|e| e.into_inner()).push(path.into());
    }

    fn quiet(program: &str, args: &[&str]) -> bool {
        run(program, args).is_ok()
    }

    fn found(name: &str) -> bool {
        program(name).is_some()
    }

    fn write(path: impl AsRef<Path>, text: &str, mode: u32) -> Done {
        let path = path.as_ref();
        let e = |e: io::Error| format!("{}: {e}", path.display());
        fs::create_dir_all(path.parent().unwrap_or(Path::new("/"))).map_err(e)?;
        added(path);
        fs::write(path, text).map_err(e)?;
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(e)
    }

    fn link(target: &Path, at: &Path) -> Done {
        if at.symlink_metadata().is_ok() {
            return Ok(());
        }
        added(at);
        symlink(target, at).map_err(|e| format!("{}: {e}", at.display()))
    }

    fn unlink(at: &Path) {
        if at.is_symlink() {
            let _ = fs::remove_file(at);
        }
    }

    /// Bir surecin argumanlari ve calisma klasoru
    fn process(name: &str) -> Option<(Vec<String>, PathBuf)> {
        fs::read_dir("/proc").ok()?.flatten().find_map(|d| {
            let raw = fs::read(d.path().join("cmdline")).ok()?;
            let args: Vec<String> = raw.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect();
            (args.first()?.rsplit('/').next()? == name).then(|| (args, fs::read_link(d.path().join("cwd")).unwrap_or_default()))
        })
    }

    /// Servisi root calistiracak: baska biri degistirebiliyorsa kurulmaz.
    fn owned_by_root(exe: &Path) -> Done {
        for p in exe.ancestors() {
            let m = fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
            let mode = m.mode();
            if m.uid() != 0 || mode & 0o002 != 0 || (mode & 0o020 != 0 && m.gid() != 0) {
                return Err(format!("{}: root disinda biri degistirebilir / can be changed by someone other than root", p.display()));
            }
        }
        Ok(())
    }

    /// Kurulumu baslatan kisi parolasiz kullanabilsin. Bu degiskenleri sudo, pkexec ve doas kendisi yazar.
    fn caller() -> Option<u32> {
        let var = |k: &str| std::env::var(k).ok();
        let id = var("PKEXEC_UID").or_else(|| var("SUDO_UID")).and_then(|v| v.parse().ok());
        id.or_else(|| {
            let user = var("DOAS_USER")?;
            let users = fs::read_to_string("/etc/passwd").ok()?;
            users.lines().map(|l| l.split(':').collect::<Vec<_>>()).find(|f| f.first() == Some(&user.as_str()))?.get(2)?.parse().ok()
        })
    }

    /// Paket guncellendi: servis kayitliysa yeni surumle yeniden baslar.
    pub fn refresh() -> Done {
        if registered() {
            install(&[])
        } else {
            Ok(())
        }
    }

    pub fn install(allow: &[u32]) -> Done {
        owned_by_root(Path::new(&exe()?))?;
        let new = !registered();
        let before = fs::read(record()).ok().and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok());
        ADDED.lock().unwrap_or_else(|e| e.into_inner()).extend(before.into_iter().flatten());
        let done = register(&allow.iter().copied().chain(caller()).collect::<Vec<_>>());
        let mut files = ADDED.lock().unwrap_or_else(|e| e.into_inner()).clone();
        files.sort();
        files.dedup();
        let _ = fs::create_dir_all(platform::state_dir()).and_then(|_| fs::write(record(), serde_json::to_vec_pretty(&files)?));
        if done.is_err() && new {
            let _ = uninstall(); // yarim kurulum kalmasin
        }
        done
    }

    /// Komut verebilecek kullanicilar saklanir; yeniden kurmak oncekileri silmez.
    fn register(allow: &[u32]) -> Done {
        platform::allow_users(allow).map_err(|e| e.to_string())?;
        let init = init().map_err(|p| format!("init sistemi taninmadi / unknown init system (PID 1: {p})"))?;
        let exe = exe()?;
        match init {
            Init::Systemd => {
                if exe == PACKAGED_EXE && Path::new(PACKAGED_UNIT).exists() {
                    let _ = fs::remove_file(UNIT); // eski kurulumdan kalan paketinkini golgeler
                } else {
                    write(UNIT, &include_str!("../../packaging/linux/unhush.service").replace(PACKAGED_EXE, &exe), 0o644)?;
                }
                run("systemctl", &["daemon-reload"])?;
                run("systemctl", &["enable", NAME])?;
                run("systemctl", &["restart", NAME])?;
            }
            Init::OpenRc => {
                let runner = if Path::new("/sbin/openrc-run").exists() { "/sbin/openrc-run" } else { "/usr/bin/openrc-run" };
                let script = format!(
                    "#!{runner}\ndescription=\"{DESC}\"\nsupervisor=supervise-daemon\ncommand=\"{exe}\"\ncommand_args=\"run\"\nrespawn_delay=2\nrespawn_max=0\n\ndepend() {{\n\tafter net firewall\n}}\n"
                );
                quiet("rc-service", &[NAME, "stop"]);
                write("/etc/init.d/unhush", &script, 0o755)?;
                run("rc-update", &["add", NAME, "default"])?;
                run("rc-service", &[NAME, "start"])?;
            }
            Init::Runit => {
                let (service, links) = runit()?;
                let first = links.last().ok_or("runit")?.join(NAME);
                write(service.join("run"), &run_script(&exe), 0o755)?;
                for d in &links {
                    link(&service, &d.join(NAME))?;
                }
                // runsvdir yeni servisi en gec 5 saniyede gorur
                wait(|| first.join("supervise/ok").exists());
                run("sv", &["restart", &first.to_string_lossy()])?;
            }
            Init::S6 if s6_rc() => {
                if !found("s6-db-reload") {
                    return Err("s6-db-reload yok: s6-rc veritabani derlenemiyor".into());
                }
                quiet("s6-rc", &["-d", "change", NAME]);
                write("/etc/s6/sv/unhush/run", &run_script(&exe), 0o755)?;
                write("/etc/s6/sv/unhush/type", "longrun\n", 0o644)?;
                write("/etc/s6/adminsv/default/contents.d/unhush", "", 0o644)?;
                run("s6-db-reload", &[])?;
                run("s6-rc", &["-u", "change", NAME])?;
            }
            Init::S6 => {
                let scan = scandir()?;
                if ["/run", "/tmp", "/dev"].iter().any(|d| scan.starts_with(d)) {
                    return Err(format!("s6 tarama klasoru gecici ({}): servis acilista kaybolur", scan.display()));
                }
                let service = platform::state_dir().join("s6");
                write(service.join("run"), &run_script(&exe), 0o755)?;
                link(&service, &scan.join(NAME))?;
                run("s6-svscanctl", &["-a", &scan.to_string_lossy()])?;
                wait(|| scan.join(NAME).join("supervise").exists());
                run("s6-svc", &["-r", "-u", &scan.join(NAME).to_string_lossy()])?;
            }
            Init::Dinit => {
                let file = format!("type = process\ncommand = {exe} run\nrestart = true\nsmooth-recovery = true\nrestart-limit-count = 0\nstop-timeout = 10\n");
                quiet("dinitctl", &["stop", NAME]);
                quiet("dinitctl", &["unload", NAME]);
                write("/etc/dinit.d/unhush", &file, 0o644)?;
                quiet("dinitctl", &["enable", NAME]); // zaten etkinse hata verir
                run("dinitctl", &["start", NAME])?;
            }
            Init::Procd => {
                let script = format!(
                    "#!/bin/sh /etc/rc.common\nSTART=95\nSTOP=10\nUSE_PROCD=1\n\nstart_service() {{\n\tprocd_open_instance\n\tprocd_set_param command {exe} run\n\tprocd_set_param respawn 3600 2 0\n\tprocd_set_param stderr 1\n\tprocd_set_param term_timeout 10\n\tprocd_close_instance\n}}\n"
                );
                write("/etc/init.d/unhush", &script, 0o755)?;
                run("/etc/init.d/unhush", &["enable"])?;
                run("/etc/init.d/unhush", &["restart"])?;
                // Yazilim guncellemesinde ayarlar ve program kalsin
                write("/lib/upgrade/keep.d/unhush", "/etc/unhush/\n/etc/init.d/unhush\n", 0o644)?;
            }
            Init::Entware => {
                write(ENTWARE_SCRIPT, &sysv_script(&exe).replace("/var/run/unhush.pid", "/opt/var/run/unhush.pid"), 0o755)?;
                fs::create_dir_all("/opt/var/run").map_err(|e| e.to_string())?;
                run(ENTWARE_SCRIPT, &["restart"])?;
            }
            Init::Rc => return Err("rc.d: FreeBSD".into()),
            Init::Sysv => {
                write("/etc/init.d/unhush", &sysv_script(&exe), 0o755)?;
                sysv_enable(true)?;
                run("/etc/init.d/unhush", &["restart"])?;
            }
        }
        if wait(|| std::os::unix::net::UnixStream::connect(unhush_core::proto::socket()).is_ok()) {
            Ok(())
        } else {
            Err(format!("servis kaydedildi ama calismadi ({init:?})"))
        }
    }

    /// Kurulu ne varsa kaldirir; init sistemi sonradan degismis olabilir, o yuzden dosyalara bakilir.
    pub fn uninstall() -> Done {
        let has = |p: &str| Path::new(p).symlink_metadata().is_ok();
        if has(UNIT) || has(PACKAGED_UNIT) {
            quiet("systemctl", &["disable", "--now", NAME]);
            let _ = fs::remove_file(UNIT);
            quiet("systemctl", &["daemon-reload"]);
        }
        if has(ENTWARE_SCRIPT) {
            quiet(ENTWARE_SCRIPT, &["stop"]);
            let _ = fs::remove_file(ENTWARE_SCRIPT);
        }
        if has("/etc/init.d/unhush") {
            if Path::new("/etc/rc.common").exists() {
                quiet("/etc/init.d/unhush", &["stop"]);
                quiet("/etc/init.d/unhush", &["disable"]);
            } else if found("rc-service") {
                quiet("rc-service", &[NAME, "stop"]);
                quiet("rc-update", &["del", NAME, "default"]);
            } else {
                quiet("/etc/init.d/unhush", &["stop"]);
                let _ = sysv_enable(false);
            }
            let _ = fs::remove_file("/etc/init.d/unhush");
        }
        if let Ok((service, links)) = runit() {
            if service.exists() {
                quiet("sv", &["stop", &links.last().map(|l| l.join(NAME)).unwrap_or_default().to_string_lossy()]);
                links.iter().for_each(|d| unlink(&d.join(NAME)));
                sleep(Duration::from_secs(1));
                let _ = fs::remove_dir_all(service);
            }
        }
        if has("/etc/s6/sv/unhush") {
            quiet("s6-rc", &["-d", "change", NAME]);
            let _ = fs::remove_file("/etc/s6/adminsv/default/contents.d/unhush");
            let _ = fs::remove_dir_all("/etc/s6/sv/unhush");
            quiet("s6-db-reload", &[]);
        } else if let Some(at) = scandir().ok().map(|s| s.join(NAME)).filter(|l| l.is_symlink()) {
            quiet("s6-svc", &["-wD", "-T", "8000", "-d", &at.to_string_lossy()]);
            unlink(&at);
            quiet("s6-svscanctl", &["-an", &at.parent().unwrap_or(&at).to_string_lossy()]);
        }
        if has("/etc/dinit.d/unhush") {
            quiet("dinitctl", &["disable", NAME]);
            quiet("dinitctl", &["stop", NAME]);
            quiet("dinitctl", &["unload", NAME]);
            let _ = fs::remove_file("/etc/dinit.d/unhush");
        }
        platform::recover();
        let files = fs::read(record()).ok().and_then(|b| serde_json::from_slice::<Vec<PathBuf>>(&b).ok()).unwrap_or_default();
        for f in files.iter().filter(|f| f.to_string_lossy().contains(NAME)) {
            let _ = fs::remove_file(f);
        }
        let _ = fs::remove_dir_all(platform::state_dir());
        let _ = fs::remove_dir_all(platform::run_dir());
        Ok(())
    }

    fn wait(ready: impl Fn() -> bool) -> bool {
        (0..60).any(|_| {
            sleep(Duration::from_millis(200));
            ready()
        })
    }

    fn run_script(exe: &str) -> String {
        format!("#!/bin/sh\nexec 2>&1\nexec {exe} run\n")
    }

    /// Servis klasoru ve baglanacagi yerler; sonuncusu calisan runsvdir'in izledigi.
    fn runit() -> Result<(PathBuf, Vec<PathBuf>), String> {
        let sv = if Path::new("/etc/runit/sv").is_dir() { "/etc/runit/sv" } else { "/etc/sv" };
        let watched = process("runsvdir").and_then(|(args, _)| args.into_iter().skip(1).find(|a| a.starts_with('/')));
        let mut links: Vec<PathBuf> = vec![];
        for d in ["/etc/runit/runsvdir/default".into(), watched.unwrap_or_else(|| "/var/service".into())].map(PathBuf::from) {
            // Biri otekine baglanti olabilir
            if let Some(real) = d.canonicalize().ok().filter(|r| r.is_dir()) {
                links.retain(|l: &PathBuf| l.canonicalize().ok().as_ref() != Some(&real));
                links.push(d);
            }
        }
        if links.is_empty() {
            return Err("runit servis klasoru yok".into());
        }
        Ok((Path::new(sv).join(NAME), links))
    }

    /// s6-rc kullanan dagitimlar (Artix); otekilerde duz s6-svscan tarama klasoru vardir.
    fn s6_rc() -> bool {
        found("s6-rc") && Path::new("/etc/s6/sv").is_dir()
    }

    fn scandir() -> Result<PathBuf, String> {
        process("s6-svscan").map(|(_, cwd)| cwd).ok_or_else(|| "s6-svscan calismiyor".into())
    }

    fn sysv_script(exe: &str) -> String {
        format!(
            r#"#!/bin/sh
### BEGIN INIT INFO
# Provides:          unhush
# Required-Start:    $network $remote_fs
# Required-Stop:     $network $remote_fs
# Default-Start:     2 3 4 5
# Default-Stop:      0 1 6
# Short-Description: {DESC}
### END INIT INFO
# chkconfig: 2345 90 10
# description: {DESC}
PIDFILE=/var/run/unhush.pid
running() {{ [ -f $PIDFILE ] && kill -0 "$(cat $PIDFILE)" 2>/dev/null; }}
case "$1" in
  start)
    running && exit 0
    # sysvinit cokeni baslatmaz: kucuk bir dongu baslatir
    setsid sh -c 'trap "STOP=1; kill \$PID" TERM; while [ -z "$STOP" ]; do {exe} run & PID=$!; wait $PID; [ -n "$STOP" ] && wait $PID || sleep 2; done' >/dev/null 2>&1 </dev/null &
    echo $! > $PIDFILE ;;
  stop)
    running && kill "$(cat $PIDFILE)"
    i=0; while running && [ $i -lt 10 ]; do sleep 1; i=$((i+1)); done
    rm -f $PIDFILE ;;
  restart) "$0" stop; "$0" start ;;
  status) if running; then echo running; else echo stopped; exit 3; fi ;;
  *) echo "Usage: $0 {{start|stop|restart|status}}"; exit 1 ;;
esac
"#
        )
    }

    fn sysv_enable(on: bool) -> Done {
        if found("update-rc.d") {
            quiet("update-rc.d", &["-f", NAME, "remove"]);
            return if on { run("update-rc.d", &[NAME, "defaults"]) } else { Ok(()) };
        }
        if found("chkconfig") {
            return run("chkconfig", &[if on { "--add" } else { "--del" }, NAME]);
        }
        let base = if Path::new("/etc/rc.d/rc3.d").is_dir() { "/etc/rc.d" } else { "/etc" };
        for (prefix, levels) in [("S90", "2345"), ("K10", "016")] {
            for level in levels.chars() {
                let dir = PathBuf::from(format!("{base}/rc{level}.d"));
                let at = dir.join(format!("{prefix}{NAME}"));
                if on && dir.is_dir() {
                    link(Path::new("/etc/init.d/unhush"), &at)?;
                } else if !on {
                    unlink(&at);
                }
            }
        }
        Ok(())
    }
}

/// Kullanicinin oturumunda calisan LaunchAgent; yonetici parolasi gerekmez.
#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::path::PathBuf;

    const LABEL: &str = "app.unhush.service";

    fn plist() -> PathBuf {
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(format!("Library/LaunchAgents/{LABEL}.plist"))
    }

    fn domain() -> String {
        format!("gui/{}", unsafe { libc::getuid() })
    }

    pub fn install(_: &[u32]) -> Done {
        let exe = exe()?.replace('&', "&amp;").replace('<', "&lt;");
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>Label</key><string>{LABEL}</string>
<key>ProgramArguments</key><array><string>{exe}</string><string>run</string></array>
<key>RunAtLoad</key><true/>
<key>KeepAlive</key><true/>
<key>ThrottleInterval</key><integer>2</integer>
</dict></plist>
"#
        );
        let e = |e: io::Error| e.to_string();
        fs::create_dir_all(plist().parent().unwrap_or(Path::new("/"))).map_err(e)?;
        stop();
        fs::write(plist(), text).map_err(e)?;
        run("/bin/launchctl", &["bootstrap", &domain(), &plist().to_string_lossy()])
    }

    /// Eskisi tamamen kapanmadan yenisi yuklenemez.
    fn stop() {
        let target = format!("{}/{LABEL}", domain());
        let _ = run("/bin/launchctl", &["bootout", &target]);
        for _ in 0..50 {
            if run("/bin/launchctl", &["print", &target]).is_err() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
    }

    pub fn uninstall() -> Done {
        stop();
        crate::platform::recover();
        match fs::remove_file(plist()) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }
}
#[cfg(target_os = "macos")]
pub use macos::{install, uninstall};

/// rc.d; daemon(8) coken servisi yeniden baslatir.
#[cfg(target_os = "freebsd")]
mod freebsd {
    use super::*;
    use crate::platform;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    const SCRIPT: &str = "/usr/local/etc/rc.d/unhush";

    pub fn install(allow: &[u32]) -> Done {
        let e = |e: io::Error| e.to_string();
        let exe = exe()?;
        // Root calistiracak: baska biri degistirebiliyorsa kurulmaz
        for p in Path::new(&exe).ancestors() {
            let m = fs::metadata(p).map_err(e)?;
            if m.uid() != 0 || m.mode() & 0o002 != 0 {
                return Err(format!("{}: can be changed by someone other than root", p.display()));
            }
        }
        let caller = ["SUDO_UID", "DOAS_UID"].iter().find_map(|k| std::env::var(k).ok()?.parse().ok());
        platform::allow_users(&allow.iter().copied().chain(caller).collect::<Vec<_>>()).map_err(e)?;
        let script = format!(
            r#"#!/bin/sh
# PROVIDE: unhush
# REQUIRE: NETWORKING
# KEYWORD: shutdown
. /etc/rc.subr
name=unhush
desc="{DESC}"
rcvar=unhush_enable
load_rc_config $name
: ${{unhush_enable:=NO}}
pidfile=/var/run/unhush.pid
procname=/usr/sbin/daemon
command=/usr/sbin/daemon
command_args="-f -R 2 -P $pidfile {exe} run"
run_rc_command "$1"
"#
        );
        fs::create_dir_all("/usr/local/etc/rc.d").map_err(e)?;
        fs::write(SCRIPT, script).map_err(e)?;
        fs::set_permissions(SCRIPT, fs::Permissions::from_mode(0o755)).map_err(e)?;
        run("/usr/sbin/sysrc", &["unhush_enable=YES"])?;
        let _ = run("/usr/sbin/service", &[NAME, "stop"]);
        // daemon(8) ciktiyi elinde tutar: borusu olmadan baslatilir
        let quiet = Stdio::null;
        Command::new("/usr/sbin/service").args([NAME, "start"]).stdin(quiet()).stdout(quiet()).stderr(quiet()).status().map_err(e)?;
        for _ in 0..50 {
            if std::os::unix::net::UnixStream::connect(unhush_core::proto::socket()).is_ok() {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        Err("servis kaydedildi ama calismadi".into())
    }

    pub fn uninstall() -> Done {
        let _ = run("/usr/sbin/service", &[NAME, "stop"]);
        let _ = run("/usr/sbin/sysrc", &["-x", "unhush_enable"]);
        platform::recover();
        let _ = fs::remove_file(SCRIPT);
        let _ = fs::remove_dir_all(platform::state_dir());
        let _ = fs::remove_dir_all(platform::run_dir());
        Ok(())
    }
}
#[cfg(target_os = "freebsd")]
pub use freebsd::{install, uninstall};

#[cfg(windows)]
mod windows {
    use super::*;

    fn sc(args: &[&str]) -> Done {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        run(&Path::new(&root).join(r"System32\sc.exe").to_string_lossy(), args)
    }

    pub fn install(_: &[u32]) -> Done {
        // Yol tirnak icinde: "Program Files" icindeki bosluk baska bir programi calistirtmasin
        let command = format!("\"{}\" service", exe()?);
        stop();
        if sc(&["query", NAME]).is_ok() {
            sc(&["config", NAME, "binPath=", &command, "start=", "auto"])?;
        } else {
            sc(&["create", NAME, "binPath=", &command, "start=", "auto", "DisplayName=", "Unhush"])?;
        }
        let _ = sc(&["description", NAME, DESC]);
        let _ = sc(&["failure", NAME, "reset=", "60", "actions=", "restart/2000/restart/2000/restart/10000"]);
        sc(&["start", NAME])
    }

    fn stop() {
        if sc(&["stop", NAME]).is_err() {
            return;
        }
        for _ in 0..60 {
            let pipe = Path::new(unhush_core::proto::PIPE);
            if fs::OpenOptions::new().read(true).open(pipe).is_err_and(|e| e.kind() == io::ErrorKind::NotFound) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
    }

    pub fn uninstall() -> Done {
        stop();
        crate::platform::recover();
        crate::console::firewall(false);
        // Motorun surucusu; baska bir program kullaniyorsa Windows durdurmaz
        let _ = sc(&["stop", "WinDivert"]);
        sc(&["delete", NAME])
    }
}
#[cfg(windows)]
pub use windows::{install, uninstall};
