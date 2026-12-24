//! Windows: winws2 + WinDivert. LocalSystem hizmeti olarak calisir, yalniz bu bilgisayardaki oturumlar
//! adli boru uzerinden komut verebilir.
use crate::{
    engine::{self, Log, Msg},
    Options,
};
use std::{
    fs::{self, File},
    io,
    os::windows::io::{AsRawHandle, FromRawHandle},
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{
        mpsc::{self, Sender},
        OnceLock,
    },
    thread,
    time::Duration,
};
use unhush_core::{
    config::EngineConfig,
    net,
    proto::{self, Response, ServiceError},
    strategy::VOICE,
};
use windows_service::{
    define_windows_service,
    service::{ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus, ServiceType},
    service_control_handler::{self, ServiceControlHandlerResult},
    service_dispatcher,
};
use windows_sys::Win32::{
    Foundation::{GetLastError, LocalFree, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE},
    Security::{
        Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1},
        SECURITY_ATTRIBUTES,
    },
    Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX},
    System::{
        JobObjects::{
            AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
            JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        },
        Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT},
        Threading::CREATE_NO_WINDOW,
    },
};

pub const ENGINE: &str = "winws2.exe";
pub const SERVICE_NAME: &str = "unhush";

pub fn state_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("ProgramData").unwrap_or_else(|| r"C:\ProgramData".into())).join("unhush")
}

pub fn run_dir() -> PathBuf {
    state_dir()
}

pub fn create_run_dir(dir: &Path) -> io::Result<()> {
    fs::create_dir_all(dir)
}

/// Is nesnesi servisle birlikte motoru da kapatir: geride bir sey kalmaz.
pub fn recover() {
    // Bilgisayar DNS geri alinmadan kapanmis olabilir
    secure_dns(false);
}

pub const LANES: u8 = net::LANES;

/// Deneme motoru yalniz kendi yerel kapi araligindaki baglantilari yakalar. winws2 bunu oteki suzgeclerine VE ile ekler.
fn lane_filter(lane: u8) -> String {
    let ports = net::lane_ports(lane);
    let (first, last) = (ports.start(), ports.end());
    format!("(outbound and tcp.SrcPort >= {first} and tcp.SrcPort <= {last}) or (inbound and tcp.DstPort >= {first} and tcp.DstPort <= {last})")
}

pub fn arguments(c: &mut Command, lua: &dyn Fn(&str) -> String, config: &EngineConfig, lane: u8) {
    c.arg(format!("--wf-tcp-out={}", config.tcp_ports));
    if lane > 0 {
        c.arg(format!("--wf-raw-filter={}", lane_filter(lane)));
    }
    if config.voice {
        c.arg(format!("--wf-udp-out={}", config.udp_ports));
    }
    for file in ["zapret-lib.lua", "zapret-antidpi.lua", "zapret-gui.lua"] {
        c.arg(format!("--lua-init=@{}", lua(file)));
    }
    if let Some((only, apps)) = config.app_filter() {
        // Ilk eslesen profil gecerlidir: dokunulmayacak uygulamalar basta, islemi olmayan bos profillere takilir.
        // Unhush'in kendi denemeleri "yalniz bunlar"da da motordan gecmelidir.
        let own = ["unhush.exe", "unhush-app.exe", "unhush-service.exe"].map(String::from);
        let list: Vec<_> = apps.iter().chain(own.iter().filter(|_| only)).cloned().collect();
        let file = run_dir().join("apps.txt");
        let _ = fs::remove_file(&file); // yazilamazsa motor eski listeyle calismasin, acilmasin
        let _ = fs::write(&file, list.join("\n") + "\n");
        c.arg(format!("--applist=apps:@{}", file.display().to_string().replace('\\', "/")));
        c.arg("--filter-applist=apps");
        if only {
            c.args(["--filter-applist-neg=1", "--new", "--filter-app-status=unknown"]);
        }
        c.arg("--new");
    }
    c.arg(format!("--filter-tcp={}", config.tcp_ports));
}

pub use crate::engine::zapret_method as method;

/// Yalniz Android'in VPN tuneli icin
pub fn active(_: bool) {}

pub fn voice_arguments(c: &mut Command, config: &EngineConfig) {
    if config.voice {
        c.arg("--new").arg(format!("--filter-udp={}", config.udp_ports)).args(VOICE.split(' '));
    }
}

pub fn before_spawn(c: &mut Command) {
    use std::os::windows::process::CommandExt;
    c.creation_flags(CREATE_NO_WINDOW);
}

/// Motoru, servis kapaninca (cokse bile) kapanan bir is nesnesine koyar.
pub fn after_spawn(child: &Child) {
    static JOB: OnceLock<usize> = OnceLock::new();
    let job = *JOB.get_or_init(|| unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const info).cast(), size_of_val(&info) as u32);
        job as usize
    });
    unsafe { AssignProcessToJobObject(job as HANDLE, child.as_raw_handle()) };
}

/// winws2 WinDivert'i actiktan sonra bunu yazar.
pub fn ready(_: &Child, log: &Log, _lane: u8) -> bool {
    log.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|l| l.contains("capture is started"))
}

pub fn terminate(child: &mut Child) {
    let _ = child.kill();
}

/// WinDivert'i winws2 kendisi acip kapatir.
/// Kurallari baskasi silebilir mi: yalniz Linux'ta
pub fn attached() -> bool {
    true
}

pub fn attach(_: &EngineConfig, _temporary: bool) -> Result<(), String> {
    Ok(())
}

pub fn detach() {}

fn dns_backup() -> PathBuf {
    state_dir().join("dns-backup.json")
}

/// Etkin baglantilarin DNS'ini Cloudflare yapar ve sifreli sorulmasini (Windows'un kendi DoH'u) acar.
/// Eski degerler bagdastirici GUID'i ile yedeklenir: ifIndex yeniden baslatmada degisebilir.
const DNS_ON: &str = r"
$ErrorActionPreference = 'SilentlyContinue'
$v4 = @('1.1.1.1','1.0.0.1')
$v6 = @('2606:4700:4700::1111','2606:4700:4700::1001')
foreach ($s in ($v4 + $v6)) {
  $set = @{ServerAddress = $s; DohTemplate = 'https://cloudflare-dns.com/dns-query'; AllowFallbackToUdp = $true; AutoUpgrade = $true}
  if (Get-DnsClientDohServerAddress -ServerAddress $s) { Set-DnsClientDohServerAddress @set | Out-Null }
  else { Add-DnsClientDohServerAddress @set | Out-Null }
}
$r = @(foreach ($a in (Get-NetAdapter | Where-Object Status -eq 'Up')) {
  $g = [string]$a.InterfaceGuid
  $o4 = [string](Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\$g).NameServer
  $o6 = [string](Get-ItemProperty HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces\$g).NameServer
  if ($o4 -eq ($v4 -join ',')) { continue }
  [pscustomobject]@{ g = $g; v4 = $o4; v6 = $o6 }
  Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses $v4
  Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses $v6
})
Clear-DnsClientCache
'BACKUP=' + (ConvertTo-Json -InputObject $r -Compress)
";

/// Yedegi ortam degiskeninden okur: betige metin karistirilmaz.
const DNS_OFF: &str = r"
$ErrorActionPreference = 'SilentlyContinue'
foreach ($x in ($env:UNHUSH_BACKUP | ConvertFrom-Json)) {
  $a = Get-NetAdapter -IncludeHidden | Where-Object { [string]$_.InterfaceGuid -eq $x.g }
  if (-not $a) { continue }
  Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ResetServerAddresses
  foreach ($old in @($x.v4, $x.v6)) {
    $l = @(([string]$old -split '[,\s]+') | Where-Object { $_ })
    if ($l.Count -gt 0) { Set-DnsClientServerAddress -InterfaceIndex $a.ifIndex -ServerAddresses $l }
  }
}
Clear-DnsClientCache
'RESTORED'
";

fn powershell(script: &str, backup: &str) -> String {
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut c = Command::new(PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"));
    c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).env("UNHUSH_BACKUP", backup);
    before_spawn(&mut c);
    c.output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

pub fn secure_dns(on: bool) {
    type Backup = Vec<serde_json::Value>;
    let saved: Backup = fs::read(dns_backup()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if on {
        let out = powershell(DNS_ON, "");
        let new: Backup = out.lines().find_map(|l| serde_json::from_str(l.strip_prefix("BACKUP=")?).ok()).unwrap_or_default();
        // Ilk yedek asil olandir; sonradan baglanan bagdastiricilar eklenir
        let mut all = saved;
        for n in new {
            if !all.iter().any(|o| o["g"] == n["g"]) {
                all.push(n);
            }
        }
        if !all.is_empty() {
            let _ = fs::create_dir_all(state_dir()).and_then(|_| fs::write(dns_backup(), serde_json::to_vec(&all)?));
        }
    } else if !saved.is_empty() && powershell(DNS_OFF, &serde_json::to_string(&saved).unwrap_or_default()).contains("RESTORED") {
        let _ = fs::remove_file(dns_backup());
    }
}

pub fn run(options: Options) -> io::Result<()> {
    let (tx, inbox) = mpsc::channel();
    listen(tx.clone())?;
    engine::serve(&options, tx, inbox);
    Ok(())
}

// ---------------------------------------------------------------- adli boru

/// Ag uzerinden baglanan yok; SYSTEM ve yoneticiler tam, oturum acmis kullanici okuma/yazma.
const ACCESS: &str = "D:P(D;;GA;;;NU)(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

fn create_pipe(first: bool) -> io::Result<File> {
    unsafe {
        let mut descriptor = std::ptr::null_mut();
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(ACCESS).as_ptr(), SDDL_REVISION_1, &mut descriptor, std::ptr::null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let security = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor, bInheritHandle: 0 };
        // Ilk kopyada: ayni adi baskasi onceden acmissa hata ver
        let mode = PIPE_ACCESS_DUPLEX | if first { FILE_FLAG_FIRST_PIPE_INSTANCE } else { 0 };
        let h = CreateNamedPipeW(
            wide(proto::PIPE).as_ptr(),
            mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            16,
            65536,
            65536,
            0,
            &security,
        );
        let error = io::Error::last_os_error();
        LocalFree(descriptor);
        if h == INVALID_HANDLE_VALUE {
            Err(error)
        } else {
            Ok(File::from_raw_handle(h))
        }
    }
}

fn listen(tx: Sender<Msg>) -> io::Result<()> {
    let mut pipe = create_pipe(true)?;
    thread::spawn(move || loop {
        let connected = unsafe { ConnectNamedPipe(pipe.as_raw_handle(), std::ptr::null_mut()) != 0 || GetLastError() == ERROR_PIPE_CONNECTED };
        // Sonraki istemci beklemesin: yeni kopya, eskisi yanitlanmadan acilir
        let next = loop {
            match create_pipe(false) {
                Ok(p) => break p,
                Err(_) => thread::sleep(Duration::from_millis(200)), // 16 kopya da mesgul
            }
        };
        let peer = std::mem::replace(&mut pipe, next);
        if connected {
            let tx = tx.clone();
            thread::spawn(move || answer(peer, tx));
        }
    });
    Ok(())
}

fn answer(peer: File, tx: Sender<Msg>) {
    let response: Response = match proto::read(&peer) {
        Ok(request) => {
            let Ok(r) = engine::ask(&tx, request, None) else { return };
            r
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(ServiceError::BadRequest),
        Err(_) => return,
    };
    if proto::write(&peer, &response).is_ok() {
        unsafe {
            FlushFileBuffers(peer.as_raw_handle()); // yanit okunmadan boru kapanmasin
            DisconnectNamedPipe(peer.as_raw_handle());
        }
    }
}

// ---------------------------------------------------------------- Windows hizmeti

define_windows_service!(ffi_service_main, service_main);

pub fn run_as_service() -> io::Result<()> {
    service_dispatcher::start(SERVICE_NAME, ffi_service_main).map_err(io::Error::other)
}

fn service_main(_: Vec<std::ffi::OsString>) {
    let (tx, inbox) = mpsc::channel();
    let stop = tx.clone();
    let handler = move |control| match control {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = stop.send(Msg::Shutdown);
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    };
    let Ok(status) = service_control_handler::register(SERVICE_NAME, handler) else { return };
    let report = |state, code| {
        let _ = status.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: if state == ServiceState::Running {
                ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN
            } else {
                ServiceControlAccept::empty()
            },
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: Duration::from_secs(5),
            process_id: None,
        });
    };
    let engine = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("engine"))).unwrap_or_default();
    if let Err(e) = listen(tx.clone()) {
        return report(ServiceState::Stopped, e.raw_os_error().unwrap_or(1) as u32);
    }
    report(ServiceState::Running, 0);
    engine::serve(&Options { engine, allow: vec![] }, tx, inbox);
    report(ServiceState::Stopped, 0);
}

/// Her motor kendi suzgeciyle acilir, ayrica kural gerekmez
pub fn attach_lanes(_: &EngineConfig, _: u8) -> Result<(), String> {
    Ok(())
}
