//! Arayuz (Kotlin) ile ortak cekirdek arasindaki kopru. Arayuz `state` ile okur, `act` ile ister; is kurallari burada ve `core`dadir.
pub mod bridge;
#[cfg(target_os = "android")]
mod jni;
pub mod root;
