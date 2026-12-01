//! Waiting for processes to be gone, for tests that end a process and what it started.

use std::thread;
use std::time::{Duration, Instant};

use rustix::io::Errno;
use rustix::process::{Pid, test_kill_process};

/// How long [`process_is_gone_within`] waits between two looks.
const LOOK_EVERY: Duration = Duration::from_millis(20);

/// Whether the process `pid` no longer exists, or stops existing within `patience`.
///
/// A process that was killed is not gone at the instant the signal is sent: it is a zombie until
/// its parent, or the system's first process for an orphan, collects it, and a zombie still
/// answers a signal check. So this looks until the process is gone or `patience` has passed. A
/// process that survived is never gone, so a survivor is reported whatever the patience; give it
/// a patience shorter than the life of the process the test started.
///
/// A number that is not a process id counts as gone.
#[must_use]
pub fn process_is_gone_within(pid: u32, patience: Duration) -> bool {
    let Some(pid) = i32::try_from(pid).ok().and_then(Pid::from_raw) else {
        return true;
    };
    let until = Instant::now() + patience;
    loop {
        // Alive, or alive and not ours to signal: either way, still there.
        if test_kill_process(pid) == Err(Errno::SRCH) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        thread::sleep(LOOK_EVERY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn a_running_process_is_not_gone_and_an_ended_one_is() {
        let mut child = Command::new("sleep")
            .arg("60")
            .stderr(Stdio::null())
            .spawn()
            .expect("sleep starts");
        let pid = child.id();
        assert!(!process_is_gone_within(pid, Duration::from_millis(100)));
        child.kill().expect("killed");
        child.wait().expect("reaped");
        assert!(process_is_gone_within(pid, Duration::from_secs(10)));
    }

    #[test]
    fn an_orphan_that_is_killed_is_gone_once_the_system_has_collected_it() {
        let mut starter = Command::new("sh")
            .args(["-c", "sleep 60 >/dev/null & echo $!"])
            .stdout(Stdio::piped())
            .spawn()
            .expect("sh starts");
        let mut printed = String::new();
        std::io::Read::read_to_string(&mut starter.stdout.take().expect("piped"), &mut printed)
            .expect("read");
        starter.wait().expect("sh ends");
        let pid: u32 = printed.trim().parse().expect("a process id");
        Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status()
            .expect("kill runs");
        assert!(process_is_gone_within(pid, Duration::from_secs(10)));
    }
}
