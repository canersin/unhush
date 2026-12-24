//! Kotlin'deki `app.unhush.Native` nesnesinin karsiligi.
use crate::{
    bridge::{engine_for, palettes, preview, Act, App, UPDATE},
    root::{self, Root},
};
use jni::{
    objects::{GlobalRef, JClass, JObject, JString},
    sys::{jboolean, jint},
    JNIEnv, JavaVM,
};
use std::{
    ffi::{c_int, c_uchar, c_uint},
    io,
    net::IpAddr,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering::SeqCst},
        Mutex, MutexGuard, OnceLock,
    },
    thread::JoinHandle,
};
use unhush_core::{
    backend::World,
    model::{issue_url, problem_report, Settings},
    net,
    proto::{Request, Response, GATE},
    strategy, transfer, update,
};
use unhush_service::{platform::Host, relay, Embedded};

struct Env {
    /// Uygulamanin acilmis `lib*.so` dosyalari
    files: PathBuf,
    embedded: Embedded,
}

static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
static ENV: OnceLock<Env> = OnceLock::new();
static APP: Mutex<Option<App>> = Mutex::new(None);
static ROOT: Mutex<Option<Root>> = Mutex::new(None);
/// VPN tuneli kurulu olmali
static TUNNEL: AtomicBool = AtomicBool::new(false);

/// Root'suz mod: servis uygulamanin icinde
struct Inside;

impl World for Inside {
    fn lanes(&self) -> u8 {
        net::lanes()
    }
    fn call(&self, request: &Request) -> io::Result<Response> {
        ENV.get().ok_or(io::ErrorKind::NotFound)?.embedded.call(request)
    }
}

/// Arayuze "durum degisti" der; durumu o sorar.
fn changed() {
    let Some((vm, class)) = JAVA.get() else { return };
    if let Ok(mut env) = vm.attach_current_thread() {
        let class: &JClass = class.as_obj().into();
        if env.call_static_method(class, "changed", "()V", &[]).is_err() {
            let _ = env.exception_clear();
        }
    }
}

fn app() -> MutexGuard<'static, Option<App>> {
    APP.lock().unwrap_or_else(|e| e.into_inner())
}

fn build(settings: Settings) -> Option<App> {
    let env = ENV.get()?;
    strategy::set_engine(engine_for(settings.root));
    let mut root = ROOT.lock().unwrap_or_else(|e| e.into_inner());
    if settings.root {
        let new = Root::new(&env.files);
        *root = Some(new.clone());
        Some(App::new(settings, changed, new))
    } else {
        *root = None; // boru kapanir, root servisi temizlenip cikar
        Some(App::new(settings, changed, Inside))
    }
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

fn give<'a>(env: &JNIEnv<'a>, s: String) -> JString<'a> {
    env.new_string(s).unwrap_or_else(|_| JObject::null().into())
}

/// Bizde olmasa Android, bagli tunel kitapligininkini bulup cagirir; o da kendi Java sinifini arayip coker.
#[no_mangle]
extern "system" fn JNI_OnLoad(_: *mut jni::sys::JavaVM, _: *mut std::ffi::c_void) -> jint {
    jni::sys::JNI_VERSION_1_6
}

/// `dir`: ayarlarin yeri, `files`: motorlarin yeri, `dynamic`: telefonda Material You var, `updates`: yeni surum aranir
#[no_mangle]
extern "system" fn Java_app_unhush_Native_init(mut env: JNIEnv, class: JClass, dir: JString, files: JString, dynamic: jboolean, updates: jboolean) {
    let (dir, files) = (PathBuf::from(text(&mut env, &dir)), PathBuf::from(text(&mut env, &files)));
    let (Ok(vm), Ok(class)) = (env.get_java_vm(), env.new_global_ref(class)) else { return };
    if JAVA.set((vm, class)).is_err() {
        return;
    }
    // Ortak kod ayar klasorunu buradan bulur. Baska is parcacigi henuz baslamadi.
    std::env::set_var("XDG_CONFIG_HOME", &dir);
    strategy::set_engine(engine_for(false));
    let first = Settings::dir().is_some_and(|d| !d.join("settings.json").exists());
    let mut settings = Settings::load();
    if first && dynamic != 0 {
        settings.theme_palette = "System".into();
    }
    let active = |on| {
        TUNNEL.store(on, SeqCst);
        changed();
    };
    let host = Host { dir: dir.join("service"), active: Box::new(active) };
    let _ = ENV.set(Env { embedded: Embedded::start(host, files.clone()), files });
    *app() = build(settings);
    if updates != 0 {
        update::clean();
        update::watch(|v| {
            let _ = UPDATE.set(v);
            changed();
        });
    }
}

/// Durum (JSON). Bekleyen olaylari da isler.
#[no_mangle]
extern "system" fn Java_app_unhush_Native_state<'a>(env: JNIEnv<'a>, _: JClass) -> JString<'a> {
    let mut guard = app();
    let Some(a) = guard.as_mut() else { return give(&env, "{}".into()) };
    if a.tick() {
        let _ = a.settings.save();
    }
    let state = a.state(TUNNEL.load(SeqCst)).to_string();
    drop(guard);
    give(&env, state)
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_act(mut env: JNIEnv, _: JClass, request: JString) {
    if let (Ok(act), Some(a)) = (serde_json::from_str::<Act>(&text(&mut env, &request)), app().as_mut()) {
        a.act(act);
    }
    changed();
}

/// Root modu ile VPN modu arasinda gecis; calisan kapanir. Root izni yoksa hicbir sey degismez, false doner.
/// Root yoneticisinin sorusu yanitlanana kadar bekleyebilir.
#[no_mangle]
extern "system" fn Java_app_unhush_Native_mode(_: JNIEnv, _: JClass, root: jboolean) -> jboolean {
    if root != 0 && !root::granted() {
        return 0;
    }
    let mut guard = app();
    let Some(mut settings) = guard.take().map(|a| a.settings) else { return 0 };
    let _ = Inside.call(&Request::Stop);
    settings.root = root != 0;
    let _ = settings.save();
    *guard = build(settings);
    drop(guard);
    changed();
    1
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_retryRoot(_: JNIEnv, _: JClass) {
    if let Some(r) = &*ROOT.lock().unwrap_or_else(|e| e.into_inner()) {
        r.retry();
    }
}

/// Bagli agin DNS sunuculari, virgulle
#[no_mangle]
extern "system" fn Java_app_unhush_Native_network(mut env: JNIEnv, _: JClass, dns: JString) {
    let servers: Vec<IpAddr> = text(&mut env, &dns).split(',').filter_map(|s| s.split('%').next()?.trim().parse().ok()).collect();
    *relay::NETWORK_DNS.lock().unwrap_or_else(|e| e.into_inner()) = servers;
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_report<'a>(env: JNIEnv<'a>, _: JClass) -> JString<'a> {
    let report = app().as_ref().map(|a| problem_report(&a.settings, &a.model)).unwrap_or_default();
    give(&env, report)
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_issue<'a>(env: JNIEnv<'a>, _: JClass) -> JString<'a> {
    let url = app().as_ref().map(|a| issue_url(&problem_report(&a.settings, &a.model), a.settings.lang)).unwrap_or_default();
    give(&env, url)
}

/// Calisan ayar, baskasina verilecek kod olarak
#[no_mangle]
extern "system" fn Java_app_unhush_Native_export<'a>(env: JNIEnv<'a>, _: JClass) -> JString<'a> {
    let code = app().as_ref().map(|a| transfer::export(&a.settings)).unwrap_or_default();
    give(&env, code)
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_preview<'a>(mut env: JNIEnv<'a>, _: JClass, code: JString) -> JString<'a> {
    let code = text(&mut env, &code);
    let what = app().as_ref().map(|a| preview(&code, &a.settings).to_string()).unwrap_or_else(|| "null".into());
    give(&env, what)
}

/// Yeni surumu uygulamanin kendi klasorune indirir ve ozetini dogrular; ilerleme durumda gorunur.
#[no_mangle]
extern "system" fn Java_app_unhush_Native_download(_: JNIEnv, _: JClass) {
    update::download(changed);
    changed();
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_palettes<'a>(env: JNIEnv<'a>, _: JClass) -> JString<'a> {
    let list = app().as_ref().map(|a| palettes(&a.settings).to_string()).unwrap_or_else(|| "[]".into());
    give(&env, list)
}

#[link(name = "hev-socks5-tunnel")]
extern "C" {
    fn hev_socks5_tunnel_main_from_str(config: *const c_uchar, len: c_uint, tun: c_int) -> c_int;
    fn hev_socks5_tunnel_quit();
}

static RUNNING: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Tuneldeki trafigi SOCKS kapimiza tasir. `fd` Kotlin'indir; `tunnelStop` donene kadar acik kalmali.
#[no_mangle]
extern "system" fn Java_app_unhush_Native_tunnelStart(_: JNIEnv, _: JClass, fd: jint, mtu: jint) {
    let mut running = RUNNING.lock().unwrap_or_else(|e| e.into_inner());
    if running.is_some() {
        return;
    }
    let config = format!(
        "tunnel:\n  mtu: {mtu}\nsocks5:\n  port: {GATE}\n  address: 127.0.0.1\n  udp: 'udp'\nmisc:\n  task-stack-size: 81920\n  connect-timeout: 15000\n"
    );
    *running = std::thread::Builder::new()
        .name("tunnel".into())
        .spawn(move || {
            // Guvenli: metin cagri boyunca yasar
            unsafe { hev_socks5_tunnel_main_from_str(config.as_ptr(), config.len() as c_uint, fd) };
        })
        .ok();
}

#[no_mangle]
extern "system" fn Java_app_unhush_Native_tunnelStop(_: JNIEnv, _: JClass) {
    if let Some(t) = RUNNING.lock().unwrap_or_else(|e| e.into_inner()).take() {
        // Tunel yeni basliyorsa ilk istek kaybolabilir
        while !t.is_finished() {
            unsafe { hev_socks5_tunnel_quit() };
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = t.join();
    }
}
