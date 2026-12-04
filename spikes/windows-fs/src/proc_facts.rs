//! Fact 6: git without a console, and what Child::kill ends.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use crate::util::{err_text, one_line, outcome, report, run_bounded, self_exe};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// Does not exist; GitHub answers 401 for unknown repositories to anonymous clients.
const MISSING_REPO: &str =
    "https://github.com/agent-layerz-spike-missing-owner/no-such-repository.git";

fn interesting(stderr: &str) -> String {
    let lines: Vec<&str> = stderr
        .lines()
        .filter(|l| {
            let l = l.to_ascii_lowercase();
            l.contains("credential")
                || l.contains("fatal")
                || l.contains("error")
                || l.contains("remote:")
                || l.contains("prompt")
                || l.contains("no eof")
        })
        .take(12)
        .collect();
    one_line(&lines.join("\n"))
}

pub fn fact6(base: &Path) {
    let (st, out, _) = run_bounded(
        Command::new("git").arg("--version"),
        Duration::from_secs(20),
    );
    report(
        "6.git.version",
        "git --version",
        format!("{st} | {}", one_line(&out)),
    );
    let (st, out, _) = run_bounded(
        Command::new("git").args([
            "config",
            "--show-origin",
            "--show-scope",
            "--get-all",
            "credential.helper",
        ]),
        Duration::from_secs(20),
    );
    report(
        "6.git.credential_helper",
        "git config --show-origin --get-all credential.helper",
        format!("{st} | {}", one_line(&out)),
    );

    let mut v1 = Command::new("git");
    v1.args(["ls-remote", MISSING_REPO])
        .creation_flags(CREATE_NO_WINDOW)
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_TRACE", "1");
    let (st, _, err) = run_bounded(&mut v1, Duration::from_secs(90));
    report(
        "6.ls_remote.no_window_no_prompt",
        "CREATE_NO_WINDOW, GIT_TERMINAL_PROMPT=0, GCM_INTERACTIVE=never, stdin null",
        format!("{st} | {}", interesting(&err)),
    );

    let mut v2 = Command::new("git");
    v2.args(["ls-remote", MISSING_REPO])
        .creation_flags(CREATE_NO_WINDOW)
        .env_remove("GIT_TERMINAL_PROMPT")
        .env_remove("GCM_INTERACTIVE")
        .env("GIT_TRACE", "1");
    let (st, _, err) = run_bounded(&mut v2, Duration::from_secs(30));
    report(
        "6.ls_remote.no_window_only",
        "CREATE_NO_WINDOW only, neither variable set, stdin null",
        format!("{st} | {}", interesting(&err)),
    );

    report(
        "6.after_hang.processes",
        "git, sh and GCM processes left after Child::kill of the hung git",
        leftovers(),
    );
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "git-credential-manager.exe"])
        .output();

    for (label, key, value) in [
        ("only_gcm_interactive", "GCM_INTERACTIVE", "never"),
        ("only_terminal_prompt", "GIT_TERMINAL_PROMPT", "0"),
    ] {
        let mut v = Command::new("git");
        v.args(["ls-remote", MISSING_REPO])
            .creation_flags(CREATE_NO_WINDOW)
            .env_remove("GIT_TERMINAL_PROMPT")
            .env_remove("GCM_INTERACTIVE")
            .env(key, value)
            .env("GIT_TRACE", "1");
        let (st, _, err) = run_bounded(&mut v, Duration::from_secs(30));
        report(
            &format!("6.ls_remote.{label}"),
            &format!("CREATE_NO_WINDOW and only {key}={value}, stdin null"),
            format!("{st} | {}", interesting(&err)),
        );
        report(
            &format!("6.ls_remote.{label}.processes"),
            "git, sh and GCM processes left",
            leftovers(),
        );
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "git-credential-manager.exe"])
            .output();
    }

    let mut v3 = Command::new("git");
    v3.args(["ls-remote", MISSING_REPO])
        .creation_flags(CREATE_NO_WINDOW)
        .env_clear();
    for key in [
        "PATH",
        "SystemRoot",
        "TEMP",
        "TMP",
        "USERPROFILE",
        "LOCALAPPDATA",
        "APPDATA",
        "HOME",
    ] {
        if let Some(v) = std::env::var_os(key) {
            v3.env(key, v);
        }
    }
    v3.env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env("GIT_TRACE", "1");
    let (st, _, err) = run_bounded(&mut v3, Duration::from_secs(90));
    report(
        "6.ls_remote.cleared_env",
        "env_clear plus PATH, SystemRoot, TEMP, TMP, USERPROFILE, LOCALAPPDATA, APPDATA, HOME and the two variables",
        format!("{st} | {}", interesting(&err)),
    );

    tree_case(base, "child_kill");
    tree_case(base, "taskkill_tree");
}

fn read_beat(p: &Path) -> Option<u32> {
    fs::read_to_string(p)
        .ok()
        .and_then(|s| s.trim().parse().ok())
}

fn tree_case(base: &Path, how: &str) {
    let hb = base.join(format!("f6-heartbeat-{how}"));
    let mut child = match Command::new(self_exe())
        .arg("tree-child")
        .arg(&hb)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return report(&format!("6.tree.{how}"), "spawn failed", err_text(&e)),
    };
    let Some(stdout) = child.stdout.take() else {
        return report(&format!("6.tree.{how}"), "no stdout", "");
    };
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let _ = reader.read_line(&mut line);
    let gc_pid: Option<u32> = line
        .trim()
        .strip_prefix("GRANDCHILD ")
        .and_then(|s| s.parse().ok());
    thread::sleep(Duration::from_millis(800));
    let ended = if how == "child_kill" {
        outcome(&child.kill())
    } else {
        let o = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &child.id().to_string()])
            .output();
        o.map_or_else(
            |e| err_text(&e),
            |o| {
                format!(
                    "taskkill exit {:?}: {}",
                    o.status.code(),
                    one_line(&String::from_utf8_lossy(&o.stdout))
                )
            },
        )
    };
    let status = child
        .wait()
        .map_or_else(|e| err_text(&e), |s| format!("{:?}", s.code()));
    let n1 = read_beat(&hb);
    thread::sleep(Duration::from_millis(1500));
    let n2 = read_beat(&hb);
    let alive = matches!((n1, n2), (Some(a), Some(b)) if b > a);
    report(
        &format!("6.tree.{how}"),
        "end the direct child | child exit | grandchild heartbeat before -> after 1.5 s | grandchild still running",
        format!("{ended} | {status} | {n1:?} -> {n2:?} | {alive}"),
    );
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut rest = Vec::new();
        let r = reader.read_to_end(&mut rest);
        let _ = tx.send(r.is_ok());
    });
    let pipe = match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(_) => "EOF: nothing holds the child's stdout any more".to_owned(),
        Err(_) => {
            "still blocked after 3 s: the grandchild holds the child's stdout pipe".to_owned()
        }
    };
    report(
        &format!("6.tree.{how}.pipe"),
        "read the child's stdout to EOF after ending it",
        pipe,
    );
    if let Some(pid) = gc_pid {
        let _ = Command::new("taskkill")
            .args(["/F", "/PID", &pid.to_string()])
            .output();
        let after = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(_) => "EOF after the grandchild was ended".to_owned(),
            Err(_) => "no EOF (already reported above, or still held)".to_owned(),
        };
        report(
            &format!("6.tree.{how}.cleanup"),
            "taskkill /F the grandchild, then the pipe",
            after,
        );
    }
}

/// `tree-child <heartbeat>`: starts a grandchild that inherits stdout, prints its pid, sleeps.
pub fn tree_child_main(args: &[OsString]) {
    let hb = PathBuf::from(args.first().cloned().unwrap_or_default());
    match Command::new(self_exe())
        .arg("tree-grandchild")
        .arg(&hb)
        .spawn()
    {
        Ok(gc) => println!("GRANDCHILD {}", gc.id()),
        Err(e) => println!("GRANDCHILD-FAILED {}", err_text(&e)),
    }
    let _ = std::io::stdout().flush();
    thread::sleep(Duration::from_secs(120));
}

/// `tree-grandchild <heartbeat>`: writes a rising counter every 100 ms for 60 s.
pub fn tree_grandchild_main(args: &[OsString]) {
    let hb = PathBuf::from(args.first().cloned().unwrap_or_default());
    let start = Instant::now();
    let mut i: u32 = 0;
    while start.elapsed() < Duration::from_secs(60) {
        let _ = fs::write(&hb, i.to_string());
        i += 1;
        thread::sleep(Duration::from_millis(100));
    }
    let mut sink = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut sink);
}

/// Image names and pids of git, sh and GCM processes, from tasklist.
fn leftovers() -> String {
    match Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
    {
        Ok(o) => {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            let rows: Vec<String> = text
                .lines()
                .filter(|l| {
                    let l = l.to_ascii_lowercase();
                    l.starts_with("\"git")
                        || l.starts_with("\"sh.exe")
                        || l.starts_with("\"bash.exe")
                })
                .map(|l| l.split(',').take(2).collect::<Vec<_>>().join(" "))
                .collect();
            if rows.is_empty() {
                "none".to_owned()
            } else {
                rows.join("; ")
            }
        }
        Err(e) => err_text(&e),
    }
}
