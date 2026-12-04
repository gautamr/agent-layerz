//! Why a primitive failed on Windows.

use std::fmt;
use std::io;

use thiserror::Error;

use crate::sys::FaultKind;

/// The one cause that is new on Windows: the primitive has no implementation yet, so it refused
/// before it touched anything (decision-46, TASK-175).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not supported on Windows yet (TASK-175)")]
pub struct Unsupported;

#[derive(Debug)]
enum Cause {
    Unsupported(Unsupported),
    Io(io::Error),
}

/// A failure of a primitive of the platform seam. On Windows every primitive that would open,
/// create, change or start something fails with [`Unsupported`] today.
#[derive(Debug)]
pub struct Fault(Cause);

impl Fault {
    /// The refusal of a primitive that has no Windows implementation yet.
    pub(super) const fn unsupported() -> Self {
        Self(Cause::Unsupported(Unsupported))
    }

    /// What the failure was, as far as a capability decides on it.
    pub(crate) fn kind(&self) -> FaultKind {
        match &self.0 {
            Cause::Unsupported(Unsupported) => FaultKind::Unsupported,
            Cause::Io(error) => match error.kind() {
                io::ErrorKind::NotFound => FaultKind::Missing,
                io::ErrorKind::AlreadyExists => FaultKind::Exists,
                io::ErrorKind::NotADirectory => FaultKind::NotAFolder,
                io::ErrorKind::DirectoryNotEmpty => FaultKind::NotEmpty,
                io::ErrorKind::IsADirectory => FaultKind::IsAFolder,
                _ => FaultKind::Other,
            },
        }
    }
}

impl From<io::Error> for Fault {
    fn from(error: io::Error) -> Self {
        Self(Cause::Io(error))
    }
}

impl From<Fault> for io::Error {
    fn from(fault: Fault) -> Self {
        match fault.0 {
            Cause::Unsupported(Unsupported) => Self::new(io::ErrorKind::Unsupported, Unsupported),
            Cause::Io(error) => error,
        }
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Cause::Unsupported(unsupported) => unsupported.fmt(formatter),
            Cause::Io(error) => error.fmt(formatter),
        }
    }
}

impl std::error::Error for Fault {}
