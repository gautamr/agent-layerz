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

use crate::fs::read_below::read_at_most;
use crate::fs::read_error::ReadError;
use crate::fs::repo_root::archive_error::ArchiveError;
use crate::fs::repo_root::probe::{Below, step_into};
use crate::fs::repo_root::write::temporary_name;
use crate::sys::{
    FaultKind, FileFacts, FileId, FilePermissions, FolderPermissions, Handle, Wait, child_status,
    create_child_file, create_child_file_as, create_child_folder, duplicate, effective_groups,
    file_facts, into_file, link_child, move_child_folder_without_replacing, open_child_file,
    remove_child_folder, rename_child, set_file_group, set_file_permissions, status_of,
    unlink_child,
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
struct Opened {
    facts: FileFacts,
    bytes: Vec<u8>,
}

fn kept_path(change: &str, name: &str) -> String {
    format!("specs/changes/{change}/{name}")
}

/// Opens the regular file `name` in `folder` without following a link and reads it. A file that is
/// not there is `None`; a link, a folder, a pipe or a file over 1 MiB is not what the run read.
fn open_regular(folder: &Handle, name: &str, path: &str) -> Result<Option<Opened>, ArchiveError> {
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
    if facts.kind() != crate::sys::EntryKind::RegularFile {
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

/// The checks before the first write (spec §9.6 "Archive"): each file to rewrite, each file to
/// create, each file of the change's folder and the archive folder.
pub(super) fn verify(specs: &Handle, plan: &ArchivePlan) -> Result<Verified, ArchiveError> {
    let expected = plan
        .files()
        .iter()
        .map(|file| check_file(specs, file))
        .collect::<Result<Vec<_>, _>>()?;
    let changes = required_folder(specs, "changes", "specs/changes/")?;
    let change = plan.change().as_str();
    let change_path = format!("specs/changes/{change}/");
    let folder = required_folder(&changes, change, &change_path)?;
    plan.folder().files().iter().try_for_each(|(name, bytes)| {
        let path = kept_path(change, name.as_str());
        match open_regular(&folder, name.as_str(), &path)? {
            Some(opened) if opened.bytes == bytes.as_bytes() => Ok(()),
            Some(_) | None => Err(ArchiveError::changed(&path)),
        }
    })?;
    let target_path = format!("specs/archive/{}/", plan.target().as_str());
    match step_into(specs, "archive")
        .map_err(|source| ArchiveError::read("specs/archive/", source))?
    {
        Below::Folder(archive) => match child_status(&archive, plan.target().as_str()) {
            Ok(_) => Err(ArchiveError::changed(&target_path)),
            Err(fault) if fault.kind() == FaultKind::Missing => Ok(()),
            Err(fault) => Err(ArchiveError::read(&target_path, fault)),
        },
        Below::Stop(alz_core::render::write_plan::Observed::Absent) => Ok(()),
        Below::Stop(_) => Err(ArchiveError::changed("specs/archive/")),
    }?;
    Ok(Verified { expected, changes })
}

/// The checks, then `specs/archive/` opened or created: from here on the run has written.
pub(super) fn prepare<'l>(
    specs: &'l Handle,
    plan: &ArchivePlan,
) -> Result<Prepared<'l>, ArchiveError> {
    let Verified { expected, changes } = verify(specs, plan)?;
    let read = |source: io::Error| ArchiveError::read("specs/archive/", source);
    let (archive, created_archive) = match step_into(specs, "archive").map_err(read)? {
        Below::Folder(handle) => (handle, false),
        Below::Stop(alz_core::render::write_plan::Observed::Absent) => {
            let created =
                match create_child_folder(specs, "archive", FolderPermissions::PlatformDefault) {
                    Ok(()) => true,
                    Err(fault) if fault.kind() == FaultKind::Exists => false,
                    Err(fault) => return Err(ArchiveError::write("specs/archive/", fault)),
                };
            match step_into(specs, "archive").map_err(read)? {
                Below::Folder(handle) => (handle, created),
                Below::Stop(_) => return Err(ArchiveError::changed("specs/archive/")),
            }
        }
        Below::Stop(_) => return Err(ArchiveError::changed("specs/archive/")),
    };
    Ok(Prepared {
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
    /// A file is in place.
    AfterFile {
        /// The path of the file, from the repository root.
        path: &'a str,
    },
    /// Every file is in place and the folder is about to move.
    BeforeMove,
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

/// What the write did, so that a failure can be undone.
#[derive(Debug)]
enum Done {
    /// A context folder the run created.
    ContextFolder { name: String },
    /// `specs/archive/`, which the run created.
    ArchiveFolder,
    /// A file the run rewrote: the file at `index` of the plan, its folder, the file that was
    /// written (from its temporary file) and the facts of the file it replaced.
    Rewrote {
        index: usize,
        folder: Handle,
        written: FileId,
        replaced: FileFacts,
    },
    /// A file the run created.
    Created {
        index: usize,
        folder: Handle,
        written: FileId,
    },
}

/// What happened to a file when the write was undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undone {
    /// The path of the file, from the repository root.
    pub path: String,
    /// Whether the run had created the file, and not rewritten it.
    pub created: bool,
    /// Whether the file is as it was, or the cause it is not.
    pub outcome: Result<(), String>,
}

/// A write that failed: the error, and what was undone after it.
#[derive(Debug)]
pub struct WriteFailure {
    /// The first error.
    pub error: ArchiveError,
    /// Each file that had been written, in path order, and whether it was restored.
    pub undone: Vec<Undone>,
}

/// A run that has passed its checks and has `specs/archive/` open, and whose write is next.
#[derive(Debug)]
pub struct Prepared<'l> {
    specs: &'l Handle,
    expected: Vec<Expected>,
    changes: Handle,
    archive: Handle,
    created_archive: bool,
}

const CHANGED_SINCE_WRITTEN: &str = "changed since alz spec archive wrote it";

/// Writes `bytes` to the open new file and syncs it.
fn write_and_sync(handle: &Handle, bytes: &[u8]) -> io::Result<()> {
    let mut file = into_file(duplicate(handle)?);
    file.write_all(bytes)?;
    file.sync_all()
}

/// Removes the temporary file `name`, on a best-effort basis: the error that is reported is the
/// first one.
fn discard(folder: &Handle, name: &str) {
    match unlink_child(folder, name) {
        Ok(()) | Err(_) => {}
    }
}

/// A temporary file in `folder` that holds `bytes`, with the group and the permission bits of the
/// file it replaces (first the group, then the bits, so a shared file stays shared with its group
/// only). It is given back with the file's identity, which a rename keeps.
fn stage_rewrite(
    folder: &Handle,
    temporary: &str,
    bytes: &[u8],
    replaced: &FileFacts,
) -> io::Result<FileId> {
    let handle = create_child_file(folder, temporary)?;
    write_and_sync(&handle, bytes)?;
    set_file_group(&handle, replaced.group())?;
    set_file_permissions(&handle, replaced.kept_permissions())?;
    Ok(status_of(&handle)?.id())
}

impl Prepared<'_> {
    /// Writes the plan: each file in path order, then the folder. A failure undoes what was written.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`]: the first error, and what was undone.
    pub fn write(self, plan: &ArchivePlan) -> Result<(), WriteFailure> {
        self.write_with(plan, &mut NoFaults)
    }

    /// [`write`](Self::write) with a seam at each step, so that a test can fail the write or change
    /// a file between two steps, which only a race does on a real disk.
    ///
    /// # Errors
    ///
    /// [`WriteFailure`]: the first error, and what was undone.
    pub fn write_with(
        self,
        plan: &ArchivePlan,
        faults: &mut impl WriteFaults,
    ) -> Result<(), WriteFailure> {
        let mut done = Vec::new();
        if self.created_archive {
            done.push(Done::ArchiveFolder);
        }
        match self.run(plan, faults, &mut done) {
            Ok(()) => Ok(()),
            Err(error) => Err(WriteFailure {
                error,
                undone: self.undo(plan, done),
            }),
        }
    }

    /// Removes `specs/archive/` when this run created it, which it did not fill: a run that stops
    /// after the checks and before the write, such as one whose diff cannot be printed.
    pub fn abandon(self) {
        if self.created_archive {
            remove_empty(self.specs, "archive");
        }
    }

    /// The files, then the move. The steps are effects, so they are a loop.
    fn run(
        &self,
        plan: &ArchivePlan,
        faults: &mut impl WriteFaults,
        done: &mut Vec<Done>,
    ) -> Result<(), ArchiveError> {
        for (index, (file, expected)) in plan.files().iter().zip(&self.expected).enumerate() {
            let path = file.file().path_text();
            let step = match expected {
                Expected::Rewrite(facts) => self.rewrite(plan, index, facts, faults)?,
                Expected::Create => self.create(plan, index, faults, done)?,
            };
            done.push(step);
            faults
                .at(WriteStep::AfterFile { path: &path })
                .map_err(|source| ArchiveError::write(&path, source))?;
        }
        let change = plan.change().as_str();
        let change_path = format!("specs/changes/{change}/");
        faults
            .at(WriteStep::BeforeMove)
            .map_err(|source| ArchiveError::write(&change_path, source))?;
        move_child_folder_without_replacing(
            &self.changes,
            change,
            &self.archive,
            plan.target().as_str(),
        )
        .map_err(|fault| ArchiveError::write(&change_path, fault))
    }

    /// The file at `index` of the plan as a temporary file renamed over the old one, after the
    /// check that the old one is still the one the run checked.
    fn rewrite(
        &self,
        plan: &ArchivePlan,
        index: usize,
        replaced: &FileFacts,
        faults: &mut impl WriteFaults,
    ) -> Result<Done, ArchiveError> {
        let file = plan
            .files()
            .get(index)
            .ok_or_else(|| ArchiveError::changed(""))?;
        let path = file.file().path_text();
        let name = file.file().kind().file_name();
        let folder = context_folder(self.specs, file.file().context().as_str(), &path)?
            .ok_or_else(|| ArchiveError::changed(&path))?;
        let temporary = temporary_name();
        let staged = stage_rewrite(&folder, &temporary, file.after().as_bytes(), replaced)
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
            Ok(written) => Ok(Done::Rewrote {
                index,
                folder,
                written,
                replaced: *replaced,
            }),
            Err(error) => {
                discard(&folder, &temporary);
                Err(error)
            }
        }
    }

    /// The file at `index` of the plan as a temporary file linked to its name, which fails when
    /// anything is there. A context folder that is missing is made first.
    fn create(
        &self,
        plan: &ArchivePlan,
        index: usize,
        faults: &mut impl WriteFaults,
        done: &mut Vec<Done>,
    ) -> Result<Done, ArchiveError> {
        let file = plan
            .files()
            .get(index)
            .ok_or_else(|| ArchiveError::changed(""))?;
        let path = file.file().path_text();
        let name = file.file().kind().file_name();
        let context = file.file().context().as_str();
        let folder = self.ensure_context(context, &path, done)?;
        let temporary = temporary_name();
        let linked = create_child_file_as(
            &folder,
            temporary.as_str(),
            FilePermissions::Umasked(CREATED_FILE_BITS),
        )
        .map_err(io::Error::from)
        .and_then(|handle| {
            write_and_sync(&handle, file.after().as_bytes())?;
            Ok(status_of(&handle)?.id())
        })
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
        discard(&folder, &temporary);
        linked.map(|written| Done::Created {
            index,
            folder,
            written,
        })
    }

    /// The folder of `context` in `specs/`, made when it is missing.
    fn ensure_context(
        &self,
        context: &str,
        path: &str,
        done: &mut Vec<Done>,
    ) -> Result<Handle, ArchiveError> {
        if let Some(folder) = context_folder(self.specs, context, path)? {
            return Ok(folder);
        }
        create_child_folder(self.specs, context, FolderPermissions::PlatformDefault)
            .map_err(|fault| ArchiveError::write(path, fault))?;
        done.push(Done::ContextFolder {
            name: context.to_owned(),
        });
        required_folder(self.specs, context, path)
    }

    /// Undoes what was written, last first (spec §9.6 "Archive"): a rewritten file is written back
    /// from the bytes the run read, a created file is unlinked, each only while the name still
    /// holds what archive wrote, and the folders the run created are removed when empty. The files
    /// are reported in path order.
    fn undo(&self, plan: &ArchivePlan, done: Vec<Done>) -> Vec<Undone> {
        let mut undone: Vec<Undone> = done
            .into_iter()
            .rev()
            .filter_map(|step| match step {
                Done::Rewrote {
                    index,
                    folder,
                    written,
                    replaced,
                } => plan
                    .files()
                    .get(index)
                    .map(|file| restore(file, &folder, written, &replaced)),
                Done::Created {
                    index,
                    folder,
                    written,
                } => plan
                    .files()
                    .get(index)
                    .map(|file| remove_created(file, &folder, written)),
                Done::ContextFolder { name } => {
                    remove_empty(self.specs, &name);
                    None
                }
                Done::ArchiveFolder => {
                    remove_empty(self.specs, "archive");
                    None
                }
            })
            .collect();
        undone.reverse();
        undone
    }
}

/// Removes the folder `name` in `specs/` when it is empty; any other outcome leaves it.
fn remove_empty(specs: &Handle, name: &str) {
    match remove_child_folder(specs, name) {
        Ok(()) | Err(_) => {}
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
            | ArchiveError::Lock(_)
            | ArchiveError::Linked { .. }
            | ArchiveError::Foreign { .. }
            | ArchiveError::ForeignGroup { .. }
            | ArchiveError::Read { .. }
            | ArchiveError::Write { .. } => Err(error),
        })?
        .is_some_and(|now| now.facts.id() == written && now.bytes == bytes.as_bytes()))
}

/// Writes the old bytes of a rewritten file back, the same way, while the name still holds what
/// archive wrote.
fn restore(file: &FilePlan, folder: &Handle, written: FileId, replaced: &FileFacts) -> Undone {
    let path = file.file().path_text();
    let name = file.file().kind().file_name();
    let outcome = match still_written(folder, name, &path, written, file.after()) {
        Ok(true) => {
            let temporary = temporary_name();
            let put_back = stage_rewrite(
                folder,
                &temporary,
                file.before().unwrap_or_default().as_bytes(),
                replaced,
            )
            .and_then(|_| rename_child(folder, temporary.as_str(), name).map_err(io::Error::from));
            if put_back.is_err() {
                discard(folder, &temporary);
            }
            put_back.map_err(|source| source.to_string())
        }
        Ok(false) => Err(CHANGED_SINCE_WRITTEN.to_owned()),
        Err(error) => Err(error.to_string()),
    };
    Undone {
        path,
        created: false,
        outcome,
    }
}

/// Unlinks a created file while the name still holds what archive wrote.
fn remove_created(file: &FilePlan, folder: &Handle, written: FileId) -> Undone {
    let path = file.file().path_text();
    let name = file.file().kind().file_name();
    let outcome = match still_written(folder, name, &path, written, file.after()) {
        Ok(true) => unlink_child(folder, name).map_err(|fault| fault.to_string()),
        Ok(false) => Err(CHANGED_SINCE_WRITTEN.to_owned()),
        Err(error) => Err(error.to_string()),
    };
    Undone {
        path,
        created: true,
        outcome,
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
