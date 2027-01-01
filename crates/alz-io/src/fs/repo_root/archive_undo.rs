//! The undo of a write of `alz spec archive` that failed (spec §9.6 "Archive"): what a failed write
//! had done, put back in reverse order, each file only while its name still holds what archive wrote,
//! and checked again just before the rename or unlink that changes it.

use std::io;

use alz_core::spec::FilePlan;

use crate::fs::repo_root::archive::{WriteFaults, WriteStep, open_regular, stage_rewrite};
use crate::fs::repo_root::archive_error::ArchiveError;
use crate::fs::repo_root::write::temporary_name;
use crate::sys::{
    FaultKind, FileFacts, FileId, Handle, create_child_file, remove_child_folder, rename_child,
    unlink_child,
};

/// Why a file could not be put back: it was changed after archive wrote it, which is not an error of
/// the system.
pub const CHANGED_SINCE_WRITTEN: &str = "changed since alz spec archive wrote it";

/// What the write did, so that a failure can be undone. It holds the file of the plan, so no lookup
/// by position can miss.
#[derive(Debug)]
pub(super) enum Done<'p> {
    /// A context folder the run created.
    ContextFolder { name: String },
    /// `specs/archive/`, which the run created.
    ArchiveFolder,
    /// A file the run rewrote: its folder, the file that was written (from its temporary file) and
    /// the facts of the file it replaced.
    Rewrote {
        file: &'p FilePlan,
        folder: Handle,
        written: FileId,
        replaced: FileFacts,
    },
    /// A file the run created.
    Created {
        file: &'p FilePlan,
        folder: Handle,
        written: FileId,
    },
}

/// Why a file that archive created could not be removed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unremoved {
    /// The file was changed after archive wrote it, so it is left as it is.
    Edited,
    /// The system failed, with this cause.
    Failed(String),
}

/// What became of a file a failed write had written: one of four states.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Undone {
    /// A file that was rewritten is back to its old bytes, mode and group.
    Restored {
        /// The path, from the repository root.
        path: String,
    },
    /// A file that was rewritten could not be put back; the cause says why.
    NotRestored {
        /// The path, from the repository root.
        path: String,
        /// Why.
        cause: String,
    },
    /// A file that was created is removed.
    Removed {
        /// The path, from the repository root.
        path: String,
    },
    /// A file that was created could not be removed.
    NotRemoved {
        /// The path, from the repository root.
        path: String,
        /// Why.
        cause: Unremoved,
    },
}

impl Undone {
    /// The path of the file, from the repository root.
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Restored { path }
            | Self::NotRestored { path, .. }
            | Self::Removed { path }
            | Self::NotRemoved { path, .. } => path,
        }
    }

    /// Whether the run had created the file, and not rewritten it.
    #[must_use]
    pub const fn created(&self) -> bool {
        matches!(self, Self::Removed { .. } | Self::NotRemoved { .. })
    }

    /// Whether the file is as it was before the run.
    #[must_use]
    pub const fn is_undone(&self) -> bool {
        matches!(self, Self::Restored { .. } | Self::Removed { .. })
    }
}

/// A temporary file or a folder that a failed run made and could not remove.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Left {
    /// The path, from the repository root.
    pub path: String,
    /// Why it could not be removed.
    pub cause: String,
}

/// The steps of a write so far, and what it could not clean up while it went.
#[derive(Debug, Default)]
pub(super) struct Ledger<'p> {
    pub(super) done: Vec<Done<'p>>,
    pub(super) left: Vec<Left>,
}

impl Ledger<'_> {
    /// Removes the temporary file `name` that this run made in `folder`; a file that stays is
    /// reported as left behind.
    pub(super) fn discard(&mut self, folder: &Handle, name: &str, path: &str) {
        if let Err(fault) = unlink_child(folder, name) {
            self.left.push(Left {
                path: path.to_owned(),
                cause: fault.to_string(),
            });
        }
    }
}

/// A write that failed: the error, and what was undone after it.
#[derive(Debug)]
pub struct WriteFailure {
    /// The first error.
    pub error: ArchiveError,
    /// Each file that had been written, in path order, and whether it was put back.
    pub undone: Vec<Undone>,
    /// Each temporary file and folder this run made and could not remove.
    pub left: Vec<Left>,
}

/// Removes the folder `name` in `specs/` that this run made; a folder that holds something is left
/// without a report, since what is in it is someone's and the files of the run are reported.
fn remove_made_folder(specs: &Handle, name: &str) -> Option<Left> {
    match remove_child_folder(specs, name) {
        Ok(()) => None,
        Err(fault) if fault.kind() == FaultKind::NotEmpty => None,
        Err(fault) => Some(Left {
            path: format!("specs/{name}/"),
            cause: fault.to_string(),
        }),
    }
}

/// Removes `specs/archive/` when this run made it and nothing is in it.
pub(super) fn remove_archive_folder(specs: &Handle) -> Option<Left> {
    remove_made_folder(specs, "archive")
}

/// Undoes what was written, last first: a rewritten file is written back from the bytes the run read,
/// a created file is unlinked, each only while the name still holds what archive wrote, and the
/// folders the run made are removed when nothing is in them. The files are reported in path order.
pub(super) fn undo(
    specs: &Handle,
    ledger: Ledger<'_>,
    faults: &mut impl WriteFaults,
) -> (Vec<Undone>, Vec<Left>) {
    let Ledger { done, mut left } = ledger;
    let mut undone = Vec::new();
    for step in done.into_iter().rev() {
        match step {
            Done::Rewrote {
                file,
                folder,
                written,
                replaced,
            } => undone.push(restore(
                file, &folder, written, &replaced, faults, &mut left,
            )),
            Done::Created {
                file,
                folder,
                written,
            } => undone.push(remove_created(file, &folder, written, faults)),
            Done::ContextFolder { name } => left.extend(remove_made_folder(specs, &name)),
            Done::ArchiveFolder => left.extend(remove_archive_folder(specs)),
        }
    }
    undone.reverse();
    (undone, left)
}

/// Whether the name still holds the file archive wrote: the same file, with the bytes it wrote.
fn still_written(
    folder: &Handle,
    name: &str,
    path: &str,
    written: FileId,
    bytes: &str,
) -> Result<bool, ArchiveError> {
    Ok(open_regular(folder, name, path)
        .or_else(|error| match error {
            ArchiveError::Changed { .. } => Ok(None),
            ArchiveError::Busy
            | ArchiveError::Open(_)
            | ArchiveError::Lock(_)
            | ArchiveError::Linked { .. }
            | ArchiveError::Foreign { .. }
            | ArchiveError::ForeignGroup { .. }
            | ArchiveError::Read { .. }
            | ArchiveError::Write { .. } => Err(error),
        })?
        .is_some_and(|now| now.facts.id() == written && now.bytes == bytes.as_bytes()))
}

/// Why a step of the undo did not put a file back.
enum NotUndone {
    Edited,
    Failed(String),
}

impl NotUndone {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "it is the function of a map_err, which hands the error over"
    )]
    fn failed(error: impl ToString) -> Self {
        Self::Failed(error.to_string())
    }

    fn text(self) -> String {
        match self {
            Self::Edited => CHANGED_SINCE_WRITTEN.to_owned(),
            Self::Failed(cause) => cause,
        }
    }
}

/// Ends the undo of one file when the name no longer holds what archive wrote.
fn require_written(
    folder: &Handle,
    name: &str,
    path: &str,
    written: FileId,
    bytes: &str,
) -> Result<(), NotUndone> {
    match still_written(folder, name, path, written, bytes) {
        Ok(true) => Ok(()),
        Ok(false) => Err(NotUndone::Edited),
        Err(error) => Err(NotUndone::failed(error)),
    }
}

/// Writes the old bytes of a rewritten file back, the same way as the write: a temporary file with
/// the old group and bits, renamed over the name after the name has been checked again, so a file
/// that is edited while the temporary file is staged is not overwritten.
fn put_back(
    file: &FilePlan,
    folder: &Handle,
    written: FileId,
    replaced: &FileFacts,
    faults: &mut impl WriteFaults,
    left: &mut Vec<Left>,
) -> Result<(), NotUndone> {
    let path = file.file().path_text();
    let name = file.file().kind().file_name();
    require_written(folder, name, &path, written, file.after())?;
    let temporary = temporary_name();
    let handle = create_child_file(folder, &temporary).map_err(NotUndone::failed)?;
    let staged = stage_rewrite(
        &handle,
        file.before().unwrap_or_default().as_bytes(),
        replaced,
    )
    .map_err(NotUndone::failed)
    .and_then(|_| {
        faults
            .at(WriteStep::BeforeUndo { path: &path })
            .map_err(NotUndone::failed)
    })
    .and_then(|()| require_written(folder, name, &path, written, file.after()))
    .and_then(|()| rename_child(folder, temporary.as_str(), name).map_err(NotUndone::failed));
    if staged.is_err()
        && let Err(fault) = unlink_child(folder, &temporary)
    {
        left.push(Left {
            path: format!("specs/{}/{temporary}", file.file().context().as_str()),
            cause: fault.to_string(),
        });
    }
    staged
}

fn restore(
    file: &FilePlan,
    folder: &Handle,
    written: FileId,
    replaced: &FileFacts,
    faults: &mut impl WriteFaults,
    left: &mut Vec<Left>,
) -> Undone {
    let path = file.file().path_text();
    match put_back(file, folder, written, replaced, faults, left) {
        Ok(()) => Undone::Restored { path },
        Err(why) => Undone::NotRestored {
            path,
            cause: why.text(),
        },
    }
}

/// Unlinks a created file while the name still holds what archive wrote, checked again just before
/// the unlink.
fn remove_created(
    file: &FilePlan,
    folder: &Handle,
    written: FileId,
    faults: &mut impl WriteFaults,
) -> Undone {
    let path = file.file().path_text();
    let name = file.file().kind().file_name();
    let removed = require_written(folder, name, &path, written, file.after())
        .and_then(|()| {
            faults
                .at(WriteStep::BeforeUndo { path: &path })
                .map_err(NotUndone::failed)
        })
        .and_then(|()| require_written(folder, name, &path, written, file.after()))
        .and_then(|()| unlink_child(folder, name).map_err(NotUndone::failed));
    match removed {
        Ok(()) => Undone::Removed { path },
        Err(NotUndone::Edited) => Undone::NotRemoved {
            path,
            cause: Unremoved::Edited,
        },
        Err(NotUndone::Failed(cause)) => Undone::NotRemoved {
            path,
            cause: Unremoved::Failed(cause),
        },
    }
}

impl From<io::Error> for NotUndone {
    fn from(error: io::Error) -> Self {
        Self::failed(error)
    }
}

#[cfg(test)]
mod tests {
    use alz_test_support::ScratchDir;

    use super::{Ledger, Left};
    use crate::sys::open_folder_path;

    /// Spec §9.6 "Archive": a temporary file that its run made and cannot remove is given back as
    /// left behind, with its path and the cause, and a temporary file that is removed is not. This is
    /// the case of the temporary name of a created file, whose file is already in place.
    #[test]
    fn a_temporary_name_that_cannot_be_removed_is_recorded_as_left_and_one_that_is_removed_is_not()
    {
        let scratch = ScratchDir::new().expect("a scratch directory");
        scratch.write(".alz-1-1.tmp", "x").expect("written");
        let folder = open_folder_path(&scratch.real_path().expect("a real path")).expect("opened");
        let mut ledger = Ledger::default();
        ledger.discard(&folder, ".alz-1-1.tmp", "specs/orders/.alz-1-1.tmp");
        assert_eq!(ledger.left, []);
        assert!(!scratch.exists(".alz-1-1.tmp"));
        // A name that is not there cannot be removed: the run that says it is a file it made has it
        // wrong, and says so.
        ledger.discard(&folder, ".alz-1-2.tmp", "specs/orders/.alz-1-2.tmp");
        assert_eq!(ledger.left.len(), 1);
        let left: &Left = ledger.left.first().expect("one");
        assert_eq!(left.path, "specs/orders/.alz-1-2.tmp");
        assert_ne!(left.cause, "");
    }
}
