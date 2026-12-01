//! The project memory store on disk, for `alz memory migrate` (spec §7.14 "The store", "Dry run,
//! then apply", §9.1 exception, decision-51 (c)): the one writer that puts anything in the store.
//!
//! [`MemoryStoreDir`] decides where the store is before anything is created: its real path, found
//! from the nearest folder that exists, must not lie in the repository, in an account folder or in
//! a git work tree (the checks `allowed.yaml` passes). Reading it creates nothing. [`StoreWriter`]
//! is the only value that writes: it creates the missing folders with mode `0700`, holds the lock
//! file `<store>/.alz/lock`, takes the backup in `<store>/.alz/backup/<UTC time>/` before the first
//! write, creates each new file with `O_EXCL` and mode `0600` so nothing is overwritten, and
//! replaces the index through a temporary file and a rename. Every name is opened relative to a
//! handle on the store, found one component at a time without following a link, so nothing on the
//! way can be swapped for a link between two steps.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use alz_core::Stripped;
use alz_core::account::{AccountFolders, lies_within};
use alz_core::memory::MemoryStore;
use alz_core::memory::migrate::{
    MAX_NOTE_BYTES, MigrationPlan, NoteName, SnapshotError, StoreFile, StoreSnapshot,
    backup_folder_name, ledger,
};
use alz_core::path::AbsolutePath;
use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};
use rustix::io::Errno;
use thiserror::Error;

use crate::account::{canonical, joined, make_folders, nearest_existing, work_tree_marker};
use crate::env::EnvSnapshot;
use crate::fs::{RepositoryPaths, open_real_dir};
use crate::resolve::folders::account_folders;

/// The folder inside the store that holds the lock and the backups.
const WORK_FOLDER: &str = ".alz";
/// The folder of backups inside [`WORK_FOLDER`].
const BACKUP_FOLDER: &str = "backup";
/// The lock file inside [`WORK_FOLDER`].
const LOCK_FILE: &str = "lock";
/// The most of one store file that is read to compare it with a source note: a migrated note is a
/// source note of at most 1 MiB with two keys added.
const MAX_STORE_FILE_READ: usize = 2 * MAX_NOTE_BYTES;
/// The most the store's index may hold.
const MAX_INDEX_BYTES: usize = 4 * 1024 * 1024;
/// Stands for the bytes of a store entry that has a note's name and cannot be read as a regular
/// file (a link, a folder): the name is taken, and its content is never the same as a source's.
const UNREADABLE_ENTRY: &[u8] = b"\0alz: a store entry that is not a regular file";

/// Why the store cannot be used.
#[derive(Debug, Error)]
pub enum StoreError {
    /// `HOME` is not an absolute path, so the store's `~/` has no meaning.
    #[error("HOME is not an absolute path, so the project store cannot be found")]
    HomeNotAbsolute,
    /// The store's real path lies where alz never writes.
    #[error(
        "the project store lies {0}; alz writes it nowhere else than outside every repository, account folder and git work tree"
    )]
    Place(StorePlace),
    /// A folder on the way to the store cannot be found, or is not a folder.
    #[error("a folder on the way to the project store cannot be used")]
    FolderUnusable,
    /// A missing folder could not be created.
    #[error("a missing folder of the project store could not be created")]
    FolderNotCreated,
    /// The store's index is not a regular file.
    #[error("the project store's index is not a regular file")]
    IndexNotRegular,
    /// The store's index is over 4 MiB.
    #[error("the project store's index is larger than 4 MiB")]
    IndexTooLarge,
    /// The store's folder does not describe one index and its notes.
    #[error(
        "the project store holds two files that are the name of the index, MEMORY.md, to the file system; keep one: {0}"
    )]
    Snapshot(#[from] SnapshotError),
    /// The lock file exists: another run, or one that was interrupted.
    #[error(
        "the lock file {0} exists; another alz memory migrate is running, or one was interrupted: remove the file if none is"
    )]
    LockHeld(Stripped),
    /// A system call failed.
    #[error("the project store cannot be read or written: {0}")]
    Io(#[from] io::Error),
}

impl From<Errno> for StoreError {
    fn from(errno: Errno) -> Self {
        Self::Io(errno.into())
    }
}

/// Where the store was found to lie, when that is somewhere alz never writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorePlace {
    /// Inside the repository.
    InsideRepository,
    /// Inside, or at, an account folder.
    InsideAccountFolder,
    /// Inside a git work tree: the `.git` that makes it one.
    InsideWorkTree(Stripped),
}

impl std::fmt::Display for StorePlace {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InsideRepository => formatter.write_str("inside the repository"),
            Self::InsideAccountFolder => formatter.write_str("inside an account folder"),
            Self::InsideWorkTree(marker) => {
                write!(formatter, "inside a git work tree (found {marker})")
            }
        }
    }
}

/// What the store held when it was read: the snapshot the plan is made from and the index as it
/// is, for the backup.
#[derive(Debug, Clone)]
pub struct StoreRead {
    snapshot: StoreSnapshot,
    index: Option<(NoteName, Vec<u8>)>,
}

impl StoreRead {
    /// The note files and the index, as the plan compares them.
    #[must_use]
    pub const fn snapshot(&self) -> &StoreSnapshot {
        &self.snapshot
    }
}

/// The project store of a repository: where it is, decided, and nothing created.
#[derive(Debug)]
pub struct MemoryStoreDir {
    folders: AccountFolders,
    repository: RepositoryPaths,
    /// The store as `HOME` names it.
    located: AbsolutePath,
    /// The real path of the nearest folder that exists, and the names below it that do not.
    real_ancestor: AbsolutePath,
    missing: Vec<String>,
}

impl MemoryStoreDir {
    /// Finds the store `store` names below `$HOME` and checks where it is, creating nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when `HOME` is not absolute, a folder on the way is not a folder, or the
    /// store's real path lies in `repository`, an account folder or a git work tree.
    pub fn locate(
        env: &EnvSnapshot,
        store: &MemoryStore,
        repository: RepositoryPaths,
    ) -> Result<Self, StoreError> {
        let home = env
            .home()
            .and_then(std::ffi::OsStr::to_str)
            .and_then(|text| AbsolutePath::try_from(text).ok())
            .ok_or(StoreError::HomeNotAbsolute)?;
        let path = store.path();
        let names: Vec<&str> = path
            .strip_prefix("~/")
            .unwrap_or_default()
            .split('/')
            .filter(|name| !name.is_empty())
            .collect();
        let located = joined(&home, &names);
        let (ancestor, missing) =
            nearest_existing(&located).map_err(|_unusable| StoreError::FolderUnusable)?;
        let real_ancestor =
            canonical(&ancestor).map_err(|_unresolved| StoreError::FolderUnusable)?;
        if !std::fs::metadata(real_ancestor.as_str()).is_ok_and(|status| status.is_dir()) {
            return Err(StoreError::FolderUnusable);
        }
        let this = Self {
            folders: account_folders(env),
            repository,
            located,
            real_ancestor,
            missing,
        };
        this.check_place(&this.would_be())?;
        Ok(this)
    }

    /// Where the store is, or would be once its missing folders exist: real folders only.
    fn would_be(&self) -> AbsolutePath {
        let names: Vec<&str> = self.missing.iter().map(String::as_str).collect();
        joined(&self.real_ancestor, &names)
    }

    /// Whether the store's place is one alz may write.
    fn check_place(&self, real: &AbsolutePath) -> Result<(), StoreError> {
        let inside_repository = [self.repository.real(), self.repository.as_written()]
            .into_iter()
            .any(|repository| lies_within(real, repository));
        if self.folders.touches(real) {
            Err(StoreError::Place(StorePlace::InsideAccountFolder))
        } else if inside_repository {
            Err(StoreError::Place(StorePlace::InsideRepository))
        } else {
            // The store's own folder counts: a store that is a git work tree lies in one.
            let probe = joined(real, &[WORK_FOLDER]);
            match work_tree_marker(&probe).or_else(|| work_tree_marker(&self.located)) {
                Some(marker) => Err(StoreError::Place(StorePlace::InsideWorkTree(
                    Stripped::from_untrusted(marker.as_str()),
                ))),
                None => Ok(()),
            }
        }
    }

    /// Whether the store folder exists.
    #[must_use]
    pub const fn exists(&self) -> bool {
        self.missing.is_empty()
    }

    /// Reads the store: its note files and its index. A store that does not exist is empty.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when the folder cannot be read, the index is not a regular file or is too
    /// large, or two files are the index's name to the file system.
    pub fn read(&self) -> Result<StoreRead, StoreError> {
        if self.exists() {
            read_store(&open_real_dir(Path::new(self.real_ancestor.as_str()))?)
        } else {
            Ok(StoreRead {
                snapshot: StoreSnapshot::default(),
                index: None,
            })
        }
    }

    /// Creates the missing folders with mode `0700`, takes the lock file and gives the one writer.
    ///
    /// # Errors
    ///
    /// [`StoreError`] when a folder cannot be made, the real place no longer passes the checks, or
    /// the lock file exists.
    pub fn open_for_write(&self) -> Result<StoreWriter, StoreError> {
        if !self.missing.is_empty() {
            make_folders(&self.real_ancestor, &self.missing)
                .map_err(|_failed| StoreError::FolderNotCreated)?;
        }
        let real = canonical(&self.would_be()).map_err(|_unresolved| StoreError::FolderUnusable)?;
        self.check_place(&real)?;
        let store = open_real_dir(Path::new(real.as_str()))?;
        let work = open_work_folder(&store)?;
        let lock = fs::openat(
            &work,
            LOCK_FILE,
            OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::RUSR | Mode::WUSR,
        )
        .map_err(|errno| match errno {
            Errno::EXIST => StoreError::LockHeld(Stripped::from_untrusted(
                joined(&real, &[WORK_FOLDER, LOCK_FILE]).as_str(),
            )),
            other => StoreError::from(other),
        })?;
        // The writer exists from here, so a lock file whose process id cannot be written is
        // removed when it is dropped.
        let writer = StoreWriter { store, work };
        writeln!(std::fs::File::from(lock), "{}", std::process::id())?;
        Ok(writer)
    }
}

/// Opens `.alz` in the store, making it with mode `0700` when it is missing.
fn open_work_folder(store: &OwnedFd) -> Result<OwnedFd, StoreError> {
    match fs::mkdirat(store, WORK_FOLDER, Mode::RWXU) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(errno) => return Err(errno.into()),
    }
    open_folder(store, WORK_FOLDER).map_err(StoreError::from)
}

fn open_folder(parent: &OwnedFd, name: &str) -> Result<OwnedFd, Errno> {
    fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
}

/// Lists the store and reads its files, never following a link.
fn read_store(store: &OwnedFd) -> Result<StoreRead, StoreError> {
    let listed: Vec<(NoteName, FileType)> = fs::Dir::read_from(store)?
        .map(|entry| entry.map_err(StoreError::from))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .filter_map(|entry| {
            let name = entry.file_name().to_str().ok()?;
            let note = NoteName::try_from(name).ok()?;
            Some((note, entry.file_type()))
        })
        .collect();
    let (indexes, notes): (Vec<_>, Vec<_>) =
        listed.into_iter().partition(|(name, _)| name.is_index());
    let files: BTreeMap<NoteName, StoreFile> = notes
        .into_iter()
        .map(|(name, kind)| {
            let bytes = read_regular(store, name.as_str(), kind, MAX_STORE_FILE_READ);
            let file = StoreFile::of(bytes.as_deref().unwrap_or(UNREADABLE_ENTRY));
            (name, file)
        })
        .collect();
    // The caller's duty (decision-51): one file named like the index is the index; another one is
    // listed among the notes, so that the snapshot refuses a store the index cannot be told in.
    let mut named = indexes.into_iter();
    let index = named
        .next()
        .map(|(name, kind)| {
            read_exact_regular(store, name.as_str(), kind, MAX_INDEX_BYTES)
                .map(|bytes| (name, bytes))
        })
        .transpose()?;
    let extra = named.map(|(name, kind)| {
        let bytes = read_regular(store, name.as_str(), kind, MAX_STORE_FILE_READ);
        (
            name,
            StoreFile::of(bytes.as_deref().unwrap_or(UNREADABLE_ENTRY)),
        )
    });
    let snapshot = StoreSnapshot::new(files.into_iter().chain(extra), index.clone())?;
    Ok(StoreRead { snapshot, index })
}

/// The first `cap` bytes of the regular file `name`, or nothing when it is not one or cannot be
/// read.
fn read_regular(store: &OwnedFd, name: &str, kind: FileType, cap: usize) -> Option<Vec<u8>> {
    (kind == FileType::RegularFile)
        .then(|| open_regular(store, name))
        .and_then(Result::ok)
        .and_then(|file| {
            use std::io::Read as _;
            let mut bytes = Vec::new();
            std::fs::File::from(file)
                .take(u64::try_from(cap).unwrap_or(u64::MAX))
                .read_to_end(&mut bytes)
                .ok()
                .map(|_read| bytes)
        })
}

/// All of the regular file `name`, which must be at most `cap` bytes.
fn read_exact_regular(
    store: &OwnedFd,
    name: &str,
    kind: FileType,
    cap: usize,
) -> Result<Vec<u8>, StoreError> {
    use std::io::Read as _;
    if kind != FileType::RegularFile {
        return Err(StoreError::IndexNotRegular);
    }
    let file = open_regular(store, name).map_err(|_not_regular| StoreError::IndexNotRegular)?;
    let mut bytes = Vec::new();
    std::fs::File::from(file)
        .take(u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() > cap {
        Err(StoreError::IndexTooLarge)
    } else {
        Ok(bytes)
    }
}

/// Opens `name` below the store without following a link, and checks with `fstat` that what was
/// opened is a regular file.
fn open_regular(store: &OwnedFd, name: &str) -> Result<OwnedFd, Errno> {
    let file = fs::openat(
        store,
        name,
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::NOCTTY | OFlags::CLOEXEC,
        Mode::empty(),
    )?;
    let status = fs::fstat(&file)?;
    if FileType::from_raw_mode(status.st_mode) == FileType::RegularFile {
        Ok(file)
    } else {
        Err(Errno::INVAL)
    }
}

/// Why a run stopped part way, and what it had written. The files that were created stay, with the
/// ledger that lists every file the run meant to add.
#[derive(Debug)]
pub struct ApplyError {
    /// What failed.
    pub failure: ApplyFailure,
    /// The files created before the failure, in order.
    pub written: Vec<NoteName>,
    /// The backup folder below the store, which holds the ledger.
    pub backup: String,
}

/// What stopped a run.
#[derive(Debug, Error)]
pub enum ApplyFailure {
    /// The backup could not be taken: nothing was written to the store.
    #[error("the backup cannot be taken, so nothing was written: {0}")]
    Backup(#[source] io::Error),
    /// A file of the plan already exists: it appeared since the plan was made, or the file system
    /// treats its name as a file it holds.
    #[error("{0} already exists in the project store; it was not overwritten")]
    Clash(NoteName),
    /// A file could not be written.
    #[error("{name} cannot be written: {error}")]
    Write {
        /// The file.
        name: NoteName,
        /// The system's error.
        #[source]
        error: io::Error,
    },
    /// The index could not be replaced.
    #[error("the index cannot be replaced: {0}")]
    Index(#[source] io::Error),
    /// The index changed while the run was writing (a Claude session saved it): it was not
    /// replaced, and the notes written so far stay.
    #[error("the index changed while it was being written, so it was not replaced")]
    IndexChanged,
}

/// What a run wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// The files created, in plan order.
    pub files: Vec<NoteName>,
    /// The index that was written, when one was.
    pub index: Option<NoteName>,
    /// The backup folder below the store: `.alz/backup/<UTC time>`.
    pub backup: String,
}

/// The store's one writer, holding its lock file. Dropping it removes the lock file.
#[derive(Debug)]
pub struct StoreWriter {
    store: OwnedFd,
    work: OwnedFd,
}

impl StoreWriter {
    /// Reads the store now that nobody else is writing it.
    ///
    /// # Errors
    ///
    /// As [`MemoryStoreDir::read`].
    pub fn read(&self) -> Result<StoreRead, StoreError> {
        read_store(&self.store)
    }

    /// Applies `plan`, which was made from `current`, the store as [`read`](Self::read) gave it.
    /// Before the first write the backup is taken: the store's index and the ledger of the files to
    /// add. Each new file is created with `O_EXCL` and mode `0600`; the first that exists stops
    /// the run, which reports what was written so far. The index is replaced through a temporary
    /// file and a rename, under the name it has.
    ///
    /// # Errors
    ///
    /// [`ApplyError`] naming the failure, the files written and the backup folder.
    pub fn apply(&self, plan: &MigrationPlan, current: &StoreRead) -> Result<Written, ApplyError> {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let time = backup_folder_name(seconds);
        let backup = format!("{WORK_FOLDER}/{BACKUP_FOLDER}/{time}");
        let failed = |failure, written: Vec<NoteName>| ApplyError {
            failure,
            written,
            backup: backup.clone(),
        };
        self.take_backup(&time, plan, current)
            .map_err(|error| failed(ApplyFailure::Backup(error), Vec::new()))?;
        let mut written = Vec::new();
        for file in plan.new_files() {
            match create_new(&self.store, file.name().as_str(), file.bytes()) {
                Ok(()) => written.push(file.name().clone()),
                Err(Errno::EXIST) => {
                    return Err(failed(ApplyFailure::Clash(file.name().clone()), written));
                }
                Err(errno) => {
                    return Err(failed(
                        ApplyFailure::Write {
                            name: file.name().clone(),
                            error: errno.into(),
                        },
                        written,
                    ));
                }
            }
        }
        let index = match plan.index().write() {
            Some(write) => {
                let held = current.index.as_ref().map(|(_, bytes)| bytes.as_slice());
                replace_index(
                    &self.store,
                    write.name().as_str(),
                    write.merged().bytes(),
                    held,
                )
                .map_err(|error| {
                    let failure = match error {
                        IndexFailure::Changed => ApplyFailure::IndexChanged,
                        IndexFailure::Io(error) => ApplyFailure::Index(error),
                    };
                    failed(failure, written.clone())
                })?;
                Some(write.name().clone())
            }
            None => None,
        };
        Ok(Written {
            files: written,
            index,
            backup,
        })
    }

    /// Makes `.alz/backup/<time>/`, with mode `0700`, and puts the index and the ledger in it. A
    /// backup folder of that time that exists is an error: one run never writes into another's.
    fn take_backup(&self, time: &str, plan: &MigrationPlan, current: &StoreRead) -> io::Result<()> {
        match fs::mkdirat(&self.work, BACKUP_FOLDER, Mode::RWXU) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(errno) => return Err(errno.into()),
        }
        let backups = open_folder(&self.work, BACKUP_FOLDER)?;
        fs::mkdirat(&backups, time, Mode::RWXU)?;
        let folder = open_folder(&backups, time)?;
        if let Some((name, bytes)) = &current.index {
            create_new(&folder, name.as_str(), bytes).map_err(io::Error::from)?;
        }
        create_new(&folder, "ledger.txt", ledger(plan).as_bytes()).map_err(io::Error::from)
    }
}

impl Drop for StoreWriter {
    fn drop(&mut self) {
        // A lock file that cannot be removed is reported by the next run; a destructor cannot
        // fail.
        match fs::unlinkat(&self.work, LOCK_FILE, AtFlags::empty()) {
            Ok(()) | Err(_) => {}
        }
    }
}

/// Creates `name` below `directory` with mode `0600`, only if it does not exist, and writes it.
fn create_new(directory: &OwnedFd, name: &str, bytes: &[u8]) -> Result<(), Errno> {
    let file = fs::openat(
        directory,
        name,
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::RUSR | Mode::WUSR,
    )?;
    fs::fchmod(&file, Mode::RUSR | Mode::WUSR)?;
    let mut handle = std::fs::File::from(file);
    handle
        .write_all(bytes)
        .and_then(|()| handle.sync_all())
        .map_err(|error| {
            error
                .raw_os_error()
                .map_or(Errno::IO, Errno::from_raw_os_error)
        })
}

/// Why the index was not replaced.
enum IndexFailure {
    /// The index is not what the plan was made from.
    Changed,
    /// A system call failed.
    Io(io::Error),
}

/// Replaces `name` with `bytes`: a temporary file in the same folder, written in full, then
/// renamed over it. Just before the rename the index is opened again, without following a link,
/// and must still hold `expected` (or still not exist, for `None`): a Claude session that saved
/// the index since the plan was made is not overwritten. The temporary file is removed on a
/// failure after this run created it, and never when it was not this run's (`create_new`
/// failed, so the name belongs to someone else).
fn replace_index(
    store: &OwnedFd,
    name: &str,
    bytes: &[u8],
    expected: Option<&[u8]>,
) -> Result<(), IndexFailure> {
    let temp = format!(".{name}.{}.tmp", std::process::id());
    create_new(store, &temp, bytes).map_err(|errno| IndexFailure::Io(errno.into()))?;
    let outcome = if index_is(store, name, expected) {
        fs::renameat(store, temp.as_str(), store, name)
            .map_err(|errno| IndexFailure::Io(errno.into()))
    } else {
        Err(IndexFailure::Changed)
    };
    if outcome.is_err() {
        // This run made the temporary file; a failure to remove it is reported by nothing else.
        match fs::unlinkat(store, temp.as_str(), AtFlags::empty()) {
            Ok(()) | Err(_) => {}
        }
    }
    outcome
}

/// Whether the index `name` still holds `expected`, or does not exist when `expected` is `None`.
fn index_is(store: &OwnedFd, name: &str, expected: Option<&[u8]>) -> bool {
    match expected {
        Some(held) => read_regular(store, name, FileType::RegularFile, MAX_INDEX_BYTES)
            .is_some_and(|now| now == held),
        None => matches!(
            fs::statat(store, name, AtFlags::SYMLINK_NOFOLLOW),
            Err(Errno::NOENT)
        ),
    }
}
