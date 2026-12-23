//! Bekci: servis cokse ya da oldurulse bile ag ayarlarini geri alan kucuk ikinci surec.
//! Servisle arasindaki boru kapaninca uyanir, temizler ve cikar.
use crate::platform;
use std::{
    fs::File,
    io::Read,
    os::{fd::AsRawFd, unix::process::CommandExt},
    process::{Child, Command, Stdio},
    sync::OnceLock,
    time::Duration,
};

/// Bekci yasadigi surece kilitlidir; kilit cocuk surece gecer, servis olunce acilmaz.
fn lock() -> Option<File> {
    let dir = platform::run_dir();
    platform::create_run_dir(&dir).ok()?;
    let file = File::options().create(true).truncate(false).write(true).open(dir.join("guard.lock")).ok()?;
    (unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(file)
}

/// Oldurulen servisin bekcisi isini bitirsin; yoksa yeni servisin kurdugunu siler (runit hemen yeniden baslatir).
pub fn wait_previous() {
    for _ in 0..100 {
        if lock().is_some() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

pub fn start() {
    static GUARD: OnceLock<Option<Child>> = OnceLock::new();
    GUARD.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        let lock = lock();
        let fd = lock.as_ref().map(|f| f.as_raw_fd());
        let mut c = Command::new(exe);
        c.arg("guard").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null());
        unsafe {
            c.pre_exec(move || {
                if let Some(fd) = fd {
                    libc::fcntl(fd, libc::F_SETFD, 0); // kilit yalniz bu surece gecsin
                }
                Ok(())
            });
        }
        c.spawn().ok()
    });
}

pub fn run() {
    // Servisle ayni anda durdurulsa da isini bitirsin
    unsafe {
        libc::setsid();
        for s in [libc::SIGTERM, libc::SIGINT, libc::SIGHUP] {
            libc::signal(s, libc::SIG_IGN);
        }
    }
    let _ = std::io::stdin().read(&mut [0]);
    platform::recover();
}
