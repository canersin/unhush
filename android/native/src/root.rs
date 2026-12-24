//! Root modu: yetkili servis `su` ile baslar ve borularindan satir satir JSON konusur.
//! Uygulama kapaninca borular da kapanir; servis kurallarini silip cikar.
use std::{
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, ChildStdout, Command, Stdio},
    sync::{Arc, Mutex},
};
use unhush_core::{
    backend::World,
    net,
    proto::{Request, Response},
};

/// Root izni gercekten verilmis mi. Root yoneticisi sorarsa yaniti bekler.
pub fn granted() -> bool {
    is_root("su")
}

fn is_root(su: &str) -> bool {
    let out = Command::new(su).args(["-c", "id -u"]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    out.is_ok_and(|o| o.status.success() && o.stdout.trim_ascii() == b"0")
}

enum Link {
    Idle,
    Open(Child, ChildStdin, BufReader<ChildStdout>),
    /// Izin verilmedi ya da root yok: kullanici istemeden yeniden sorulmaz
    Refused,
}

#[derive(Clone)]
pub struct Root {
    /// Uygulamanin acilmis `lib*.so` dosyalari
    files: PathBuf,
    su: &'static str,
    link: Arc<Mutex<Link>>,
}

impl Root {
    pub fn new(files: &Path) -> Self {
        Self { files: files.into(), su: "su", link: Arc::new(Mutex::new(Link::Idle)) }
    }

    /// Kullanici "yeniden dene" dedi
    pub fn retry(&self) {
        let mut link = self.link.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*link, Link::Refused) {
            *link = Link::Idle;
        }
    }

    fn open(&self) -> io::Result<Link> {
        let dir = self.files.display().to_string();
        if dir.contains('\'') {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let command = format!("exec '{dir}/libunhush-service.so' stdio --engine '{dir}'");
        let mut child = Command::new(self.su).args(["-c", &command]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (stdin, stdout) = (child.stdin.take(), child.stdout.take());
        Ok(Link::Open(child, stdin.ok_or(io::ErrorKind::BrokenPipe)?, BufReader::new(stdout.ok_or(io::ErrorKind::BrokenPipe)?)))
    }
}

fn talk(to: &mut ChildStdin, from: &mut BufReader<ChildStdout>, request: &Request) -> io::Result<Response> {
    let mut line = serde_json::to_vec(request)?;
    line.push(b'\n');
    to.write_all(&line)?;
    to.flush()?;
    let mut answer = String::new();
    if from.read_line(&mut answer)? == 0 {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    Ok(serde_json::from_str(&answer)?)
}

impl World for Root {
    fn lanes(&self) -> u8 {
        net::lanes()
    }
    fn call(&self, request: &Request) -> io::Result<Response> {
        let mut link = self.link.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*link, Link::Idle) {
            *link = self.open().unwrap_or(Link::Refused);
        }
        let Link::Open(child, to, from) = &mut *link else { return Err(io::ErrorKind::PermissionDenied.into()) };
        let answer = talk(to, from, request);
        if answer.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            *link = Link::Refused;
        }
        answer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_real_root_answer_counts() {
        assert!(!is_root("/yok/su"));
        assert!(!is_root("false"), "yonetici reddetti");
        assert!(!is_root("sh"), "komut calisti ama root degil");
    }

    #[test]
    fn a_missing_su_is_asked_only_once() {
        let r = Root { su: "/yok/su", ..Root::new(Path::new("/data/app/x")) };
        assert!(r.call(&Request::Status).is_err());
        assert!(matches!(*r.link.lock().unwrap(), Link::Refused));
        r.retry();
        assert!(matches!(*r.link.lock().unwrap(), Link::Idle));
    }
}
