//! The write protocol of `alz spec archive` (spec §9.6 "Archive", "a run that writes"): everything
//! is checked before the first write, files are written in path order as a temporary file renamed
//! over the old one (or linked, for a new one), the change's folder moves last without replacing
//! anything, and a failure after anything was written is undone.
//!
//! Every folder is opened from the handle of `specs/`, and every path is built from the typed
//! names of the plan: a context name, a fixed file name, a change id and an archive name. Nothing
//! is taken from a file's text, and no link is followed.

use std::io::{self, Write};

use alz_core::spec::{ArchivePlan, FilePlan};

use crate::fs::repo_root::archive_undo::{
    Done, Ledger, Left, WriteFailure, remove_archive_folder, undo,
};

use crate::fs::read_below::read_at_most;
use crate::fs::read_error::ReadError;
use crate::fs::repo_root::archive_error::ArchiveError;
use crate::fs::repo_root::probe::{Below, step_into};
use crate::fs::repo_root::write::temporary_name;
use crate::sys::{
    EntryKind, FaultKind, FileFacts, FileId, FilePermissions, FolderPermissions, Handle,
    ListedEntry, Wait, child_status, create_child_file, create_child_file_as, create_child_folder,
    duplicate, effective_groups, file_facts, into_file, link_child, list_folder,
    move_child_folder_without_replacing, open_child_file, rename_child, set_file_group,
    set_file_permissions, status_of,
};

/// The most bytes of a file of the store that are read: 1 MiB (spec §9.6 "Read limits").
const FILE_LIMIT: usize = 1_048_576;

/// The mode of a file that archive creates, before the umask: `0644`.
const CREATED_FILE_BITS: u16 = 0o644;

/// What the checks found about one file of the plan.
#[derive(Debug, Clone, Copy)]
enum Expected {
    /// The file exists, and these are its facts: the mode and the group that its rewrite keeps.
    Rewrite(FileFacts),
    /// Nothing is there, and the file is created.
    Create,
}

/// What the checks before the first write leave: what each file of the plan was, and the handle of
/// `specs/changes/`.
#[derive(Debug)]
pub(super) struct Verified {
    expected: Vec<Expected>,
    changes: Handle,
}

/// A regular file as it was opened: one `fstat` and the bytes read through the same open file.
pub(super) struct Opened {
    pub(super) facts: FileFacts,
    pub(super) bytes: Vec<u8>,
}

fn kept_path(change: &str, name: &str) -> String {
    format!("specs/changes/{change}/{name}")
}

/// Opens the regular file `name` in `folder` without following a link and reads it. A file that is
/// not there is `None`; a link, a folder, a pipe or a file over 1 MiB is not what the run read.
pub(super) fn open_regular(
    folder: &Handle,
    name: &str,
    path: &str,
) -> Result<Option<Opened>, ArchiveError> {
    let handle = match open_child_file(folder, name, Wait::Never) {
        Ok(handle) => handle,
        Err(fault) => {
            return match fault.kind() {
                FaultKind::Missing => Ok(None),
                FaultKind::Link
                | FaultKind::NotAFolder
                | FaultKind::IsAFolder
                | FaultKind::NoSuchDevice => Err(ArchiveError::changed(path)),
                FaultKind::Exists
                | FaultKind::NotEmpty
                | FaultKind::Unsupported
                | FaultKind::Other => Err(ArchiveError::read(path, fault)),
            };
        }
    };
    let facts = file_facts(&handle).map_err(|fault| ArchiveError::read(path, fault))?;
    if facts.kind() != EntryKind::RegularFile {
        return Err(ArchiveError::changed(path));
    }
    let copy = duplicate(&handle).map_err(|source| ArchiveError::read(path, source))?;
    match read_at_most(into_file(copy), FILE_LIMIT) {
        Ok(bytes) => Ok(Some(Opened { facts, bytes })),
        Err(ReadError::TooLarge | ReadError::Missing | ReadError::NotRegular) => {
            Err(ArchiveError::changed(path))
        }
        Err(ReadError::Io(source)) => Err(ArchiveError::read(path, source)),
    }
}

/// The folder `context` in `specs/`, or none when there is none. A link or a file there is not
/// what the run read.
fn context_folder(
    specs: &Handle,
    context: &str,
    path: &str,
) -> Result<Option<Handle>, ArchiveError> {
    match step_into(specs, context).map_err(|source| ArchiveError::read(path, source))? {
        Below::Folder(handle) => Ok(Some(handle)),
        Below::Stop(alz_core::render::write_plan::Observed::Absent) => Ok(None),
        Below::Stop(_) => Err(ArchiveError::changed(path)),
    }
}

/// Checks a file the plan rewrites: a regular file of one link, owned by the user who runs alz,
/// whose group that user is in, that holds the bytes the run read.
fn check_rewrite(
    folder: &Handle,
    name: &str,
    path: &str,
    before: &str,
) -> Result<FileFacts, ArchiveError> {
    let opened = open_regular(folder, name, path)?.ok_or_else(|| ArchiveError::changed(path))?;
    judge_rewrite(
        path,
        &opened.facts,
        opened.facts.owned_by_effective_user(),
        &effective_groups(),
    )?;
    if opened.bytes == before.as_bytes() {
        Ok(opened.facts)
    } else {
        Err(ArchiveError::changed(path))
    }
}

/// Whether a file with these `facts` may be rewritten: one link, owned by the user (`owned`), and
/// of a group the user is in (one of `groups`). The facts of the running user are arguments, so
/// that a test can judge files of another user without being root.
fn judge_rewrite(
    path: &str,
    facts: &FileFacts,
    owned: bool,
    groups: &[u32],
) -> Result<(), ArchiveError> {
    let path = path.to_owned();
    if facts.links() != 1 {
        Err(ArchiveError::Linked { path })
    } else if !owned {
        Err(ArchiveError::Foreign { path })
    } else if !groups.contains(&facts.group()) {
        Err(ArchiveError::ForeignGroup { path })
    } else {
        Ok(())
    }
}

/// Checks one file of the plan.
fn check_file(specs: &Handle, plan: &FilePlan) -> Result<Expected, ArchiveError> {
    let path = plan.file().path_text();
    let name = plan.file().kind().file_name();
    let folder = context_folder(specs, plan.file().context().as_str(), &path)?;
    match (plan.before(), folder) {
        (Some(before), Some(folder)) => {
            check_rewrite(&folder, name, &path, before).map(Expected::Rewrite)
        }
        (Some(_), None) => Err(ArchiveError::changed(&path)),
        (None, None) => Ok(Expected::Create),
        (None, Some(folder)) => match child_status(&folder, name) {
            Ok(_) => Err(ArchiveError::changed(&path)),
            Err(fault) if fault.kind() == FaultKind::Missing => Ok(Expected::Create),
            Err(fault) => Err(ArchiveError::read(&path, fault)),
        },
    }
}

/// Opens the folder `name` in `parent`, which has to be there.
fn required_folder(parent: &Handle, name: &str, path: &str) -> Result<Handle, ArchiveError> {
    match step_into(parent, name).map_err(|source| ArchiveError::read(path, source))? {
        Below::Folder(handle) => Ok(handle),
        Below::Stop(_) => Err(ArchiveError::changed(path)),
    }
}

/// The files of the change's folder are exactly the files the run read, with the bytes it read: no
/// file is missing, none is changed and no entry was added since (spec §9.6 "Archive": the change's
/// files still hold the bytes it read).
fn check_change_folder(changes: &Handle, plan: &ArchivePlan) -> Result<(), ArchiveError> {
    let change = plan.change().as_str();
    let change_path = format!("specs/changes/{change}/");
    let folder = required_folder(changes, change, &change_path)?;
    plan.folder().files().iter().try_for_each(|(name, bytes)| {
        let path = kept_path(change, name.as_str());
        match open_regular(&folder, name.as_str(), &path)? {
            Some(opened) if opened.bytes == bytes.as_bytes() => Ok(()),
            Some(_) | None => Err(ArchiveError::changed(&path)),
        }
    })?;
    let listed = list_folder(&folder).map_err(|fault| ArchiveError::read(&change_path, fault))?;
    for entry in listed {
        let entry = entry.map_err(|fault| ArchiveError::read(&change_path, fault))?;
        let name = entry.name().to_string_lossy();
        let known = plan
            .folder()
            .files()
            .keys()
            .any(|kept| kept.as_str() == name);
        if !known && name != "." && name != ".." && !is_keep(&folder, &entry, &name, &change_path)?
        {
            return Err(ArchiveError::changed(&kept_path(change, &name)));
        }
    }
    Ok(())
}

/// Whether the entry is a `.gitkeep` that is a regular file, which every folder of the store ignores
/// and lint does too (§9.6 "Layout"): it is not one of the change's files, and it moves with the
/// folder. A listing that does not say what the entry is is asked with `lstat`.
fn is_keep(
    folder: &Handle,
    entry: &ListedEntry,
    name: &str,
    change_path: &str,
) -> Result<bool, ArchiveError> {
    if name != ".gitkeep" {
        return Ok(false);
    }
    let kind = match entry.kind() {
        Some(kind) => kind,
        None => child_status(folder, name)
            .map_err(|fault| ArchiveError::read(change_path, fault))?
            .kind(),
    };
    Ok(kind == EntryKind::RegularFile)
}

/// Nothing is at `specs/archive/<name>/`. Only `lstat` looks: the folder `archive` is not opened, so
/// a dry run neither opens nor creates it, and a link or a file in its place is not what the run read.
fn check_archive_target(specs: &Handle, target: &str) -> Result<(), ArchiveError> {
    let target_path = format!("specs/archive/{target}/");
    match child_status(specs, "archive") {
        Err(fault) if fault.kind() == FaultKind::Missing => Ok(()),
        Err(fault) => Err(ArchiveError::read("specs/archive/", fault)),
        Ok(status) if status.kind() == EntryKind::Folder => {
            match child_status(specs, format!("archive/{target}")) {
                Ok(_) => Err(ArchiveError::changed(&target_path)),
                Err(fault) if fault.kind() == FaultKind::Missing => Ok(()),
                Err(fault) => Err(ArchiveError::read(&target_path, fault)),
            }
        }
        Ok(_) => Err(ArchiveError::changed("specs/archive/")),
    }
}

/// The checks before the first write (spec §9.6 "Archive"): each file to rewrite, each file to
/// create, each file of the change's folder and the archive folder.
pub(super) fn verify(specs: &Handle, plan: &ArchivePlan) -> Result<Verified, ArchiveError> {
    let expected = plan
        .files()
        .iter()
        .map(|file| check_file(specs, file))
        .collect::<Result<Vec<_>, _>>()?;
    let changes = required_folder(specs, "changes", "specs/changes/")?;
    check_change_folder(&changes, plan)?;
    check_archive_target(specs, plan.target().as_str())?;
    Ok(Verified { expected, changes })
}

/// Opens `specs/archive/`, or makes it. A folder this run made and cannot open again is removed.
fn open_or_make_archive(specs: &Handle) -> Result<(Handle, bool), ArchiveError> {
    let read = |source: io::Error| ArchiveError::read("specs/archive/", source);
    match step_into(specs, "archive").map_err(read)? {
        Below::Folder(handle) => Ok((handle, false)),
        Below::Stop(alz_core::render::write_plan::Observed::Absent) => {
            let created =
                match create_child_folder(specs, "archive", FolderPermissions::PlatformDefault) {
                    Ok(()) => true,
                    Err(fault) if fault.kind() == FaultKind::Exists => false,
                    Err(fault) => return Err(ArchiveError::write("specs/archive/", fault)),
                };
            let reopened =
                step_into(specs, "archive")
                    .map_err(read)
                    .and_then(|below| match below {
                        Below::Folder(handle) => Ok(handle),
                        Below::Stop(_) => Err(ArchiveError::changed("specs/archive/")),
                    });
            match reopened {
                Ok(handle) => Ok((handle, created)),
                Err(error) if created => Err(match remove_archive_folder(specs) {
                    None => error,
                    Some(left) => ArchiveError::write(
                        "specs/archive/",
                        io::Error::other(format!(
                            "{error}; the folder it made could not be removed: {}",
                            left.cause
                        )),
                    ),
                }),
                Err(error) => Err(error),
            }
        }
        Below::Stop(_) => Err(ArchiveError::changed("specs/archive/")),
    }
}

/// The checks, then `specs/archive/` opened or created: from here on the run has written.
pub(super) fn prepare<'l>(
    specs: &'l Handle,
    plan: &'l ArchivePlan,
) -> Result<Prepared<'l>, ArchiveError> {
    let Verified { expected, changes } = verify(specs, plan)?;
    let (archive, created_archive) = open_or_make_archive(specs)?;
    Ok(Prepared {
        plan,
        specs,
        expected,
        changes,
        archive,
        created_archive,
    })
}

/// A point of the write that a test can fail or change the disk at (the seam of the write step,
/// as [`PlaceChecks`](crate::PlaceChecks) is the seam of the identity writes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteStep<'a> {
    /// A file is written as a temporary file and is about to be renamed or linked to its name.
    BeforeRename {
        /// The path of the file, from the repository root.
        path: &'a str,
    },
    /// A file that was created is linked to its name, and its temporary name is still there, about to
    /// be removed.
    AfterLink {
        /// The path of the file, from the repository root.
        path: &'a str,
    },
    /// A file is in place.
    AfterFile {
        /// The path of the file, from the repository root.
        path: &'a str,
    },
    /// Every file is in place and the folder is about to move.
    BeforeMove,
    /// The undo is about to put back or remove a file, after it looked at it once.
    BeforeUndo {
        /// The path of the file, from the repository root.
        path: &'a str,
    },
}

/// The seam of the write step: called at each [`WriteStep`]. An error fails the write, as a failure
/// of the operating system there would.
pub trait WriteFaults {
    /// Called at `step`.
    ///
    /// # Errors
    ///
    /// The failure to inject.
    fn at(&mut self, step: WriteStep<'_>) -> io::Result<()>;
}

impl<F: FnMut(WriteStep<'_>) -> io::Result<()>> WriteFaults for F {
    fn at(&mut self, step: WriteStep<'_>) -> io::Result<()> {
        self(step)
    }
}

/// No fault: what a real run uses.
struct NoFaults;

impl WriteFaults for NoFaults {
    fn at(&mut self, _step: WriteStep<'_>) -> io::Result<()> {
        Ok(())
    }
}

/// A run that has passed its checks and has `specs/archive/` open, and whose write is next.
#[derive(Debug)]
pub struct Prepared<'l> {
    /// The plan the checks were made for, and the only plan this run writes.
    plan: &'l ArchivePlan,
    specs: &'l Handle,
    expected: Vec<Expected>,
    changes: Handle,
    archive: Handle,
    created_archive: bool,
}

/// Writes `bytes` to the open new file and syncs it.
fn write_and_sync(handle: &Handle, bytes: &[u8]) -> io::Result<()> {
    let mut file = into_file(duplicate(handle)?);
    file.write_all(bytes)?;
    file.sync_all()
}

/// Fills the temporary file `handle` with `bytes` and gives it the group and the permission bits of
/// the file it replaces (first the group, then the bits, so a shared file stays shared with its
/// group only). It gives back the file's identity, which a rename keeps.
pub(super) fn stage_rewrite(
    handle: &Handle,
    bytes: &[u8],
    replaced: &FileFacts,
) -> io::Result<FileId> {
    write_and_sync(handle, bytes)?;
    set_file_group(handle, replaced.group())?;
    set_file_permissions(handle, replaced.kept_permissions())?;
    Ok(status_of(handle)?.id())
}

impl Prepared<'_> {
    /// Writes the plan that was checked: each file in path order, then the folder. A failure undoes
    /// what was written. A temporary file that could not be removed after its file was linked is
    /// given back: the run is complete, and the file is the person's to delete.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`]: the first error, and what was undone.
    pub fn write(self) -> Result<Vec<Left>, WriteFailure> {
        self.write_with(&mut NoFaults)
    }

    /// [`write`](Self::write) with a seam at each step, so that a test can fail the write or change
    /// a file between two steps, which only a race does on a real disk.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`]: the first error, and what was undone.
    pub fn write_with(self, faults: &mut impl WriteFaults) -> Result<Vec<Left>, WriteFailure> {
        let plan = self.plan;
        let mut ledger = Ledger::default();
        if self.created_archive {
            ledger.done.push(Done::ArchiveFolder);
        }
        match self.run(plan, faults, &mut ledger) {
            Ok(()) => Ok(ledger.left),
            Err(error) => {
                let (undone, left) = undo(self.specs, ledger, faults);
                Err(WriteFailure {
                    error,
                    undone,
                    left,
                })
            }
        }
    }

    /// Removes `specs/archive/` when this run created it, which it did not fill: a run that stops
    /// after the checks and before the write, such as one whose diff cannot be printed.
    ///
    /// # Errors
    ///
    /// [`ArchiveError::Write`] when the folder it made cannot be removed.
    pub fn abandon(self) -> Result<(), ArchiveError> {
        match self
            .created_archive
            .then(|| remove_archive_folder(self.specs))
        {
            Some(Some(left)) => Err(ArchiveError::write(
                &left.path,
                io::Error::other(left.cause),
            )),
            Some(None) | None => Ok(()),
        }
    }

    /// The files, then the move. The steps are effects, so they are a loop.
    fn run<'p>(
        &self,
        plan: &'p ArchivePlan,
        faults: &mut impl WriteFaults,
        ledger: &mut Ledger<'p>,
    ) -> Result<(), ArchiveError> {
        for (file, expected) in plan.files().iter().zip(&self.expected) {
            let path = file.file().path_text();
            match expected {
                Expected::Rewrite(facts) => self.rewrite(file, facts, faults, ledger)?,
                Expected::Create => self.create(file, faults, ledger)?,
            }
            faults
                .at(WriteStep::AfterFile { path: &path })
                .map_err(|source| ArchiveError::write(&path, source))?;
        }
        let change = plan.change().as_str();
        let change_path = format!("specs/changes/{change}/");
        faults
            .at(WriteStep::BeforeMove)
            .map_err(|source| ArchiveError::write(&change_path, source))?;
        // A file or folder that was added to the change's folder since the checks would move with it.
        check_change_folder(&self.changes, plan)?;
        move_child_folder_without_replacing(
            &self.changes,
            change,
            &self.archive,
            plan.target().as_str(),
        )
        .map_err(|fault| ArchiveError::write(&change_path, fault))
    }

    /// The file as a temporary file renamed over the old one, after the check that the old one is
    /// still the one the run checked. The temporary file is removed when anything fails after it was
    /// made; a name that was taken already is not this run's to remove.
    fn rewrite<'p>(
        &self,
        file: &'p FilePlan,
        replaced: &FileFacts,
        faults: &mut impl WriteFaults,
        ledger: &mut Ledger<'p>,
    ) -> Result<(), ArchiveError> {
        let path = file.file().path_text();
        let name = file.file().kind().file_name();
        let folder = context_folder(self.specs, file.file().context().as_str(), &path)?
            .ok_or_else(|| ArchiveError::changed(&path))?;
        let temporary = temporary_name();
        let handle = create_child_file(&folder, &temporary)
            .map_err(|fault| ArchiveError::write(&path, fault))?;
        let staged = stage_rewrite(&handle, file.after().as_bytes(), replaced)
            .map_err(|source| ArchiveError::write(&path, source))
            .and_then(|written| {
                faults
                    .at(WriteStep::BeforeRename { path: &path })
                    .map_err(|source| ArchiveError::write(&path, source))?;
                recheck(
                    &folder,
                    name,
                    &path,
                    replaced,
                    file.before().unwrap_or_default(),
                )?;
                rename_child(&folder, temporary.as_str(), name)
                    .map_err(|fault| ArchiveError::write(&path, fault))?;
                Ok(written)
            });
        match staged {
            Ok(written) => {
                ledger.done.push(Done::Rewrote {
                    file,
                    folder,
                    written,
                    replaced: *replaced,
                });
                Ok(())
            }
            Err(error) => {
                let left = format!("specs/{}/{temporary}", file.file().context().as_str());
                ledger.discard(&folder, &temporary, &left);
                Err(error)
            }
        }
    }

    /// The file as a temporary file linked to its name, which fails when anything is there. A
    /// context folder that is missing is made first.
    fn create<'p>(
        &self,
        file: &'p FilePlan,
        faults: &mut impl WriteFaults,
        ledger: &mut Ledger<'p>,
    ) -> Result<(), ArchiveError> {
        let path = file.file().path_text();
        let name = file.file().kind().file_name();
        let context = file.file().context().as_str();
        let folder = self.ensure_context(context, &path, ledger)?;
        let temporary = temporary_name();
        let temporary_path = format!("specs/{context}/{temporary}");
        let handle = create_child_file_as(
            &folder,
            temporary.as_str(),
            FilePermissions::Umasked(CREATED_FILE_BITS),
        )
        .map_err(|fault| ArchiveError::write(&path, fault))?;
        let linked = write_and_sync(&handle, file.after().as_bytes())
            .and_then(|()| Ok(status_of(&handle)?.id()))
            .map_err(|source| ArchiveError::write(&path, source))
            .and_then(|written| {
                faults
                    .at(WriteStep::BeforeRename { path: &path })
                    .map_err(|source| ArchiveError::write(&path, source))?;
                link_child(&folder, temporary.as_str(), &folder, name).map_err(|fault| {
                    if fault.kind() == FaultKind::Exists {
                        ArchiveError::changed(&path)
                    } else {
                        ArchiveError::write(&path, fault)
                    }
                })?;
                Ok(written)
            });
        match linked {
            Ok(written) => {
                // The file is in place under its own name; the temporary name has to go too. A name
                // that cannot be removed is reported with the others that are left, and is not the
                // error of the run: the file it names is the one that was written.
                let seam = faults
                    .at(WriteStep::AfterLink { path: &path })
                    .map_err(|source| ArchiveError::write(&path, source));
                ledger.discard(&folder, &temporary, &temporary_path);
                ledger.done.push(Done::Created {
                    file,
                    folder,
                    written,
                });
                seam
            }
            Err(error) => {
                ledger.discard(&folder, &temporary, &temporary_path);
                Err(error)
            }
        }
    }

    /// The folder of `context` in `specs/`, made when it is missing.
    fn ensure_context(
        &self,
        context: &str,
        path: &str,
        ledger: &mut Ledger<'_>,
    ) -> Result<Handle, ArchiveError> {
        if let Some(folder) = context_folder(self.specs, context, path)? {
            return Ok(folder);
        }
        create_child_folder(self.specs, context, FolderPermissions::PlatformDefault)
            .map_err(|fault| ArchiveError::write(path, fault))?;
        ledger.done.push(Done::ContextFolder {
            name: context.to_owned(),
        });
        required_folder(self.specs, context, path)
    }
}

/// The check, just before a rename, that the file at `name` is the one the run checked: the same
/// file with the same owner, group and mode, still one link, and the same bytes.
fn recheck(
    folder: &Handle,
    name: &str,
    path: &str,
    checked: &FileFacts,
    before: &str,
) -> Result<(), ArchiveError> {
    let now = open_regular(folder, name, path)?.ok_or_else(|| ArchiveError::changed(path))?;
    if now.facts.links() != 1 {
        Err(ArchiveError::Linked {
            path: path.to_owned(),
        })
    } else if !checked.is_unchanged_by(&now.facts) || now.bytes != before.as_bytes() {
        Err(ArchiveError::changed(path))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::sys::{EntryKind, FileFacts, FileId};

    use super::{ArchiveError, judge_rewrite};

    fn facts(links: u64, group: u32) -> FileFacts {
        FileFacts::new(
            EntryKind::RegularFile,
            links,
            1000,
            group,
            0o640,
            FileId::new(1, 2),
        )
    }

    /// Spec §9.6 "Archive": a file is rewritten only with one link, when the user owns it and is
    /// in its group; each refusal names its own reason.
    #[test]
    fn a_file_of_two_links_another_owner_or_another_group_is_refused_with_its_reason() {
        let path = "specs/orders/spec.md";
        assert!(judge_rewrite(path, &facts(1, 20), true, &[20, 12]).is_ok());
        assert!(judge_rewrite(path, &facts(1, 12), true, &[20, 12]).is_ok());
        assert!(matches!(
            judge_rewrite(path, &facts(2, 20), true, &[20]),
            Err(ArchiveError::Linked { .. })
        ));
        assert!(matches!(
            judge_rewrite(path, &facts(1, 20), false, &[20]),
            Err(ArchiveError::Foreign { .. })
        ));
        assert!(matches!(
            judge_rewrite(path, &facts(1, 99), true, &[20, 12]),
            Err(ArchiveError::ForeignGroup { .. })
        ));
        // Another owner is named before another group.
        assert!(matches!(
            judge_rewrite(path, &facts(1, 99), false, &[20]),
            Err(ArchiveError::Foreign { .. })
        ));
    }
}
