//! Starting a process that is ended as a whole, and ending it (spec §6 "Git subprocesses").

use std::io;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Child, Command, ExitStatus};

use rustix::process::{Pid, Signal, getpid, getppid, kill_process, kill_process_group, setsid};

use crate::sys::unix::fault::Fault;

/// A process that was started, or this one: what can be ended.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Process(Pid);

impl Process {
    /// The process with the id `id`; `None` when `id` is no process id.
    pub(crate) fn from_id(id: u32) -> Option<Self> {
        i32::try_from(id).ok().and_then(Pid::from_raw).map(Self)
    }

    /// Ends every process of the group this process leads. A group that is already gone is not an
    /// error, and a group that cannot be signalled leaves nothing more to do.
    pub(crate) fn end_group(self) {
        kill_process_group(self.0, Signal::KILL).unwrap_or_default();
    }

    /// Ends this process alone. A process that is already gone is not an error.
    pub(crate) fn end(self) {
        kill_process(self.0, Signal::KILL).unwrap_or_default();
    }
}

/// Ends the group this process leads, itself included. The caller made itself the leader of a
/// group of its own, so the group is exactly it and what it started.
pub(crate) fn end_current_group() {
    Process(getpid()).end_group();
}

/// Starts `command` as the leader of a process group of its own, so that the group can be ended.
///
/// # Errors
///
/// The error of starting the process.
pub(crate) fn spawn_in_own_group(command: &mut Command) -> io::Result<Child> {
    command.process_group(0).spawn()
}

/// Starts `command`, a copy of alz that makes itself the leader of a session without a terminal
/// (see [`start_new_session`]).
///
/// # Errors
///
/// The error of starting the process.
pub(crate) fn spawn_session_supervisor(command: &mut Command) -> io::Result<Child> {
    command.spawn()
}

/// Makes this process the leader of a new session, which has no controlling terminal, and of a
/// process group of its own. It succeeds only when this process is not a group leader already.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn start_new_session() -> Result<(), Fault> {
    setsid().map(drop).map_err(Fault::from)
}

/// The id of this process's parent; `None` when it has none. A process whose parent ended is
/// adopted by another, so the id changes.
pub(crate) fn parent_id() -> Option<i32> {
    getppid().map(|parent| parent.as_raw_nonzero().get())
}

/// The signal that ended the process, when a signal did.
pub(crate) fn terminating_signal(status: &ExitStatus) -> Option<i32> {
    status.signal()
}
