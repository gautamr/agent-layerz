//! Shared helpers: constants, reporting, handle holders and the bounded process runner.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

pub const FILE_SHARE_READ: u32 = 0x1;
pub const FILE_SHARE_WRITE: u32 = 0x2;
pub const FILE_SHARE_DELETE: u32 = 0x4;
pub const SHARE_RW: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE;
pub const SHARE_ALL: u32 = FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE;
pub const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
pub const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
pub const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
pub const GENERIC_READ: u32 = 0x8000_0000;
pub const GENERIC_WRITE: u32 = 0x4000_0000;
pub const FILE_WRITE_DATA: u32 = 0x2;
pub const FILE_WRITE_ATTRIBUTES: u32 = 0x100;

/// Prints one observation.
pub fn report(id: &str, what: &str, result: impl std::fmt::Display) {
    println!("FACT {id} | {what} | {result}");
    let _ = io::stdout().flush();
}

pub fn err_text(e: &io::Error) -> String {
    let raw = e
        .raw_os_error()
        .map_or_else(|| "none".to_owned(), |n| n.to_string());
    format!(
        "ERR kind={:?} raw={raw} msg={}",
        e.kind(),
        one_line(&e.to_string())
    )
}

pub fn outcome<T>(r: &io::Result<T>) -> String {
    match r {
        Ok(_) => "OK".to_owned(),
        Err(e) => err_text(e),
    }
}

pub fn one_line(s: &str) -> String {
    s.trim().replace("\r\n", " / ").replace('\n', " / ")
}

/// A fresh folder under the temp folder, canonical (so `\\?\C:\...`).
pub fn make_base() -> PathBuf {
    let base = std::env::temp_dir().join(format!("alz-spike-{}", std::process::id()));
    fs::create_dir_all(&base).expect("create the base folder");
    fs::canonicalize(&base).expect("canonicalize the base folder")
}

/// Strips a `\\?\` prefix before a drive letter, for tools that do not take verbatim paths.
pub fn plain(p: &Path) -> PathBuf {
    let s = p.as_os_str().to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        _ => p.to_path_buf(),
    }
}

pub fn open_dir(path: &Path, share: u32, no_follow: bool) -> io::Result<File> {
    let flags = FILE_FLAG_BACKUP_SEMANTICS
        | if no_follow {
            FILE_FLAG_OPEN_REPARSE_POINT
        } else {
            0
        };
    OpenOptions::new()
        .read(true)
        .share_mode(share)
        .custom_flags(flags)
        .open(path)
}

pub fn describe_meta(m: &fs::Metadata) -> String {
    let a = m.file_attributes();
    format!(
        "attrs=0x{a:x} reparse={} is_dir={} is_file={} is_symlink={}",
        a & FILE_ATTRIBUTE_REPARSE_POINT != 0,
        m.is_dir(),
        m.is_file(),
        m.file_type().is_symlink()
    )
}

pub fn handle_meta(f: &File) -> String {
    match f.metadata() {
        Ok(m) => describe_meta(&m),
        Err(e) => err_text(&e),
    }
}

pub fn self_exe() -> PathBuf {
    std::env::current_exe().expect("current_exe")
}

pub fn os(s: impl AsRef<OsStr>) -> OsString {
    s.as_ref().to_os_string()
}

/// Runs the probe's attacker in a separate process; returns its one-line result.
pub fn attack(args: &[OsString]) -> String {
    let out = Command::new(self_exe())
        .arg("attack")
        .args(args)
        .stdin(Stdio::null())
        .output();
    match out {
        Ok(o) => {
            let text = one_line(&String::from_utf8_lossy(&o.stdout));
            if o.status.success() {
                text
            } else {
                format!("{text} (attacker exit {:?})", o.status.code())
            }
        }
        Err(e) => format!("attacker spawn failed: {}", err_text(&e)),
    }
}

/// A separate process that holds one handle until released.
pub struct Holder {
    child: Child,
    stdin: Option<ChildStdin>,
    pub ready: String,
}

impl Holder {
    pub fn start(path: &Path, access: u32, share: u32, flags: u32) -> io::Result<Holder> {
        let mut child = Command::new(self_exe())
            .arg("hold")
            .arg(path)
            .arg(format!("{access:x}"))
            .arg(format!("{share:x}"))
            .arg(format!("{flags:x}"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?;
        let stdin = child.stdin.take();
        let mut line = String::new();
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("no stdout"))?;
        BufReader::new(stdout).read_line(&mut line)?;
        Ok(Holder {
            child,
            stdin,
            ready: line.trim().to_owned(),
        })
    }

    pub fn release(mut self) {
        drop(self.stdin.take());
        let _ = self.child.wait();
    }
}

fn hex_arg(args: &[OsString], i: usize) -> u32 {
    let s = args.get(i).and_then(|a| a.to_str()).unwrap_or("0");
    u32::from_str_radix(s, 16).unwrap_or(0)
}

/// `hold <path> <access> <share> <flags>` (hex): opens, prints READY, waits for stdin EOF.
pub fn hold_main(args: &[OsString]) {
    let path = PathBuf::from(args.first().cloned().unwrap_or_default());
    let access = hex_arg(args, 1);
    let share = hex_arg(args, 2);
    let flags = hex_arg(args, 3);
    let r = OpenOptions::new()
        .access_mode(access)
        .share_mode(share)
        .custom_flags(flags)
        .open(&path);
    println!("READY {}", outcome(&r));
    let _ = io::stdout().flush();
    let mut sink = Vec::new();
    let _ = io::stdin().read_to_end(&mut sink);
    drop(r);
}

/// `write <path>`: writes "x" with std::fs::write and prints the outcome.
pub fn write_main(args: &[OsString]) {
    let path = PathBuf::from(args.first().cloned().unwrap_or_default());
    let r = fs::write(&path, b"x");
    println!("{}", outcome(&r));
}

/// Runs a command with stdin closed and a time limit; ends it with Child::kill when the limit
/// passes. Output is collected as it arrives, so a pipe held open by a descendant still yields
/// what was written. Returns (status text, stdout, stderr); a pipe without EOF 3 s after the
/// child ended is marked.
pub fn run_bounded(cmd: &mut Command, limit: Duration) -> (String, String, String) {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return (
                format!("spawn failed: {}", err_text(&e)),
                String::new(),
                String::new(),
            );
        }
    };
    let (tx, rx) = mpsc::channel::<(usize, Option<Vec<u8>>)>();
    let pipes: [Option<Box<dyn Read + Send>>; 2] = [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ];
    for (i, pipe) in pipes.into_iter().enumerate() {
        if let Some(mut pipe) = pipe {
            let tx = tx.clone();
            thread::spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    match pipe.read(&mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => {
                            let _ = tx.send((i, Some(buf[..n].to_vec())));
                        }
                    }
                }
                let _ = tx.send((i, None));
            });
        }
    }
    drop(tx);
    let mut out: [Vec<u8>; 2] = [Vec::new(), Vec::new()];
    let mut eof = [false, false];
    type Chunks = mpsc::Receiver<(usize, Option<Vec<u8>>)>;
    fn take(rx: &Chunks, wait: Duration, out: &mut [Vec<u8>; 2], eof: &mut [bool; 2]) {
        while let Ok((i, chunk)) = rx.recv_timeout(wait) {
            match chunk {
                Some(c) => out[i].extend(c),
                None => eof[i] = true,
            }
        }
    }
    let status = loop {
        take(&rx, Duration::from_millis(1), &mut out, &mut eof);
        match child.try_wait() {
            Ok(Some(st)) => {
                break format!(
                    "exited code={:?} after {} ms",
                    st.code(),
                    start.elapsed().as_millis()
                );
            }
            Ok(None) if start.elapsed() > limit => {
                let k = child.kill();
                let _ = child.wait();
                break format!(
                    "TIMED OUT after {} ms, Child::kill {}",
                    start.elapsed().as_millis(),
                    outcome(&k)
                );
            }
            Ok(None) => thread::sleep(Duration::from_millis(50)),
            Err(e) => break format!("try_wait failed: {}", err_text(&e)),
        }
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    while !(eof[0] && eof[1]) && Instant::now() < deadline {
        take(&rx, Duration::from_millis(100), &mut out, &mut eof);
    }
    let text = |i: usize| {
        let s = String::from_utf8_lossy(&out[i]).into_owned();
        if eof[i] {
            s
        } else {
            format!("{s}\n<no EOF 3 s after the child ended: a descendant holds the pipe>")
        }
    };
    (status, text(0), text(1))
}
