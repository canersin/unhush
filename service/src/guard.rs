//! Bekci: servis cokse ya da oldurulse bile ag ayarlarini geri alan kucuk ikinci surec.
//! Servisle arasindaki boru kapaninca uyanir, temizler ve cikar.
use crate::platform;
use std::{
    io::Read,
    process::{Child, Command, Stdio},
    sync::OnceLock,
};

pub fn start() {
    static GUARD: OnceLock<Option<Child>> = OnceLock::new();
    GUARD.get_or_init(|| {
        let exe = std::env::current_exe().ok()?;
        Command::new(exe).arg("guard").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().ok()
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
