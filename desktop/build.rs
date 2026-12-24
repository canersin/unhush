/// Windows'ta kisayol, gorev cubugu ve gorev yoneticisi simgeyi exe'nin icinden okur.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    embed_resource::compile("assets/windows.rc", embed_resource::NONE).manifest_required().expect("simge eklenemedi");
}
