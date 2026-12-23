//! Linux ve macOS: yerel soket. Karsi tarafin kullanici kimligi cekirdekten okunur.
use crate::{engine::Msg, platform, Options};
use std::{
    fs, io,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    sync::mpsc::{self, Sender},
    thread,
    time::Duration,
};
use unhush_core::proto::{self, Response, ServiceError};

pub fn run(options: Options) -> io::Result<()> {
    let path = proto::socket();
    if UnixStream::connect(&path).is_ok() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "servis zaten calisiyor"));
    }
    platform::create_run_dir(path.parent().unwrap_or(&path))?;
    let _ = fs::remove_file(&path);
    let listener = UnixListener::bind(&path)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(platform::SOCKET_MODE))?;

    let (tx, inbox) = mpsc::channel();
    let mut signals = signal_hook::iterator::Signals::new([libc::SIGTERM, libc::SIGINT, libc::SIGHUP])?;
    let stop = tx.clone();
    thread::spawn(move || {
        if signals.forever().next().is_some() {
            let _ = stop.send(Msg::Shutdown);
        }
    });
    let mut allow = platform::allowed_users();
    allow.extend(&options.allow);
    let own = tx.clone();
    thread::spawn(move || {
        for peer in listener.incoming().flatten() {
            if peer_uid(&peer).is_some_and(|uid| uid == 0 || uid == unsafe { libc::geteuid() } || allow.contains(&uid)) {
                let tx = tx.clone();
                thread::spawn(move || answer(peer, tx));
            }
        }
    });
    crate::engine::serve(&options, own, inbox);
    fs::remove_file(path)
}

fn answer(peer: UnixStream, tx: Sender<Msg>) {
    let _ = peer.set_read_timeout(Some(Duration::from_secs(5)));
    let _ = peer.set_write_timeout(Some(Duration::from_secs(5)));
    let response: Response = match proto::read(&peer) {
        Ok(request) => {
            let (reply, wait) = mpsc::channel();
            if tx.send(Msg::Request { request, adapting: None, reply }).is_err() {
                return;
            }
            let Ok(r) = wait.recv() else { return };
            r
        }
        Err(e) if e.kind() == io::ErrorKind::InvalidData => Err(ServiceError::BadRequest),
        Err(_) => return,
    };
    let _ = proto::write(&peer, &response);
}

#[cfg(target_os = "linux")]
fn peer_uid(s: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;
    let mut cred = libc::ucred { pid: 0, uid: u32::MAX, gid: u32::MAX };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // Guvenli: cred ve len yerelde, boyutlari dogru
    let r = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) };
    (r == 0).then_some(cred.uid)
}

#[cfg(target_os = "macos")]
fn peer_uid(s: &UnixStream) -> Option<u32> {
    use std::os::fd::AsRawFd;
    let (mut uid, mut gid) = (0, 0);
    // Guvenli: iki isaretci de yerel degiskenlere
    (unsafe { libc::getpeereid(s.as_raw_fd(), &mut uid, &mut gid) } == 0).then_some(uid)
}
