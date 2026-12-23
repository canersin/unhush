//! Tunel kitapligi (hev-socks5-tunnel) `packaging/android/build-native.sh` ile derlenir.
fn main() {
    println!("cargo:rerun-if-env-changed=UNHUSH_HEV");
    if let Ok(dir) = std::env::var("UNHUSH_HEV") {
        println!("cargo:rustc-link-search=native={dir}");
    }
}
