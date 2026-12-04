//! Starting a process that is ended as a whole: refused on Windows until the native port, which
//! needs a Job Object (decision-46, TASK-175). Nothing is started, so nothing can outlive a call.

use std::io;
use std::process::{Child, Command, ExitStatus};

use crate::sys::windows::fault::Fault;

/// A process that was started: none can be on Windows yet.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Process {}

impl Process {
    /// The process with the id `id`: none, because none was started.
    pub(crate) const fn from_id(_id: u32) -> Option<Self> {
        None
    }

    /// Ends every process of the group this process leads.
    pub(crate) const fn end_group(self) {
        match self {}
    }

    /// Ends this process alone.
    pub(crate) const fn end(self) {
        match self {}
    }
}

/// Ends the group this process leads: nothing is started on Windows, so there is no group.
pub(crate) const fn end_current_group() {}

/// Starts `command` as the leader of a process group of its own: refused, and `command` is not
/// started.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) fn spawn_in_own_group(_command: &mut Command) -> io::Result<Child> {
    Err(Fault::unsupported().into())
}

/// Starts `command`, a copy of alz that makes itself the leader of a session: refused, and
/// `command` is not started.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) fn spawn_session_supervisor(_command: &mut Command) -> io::Result<Child> {
    Err(Fault::unsupported().into())
}

/// Makes this process the leader of a new session: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) const fn start_new_session() -> Result<(), Fault> {
    Err(Fault::unsupported())
}

/// The id of this process's parent: none is known, so the parent counts as gone.
pub(crate) const fn parent_id() -> Option<i32> {
    None
}

/// The signal that ended the process: none, Windows has no signals.
pub(crate) const fn terminating_signal(_status: &ExitStatus) -> Option<i32> {
    None
}
