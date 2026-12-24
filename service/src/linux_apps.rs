//! Uygulama secimi. systemd oturumu her uygulamayi kendi grubunda (cgroup) calistirir; secilen uygulamalarin gruplari
//! nftables kumesine eklenir. Gruplar uygulama acildikca dogar, o yuzden izlenir.
use std::{
    collections::BTreeSet,
    ffi::CString,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Arc, Mutex,
    },
    thread,
};
use unhush_core::apps::is_unit_of;

const ROOT: &str = "/sys/fs/cgroup";

static STOP: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn swap(new: Option<Arc<AtomicBool>>) {
    if let Some(old) = std::mem::replace(&mut *STOP.lock().unwrap_or_else(|e| e.into_inner()), new) {
        old.store(true, SeqCst);
    }
}

/// Izlemeyi birakir.
pub fn stop() {
    swap(None);
}

/// Acik uygulamalari kumeye ekler, sonra acilanlari izler. `add` grubun yolunu kumeye ekler; false: kume artik yok.
pub fn watch(apps: Vec<String>, add: impl Fn(&str) -> bool + Send + 'static) {
    let stop = Arc::new(AtomicBool::new(false));
    swap(Some(stop.clone()));
    let mut known = BTreeSet::new();
    let events = Events::new();
    scan(&apps, &mut known, &add, &events);
    thread::spawn(move || {
        while !stop.load(SeqCst) {
            events.wait();
            if stop.load(SeqCst) || !scan(&apps, &mut known, &add, &events) {
                break;
            }
        }
    });
}

fn scan(apps: &[String], known: &mut BTreeSet<PathBuf>, add: &impl Fn(&str) -> bool, events: &Events) -> bool {
    let mut now = BTreeSet::new();
    let mut alive = true;
    for slice in slices(Path::new(ROOT)) {
        events.add(&slice);
        for unit in dirs(&slice) {
            let mine = unit.file_name().and_then(|n| n.to_str()).is_some_and(|n| !n.contains(['"', '\n']) && apps.iter().any(|a| is_unit_of(n, a)));
            if !mine {
                continue;
            }
            if !known.contains(&unit) {
                let Some(path) = unit.strip_prefix(ROOT).ok().and_then(Path::to_str) else { continue };
                // Grup bu arada kapanmis olabilir: o zaman kume degil uygulama yoktur
                if !add(path) && unit.exists() {
                    alive = false;
                    continue;
                }
            }
            now.insert(unit);
        }
    }
    // Kapanip ayni adla yeniden acilan grup yenidir
    *known = now;
    alive
}

/// Oturumu acik kullanicilarin uygulama dilimleri
fn slices(root: &Path) -> Vec<PathBuf> {
    let users = dirs(&root.join("user.slice")).into_iter();
    users.flat_map(|u| dirs(&u)).map(|manager| manager.join("app.slice")).filter(|s| s.is_dir()).collect()
}

fn dirs(at: &Path) -> Vec<PathBuf> {
    fs::read_dir(at).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
}

/// Yeni grup acilinca hemen uyanmak icin
struct Events(libc::c_int);

impl Events {
    fn new() -> Self {
        Self(unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) })
    }

    /// Ayni klasoru yeniden eklemek zararsizdir.
    fn add(&self, dir: &Path) {
        if let Ok(dir) = CString::new(dir.as_os_str().as_encoded_bytes()) {
            unsafe { libc::inotify_add_watch(self.0, dir.as_ptr(), libc::IN_CREATE) };
        }
    }

    /// En cok bir saniye: yeni bir kullanici oturum acmis da olabilir.
    fn wait(&self) {
        let mut p = libc::pollfd { fd: self.0, events: libc::POLLIN, revents: 0 };
        let ready = unsafe { libc::poll(&mut p, 1, 1000) };
        if ready < 0 || self.0 < 0 {
            thread::sleep(std::time::Duration::from_secs(1));
        }
        let mut junk = [0u8; 4096];
        while unsafe { libc::read(self.0, junk.as_mut_ptr().cast(), junk.len()) } > 0 {}
    }
}

impl Drop for Events {
    fn drop(&mut self) {
        unsafe { libc::close(self.0) };
    }
}
