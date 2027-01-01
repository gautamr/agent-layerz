//! The `specs/` folder of the repository, opened once, for `alz spec archive` (spec §9.6 "Archive"):
//! the lock on its handle, and every other folder of the run opened from that handle, never by a
//! path from the repository root again.

use alz_core::spec::ArchivePlan;

use crate::fs::repo_root::RepoRoot;
use crate::fs::repo_root::archive::{Prepared, prepare, verify};
use crate::fs::repo_root::archive_error::ArchiveError;
use crate::fs::repo_root::spec::SpecReader;
use crate::sys::{FaultKind, Handle, lock_folder_exclusive, open_child_folder};

/// The folder `specs/` of a repository, opened without following a link. Nothing is locked: a dry
/// run works from it, and [`lock`](Self::lock) makes a run that writes.
#[derive(Debug)]
pub struct SpecsFolder<'r> {
    handle: Handle,
    /// The repository root, for the one question of a path outside `specs/`: is it there.
    repository: &'r Handle,
}

/// The folder `specs/` with an exclusive lock held on it until this value is dropped: the run that
/// writes holds it from before its first read until after the folder moves.
#[derive(Debug)]
pub struct LockedSpecs<'r> {
    folder: SpecsFolder<'r>,
}

impl RepoRoot {
    /// Opens `specs/` directly in the root, without following a link. A missing `specs/` is
    /// `None`: there is nothing to lock, and the change id names no open change.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Open`] when `specs/` is a link, is not a folder or cannot be opened.
    pub fn open_specs(&self) -> Result<Option<SpecsFolder<'_>>, ArchiveError> {
        match open_child_folder(self.root.handle(), "specs") {
            Ok(handle) => Ok(Some(SpecsFolder {
                handle,
                repository: self.root.handle(),
            })),
            Err(fault) if fault.kind() == FaultKind::Missing => Ok(None),
            Err(fault) => Err(ArchiveError::Open(fault.into())),
        }
    }
}

impl<'r> SpecsFolder<'r> {
    /// The store, read through this handle: no link followed, at most 1 MiB a file.
    #[must_use]
    pub fn reader(&self) -> SpecReader<'_> {
        SpecReader::below_specs(&self.handle, self.repository)
    }

    /// Takes the exclusive lock (`flock`, without waiting).
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Busy`] when another process holds it, [`ArchiveError::Lock`] when it cannot
    /// be taken.
    pub fn lock(self) -> Result<LockedSpecs<'r>, ArchiveError> {
        match lock_folder_exclusive(&self.handle) {
            Ok(()) => Ok(LockedSpecs { folder: self }),
            Err(fault) if fault.is_busy() => Err(ArchiveError::Busy),
            Err(fault) => Err(ArchiveError::Lock(fault.into())),
        }
    }

    /// The checks of a run before its first write, without the lock and without opening or
    /// creating `specs/archive/`: what `--dry-run` does. Nothing is written.
    ///
    /// # Errors
    ///
    /// The [`ArchiveError`] of the first check that fails.
    pub fn check(&self, plan: &ArchivePlan) -> Result<(), ArchiveError> {
        verify(&self.handle, plan).map(|_| ())
    }
}

impl LockedSpecs<'_> {
    /// The store, read through the locked handle.
    #[must_use]
    pub fn reader(&self) -> SpecReader<'_> {
        self.folder.reader()
    }

    /// The checks before the first write, then opens `specs/changes/` and opens or creates
    /// `specs/archive/`: from here the run has written, and a failure is undone.
    ///
    /// # Errors
    ///
    /// The [`ArchiveError`] of the first check that fails, or of opening or creating the folder.
    pub fn prepare<'a>(&'a self, plan: &'a ArchivePlan) -> Result<Prepared<'a>, ArchiveError> {
        prepare(&self.folder.handle, plan)
    }
}
