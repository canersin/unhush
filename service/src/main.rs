#[cfg(not(feature = "vpn"))]
fn main() {
    unhush_service::main();
}

/// `vpn` ile yalniz kutuphane kullanilir.
#[cfg(feature = "vpn")]
fn main() {}
