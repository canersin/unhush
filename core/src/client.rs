use crate::proto::{self, Request, Response};
use std::io;

/// Servise bir istek yollar. Err: servise ulasilamadi (kurulu ya da calisir degil).
#[cfg(unix)]
pub fn call(request: &Request) -> io::Result<Response> {
    let s = std::os::unix::net::UnixStream::connect(proto::socket())?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(20)))?;
    proto::write(&s, request)?;
    proto::read(&s)
}

#[cfg(windows)]
pub fn call(request: &Request) -> io::Result<Response> {
    use std::os::windows::fs::OpenOptionsExt;
    const SECURITY_IDENTIFICATION: u32 = 1 << 16; // karsi taraf bizim adimiza islem yapamasin
    const ERROR_PIPE_BUSY: i32 = 231;
    let mut tries = 0;
    let pipe = loop {
        match std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(proto::PIPE) {
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY) && tries < 40 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            r => break r?,
        }
    };
    proto::write(&pipe, request)?;
    proto::read(&pipe)
}
