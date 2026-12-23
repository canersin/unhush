//! Root olarak calisan servise (Linux, FreeBSD) root disinda kimler komut verebilir.
use crate::platform::state_dir;
use std::{fs, io, os::unix::fs::PermissionsExt, path::Path};

/// Kimin komut verebilecegini soketin karsi tarafindaki kullanici kimligi belirler
pub const SOCKET_MODE: u32 = 0o666;

pub fn allowed_users() -> Vec<u32> {
    fs::read(state_dir().join("users.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn allow_users(new: &[u32]) -> io::Result<()> {
    let mut all = allowed_users();
    all.extend(new);
    all.sort();
    all.dedup();
    fs::create_dir_all(state_dir())?;
    fs::write(state_dir().join("users.json"), serde_json::to_vec(&all)?)
}

/// Herkes okuyabilir: motor yetkisini biraktiktan sonra listeleri okur.
pub fn create_run_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))
}
