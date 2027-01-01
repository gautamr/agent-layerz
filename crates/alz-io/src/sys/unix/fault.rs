//! The failure of a Unix system call.

use std::fmt;
use std::io;

use rustix::io::Errno;

use crate::sys::FaultKind;

/// A failure of a primitive of the platform seam: on Unix, the `errno` of the system call, worded
/// as the system words it. The capability types tell apart only a few causes of failure (not
/// found, already exists, not a folder, and so on).
#[derive(Debug)]
pub struct Fault(Errno);

impl Fault {
    /// The failure of an operation that did not finish (`ESTALE`): a tree that was renamed while
    /// it was being removed.
    pub(super) const STALE: Self = Self(Errno::STALE);

    /// The failure of a request that makes no sense (`EINVAL`): a name with a NUL in it.
    pub(super) const INVALID: Self = Self(Errno::INVAL);

    /// Whether the failure is that the lock is held by another process (`EWOULDBLOCK`).
    pub(crate) const fn is_busy(&self) -> bool {
        matches!(self.0, Errno::WOULDBLOCK)
    }

    /// What the failure was, as far as a capability decides on it.
    pub(crate) const fn kind(&self) -> FaultKind {
        match self.0 {
            Errno::NOENT => FaultKind::Missing,
            Errno::EXIST => FaultKind::Exists,
            Errno::LOOP => FaultKind::Link,
            Errno::NOTDIR => FaultKind::NotAFolder,
            Errno::NOTEMPTY => FaultKind::NotEmpty,
            Errno::ISDIR => FaultKind::IsAFolder,
            Errno::NXIO => FaultKind::NoSuchDevice,
            _ => FaultKind::Other,
        }
    }
}

impl From<Errno> for Fault {
    fn from(errno: Errno) -> Self {
        Self(errno)
    }
}

impl From<io::Error> for Fault {
    /// The system's own error keeps its code; any other error is an I/O error (`EIO`).
    fn from(error: io::Error) -> Self {
        Self(
            error
                .raw_os_error()
                .map_or(Errno::IO, Errno::from_raw_os_error),
        )
    }
}

impl From<Fault> for io::Error {
    fn from(fault: Fault) -> Self {
        Self::from(fault.0)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl std::error::Error for Fault {}
