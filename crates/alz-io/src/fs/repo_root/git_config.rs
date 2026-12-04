//! Looking at `.git` and `.git/config` of the repository root without following a link (spec
//! §9.4 "Writing"). git follows a link at the file it writes (`docs/target-facts.md` §11), so
//! these probes run right before and again right after each write.

use alz_core::identity::{Blocker, GitConfigPlace};

use crate::sys::{
    EntryKind, FaultKind, FileId, Handle, child_status, open_child_folder, status_of,
};

/// What was true of `.git` and `.git/config` when they were checked before a write: `.git` is a
/// real directory, of this device and inode, and `.git/config` is absent or a regular file. It
/// exists only for a [`GitConfigPlace::Writable`] place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GitConfigSeal {
    git: FileId,
}

/// What a check after a write found changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Changed {
    /// `.git` is no longer the directory that was checked: it is gone, a link, or another folder.
    Git,
    /// `.git/config` is a link, a folder or anything else but a regular file, or could not be
    /// looked at.
    Config,
}

/// `.git` opened, and what is in it.
struct Inspected {
    git: FileId,
}

/// Looks at `.git` of `root`, then at `config` inside the handle that was opened.
fn inspect(root: &Handle) -> Result<Inspected, Blocker> {
    let git = match open_child_folder(root, ".git") {
        Ok(handle) => handle,
        Err(fault) => {
            return Err(match fault.kind() {
                FaultKind::Missing => Blocker::NotTopLevel,
                FaultKind::Link | FaultKind::NotAFolder => Blocker::GitNotADirectory,
                FaultKind::Exists
                | FaultKind::NotEmpty
                | FaultKind::IsAFolder
                | FaultKind::NoSuchDevice
                | FaultKind::Unsupported
                | FaultKind::Other => Blocker::Uninspectable,
            });
        }
    };
    let status = status_of(&git).or(Err(Blocker::Uninspectable))?;
    config_is_plain(&git)?;
    Ok(Inspected { git: status.id() })
}

/// `config` in the `.git` folder `git` is absent or a regular file.
fn config_is_plain(git: &Handle) -> Result<(), Blocker> {
    match child_status(git, "config") {
        Err(fault) if fault.kind() == FaultKind::Missing => Ok(()),
        Err(_) => Err(Blocker::Uninspectable),
        Ok(status) => match status.kind() {
            EntryKind::RegularFile => Ok(()),
            EntryKind::Link | EntryKind::Folder | EntryKind::Other => {
                Err(Blocker::ConfigNotRegular)
            }
        },
    }
}

/// The place for `root`'s `.git/config`.
pub(super) fn place(root: &Handle) -> GitConfigPlace {
    match inspect(root) {
        Ok(_) => GitConfigPlace::Writable,
        Err(blocker) => GitConfigPlace::Blocked(blocker),
    }
}

/// Checks the place before a write and remembers `.git`.
pub(super) fn seal(root: &Handle) -> Result<GitConfigSeal, Blocker> {
    inspect(root).map(|inspected| GitConfigSeal { git: inspected.git })
}

/// Checks the place again after a write.
pub(super) fn verify(root: &Handle, seal: GitConfigSeal) -> Result<(), Changed> {
    match inspect(root) {
        Ok(now) if now.git == seal.git => Ok(()),
        Ok(_) | Err(Blocker::NotTopLevel | Blocker::GitNotADirectory) => Err(Changed::Git),
        Err(Blocker::ConfigNotRegular | Blocker::Uninspectable) => Err(Changed::Config),
    }
}
