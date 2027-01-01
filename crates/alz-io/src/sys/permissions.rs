//! The permissions alz asks for, as intents. A platform maps each to its own bits.

/// The permissions a file is given. On Unix: `0600`, `0644` and `0755`, set with `fchmod`, so the
/// umask changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FilePermissions {
    /// Read and write for the owner only.
    OwnerOnly,
    /// Read and write for the owner, read for everyone else.
    Shared,
    /// As [`Shared`](Self::Shared), and executable.
    SharedExecutable,
    /// These permission bits (`rwxrwxrwx`, nothing above): what a rewritten file keeps of the one
    /// it replaces.
    Kept(u16),
    /// These permission bits, less the umask, as the system gives a new file: a file that is
    /// created, not rewritten.
    Umasked(u16),
}

impl FilePermissions {
    /// The permission bits of `mode` without the set-user-id, set-group-id and sticky bits.
    pub(crate) const fn kept(mode: u16) -> Self {
        Self::Kept(mode & 0o777)
    }

    /// The permissions of a generated file: executable or not.
    pub(crate) const fn shared(executable: bool) -> Self {
        if executable {
            Self::SharedExecutable
        } else {
            Self::Shared
        }
    }
}

/// The permissions a new folder is given. On Unix: `0700`, or `0777` that the umask narrows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FolderPermissions {
    /// Only the owner.
    OwnerOnly,
    /// What the platform's default for a new folder gives (the umask on Unix).
    PlatformDefault,
}

/// Whether opening a file may wait for something to be there. A pipe or a device that is opened
/// where a file was expected must not hold the open (on Unix: `O_NONBLOCK` and `O_NOCTTY`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Wait {
    /// Never wait, and never take a terminal device as the process's own.
    Never,
    /// The plain open.
    Allowed,
}
