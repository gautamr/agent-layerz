//! The capability for the layer cache root (spec §6 "The layer cache", decision-27; TASK-52,
//! TASK-53). The root is found by the component walk, so a link in its own path is followed with
//! each prefix checked, and a root that touches an account folder is refused before anything in
//! it is looked at. Nothing inside the cache is ever followed through a link.

use std::io::{self, Write};
use std::sync::atomic::{AtomicU64, Ordering};

use alz_core::account::{AccountFolders, IndexEntry, lies_within};
use alz_core::cache::{CacheBase, CacheLocation, DirKey, EntryName};
use alz_core::lock::ObjectId;
use alz_core::path::{AbsolutePath, Name, SafeRelPath};

use crate::fs::cache_error::{CacheError, IndexError};
use crate::fs::dir::Dir;
use crate::fs::read_below::read_segments_below;
use crate::fs::read_error::ReadError;
use crate::fs::walk::find;
use crate::fs::walk_error::WalkError;
use crate::fs::write_below::write_file_below;
use crate::sys::{
    EntryKind, Fault, FaultKind, FolderPermissions, Handle, child_status, create_child_file,
    create_child_folder, effective_user, ensure_child_folder, into_file, open_child_folder,
    remove_tree, rename_child, rename_child_without_replacing, status_of, unlink_child,
};

/// Counts the temporary names this process has made.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// How often a temporary name is tried when one is already taken.
const TEMP_ATTEMPTS: u8 = 16;

/// The longest content of an index entry: a SHA-256 id.
const INDEX_CAP: usize = 64;

/// The repository being built, as the command knows it: the path as written and its real path.
/// An absolute `XDG_CACHE_HOME` inside either is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryPaths {
    as_written: AbsolutePath,
    real: AbsolutePath,
}

impl RepositoryPaths {
    /// The repository at `as_written`, whose real path is `real`.
    #[must_use]
    pub const fn new(as_written: AbsolutePath, real: AbsolutePath) -> Self {
        Self { as_written, real }
    }

    /// The repository's path as written.
    #[must_use]
    pub const fn as_written(&self) -> &AbsolutePath {
        &self.as_written
    }

    /// The repository's real path.
    #[must_use]
    pub const fn real(&self) -> &AbsolutePath {
        &self.real
    }
}

/// A handle on the layer cache root: the only way to reach an entry in it.
#[derive(Debug)]
pub struct CacheDir {
    handle: Handle,
    real: AbsolutePath,
}

impl CacheDir {
    /// Opens the cache root at `location`, creating each missing folder of it with mode `0700`
    /// (an existing folder keeps its mode).
    ///
    /// The root is refused, before anything in it is looked at, when it touches an account folder
    /// (§9.1), and, for an absolute `XDG_CACHE_HOME`, when it lies inside the repository, as
    /// written and as a real path. A refusal creates no folder.
    ///
    /// # Errors
    ///
    /// [`CacheError::TouchesAccountFolder`], [`CacheError::InsideRepository`],
    /// [`CacheError::NotPrivate`] when the root is not owned by the effective user or can be
    /// written by group or others (checked with `fstat` on the handle that is kept),
    /// [`CacheError::Unusable`] when the root cannot be opened, and [`CacheError::Io`] when a
    /// folder cannot be created.
    pub fn open_or_create(
        location: &CacheLocation,
        folders: &AccountFolders,
        repository: &RepositoryPaths,
    ) -> Result<Self, CacheError> {
        refuse_inside(location, location.path(), &repository.as_written)?;
        let found = find(location.path(), folders).map_err(|error| match error {
            WalkError::Refused(_) => CacheError::TouchesAccountFolder,
            failure @ (WalkError::Missing
            | WalkError::NotADirectory
            | WalkError::TooManyLinks
            | WalkError::Io(_)) => CacheError::Unusable(failure),
        })?;
        let real = joined(&found.existing, &found.below)?;
        refuse_inside(location, &real, &repository.real)?;
        let handle = found
            .below
            .iter()
            .try_fold(found.handle, |parent, name| make_folder(&parent, name))?;
        let status = status_of(&handle).map_err(|fault| CacheError::Io(fault.into()))?;
        if status.is_private() {
            Ok(Self { handle, real })
        } else {
            Err(CacheError::NotPrivate)
        }
    }

    /// The real path of the cache root, for a program that has to be given a path (`git clone`).
    #[must_use]
    pub const fn real_path(&self) -> &AbsolutePath {
        &self.real
    }

    /// The entry called `name`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// [`CacheError::EntryNotDirectory`] when it is a link or anything else but a folder, which
    /// is never followed, [`CacheError::EntryNotOwned`] when the folder opened is not owned by
    /// the effective user (checked with `fstat` on that handle), and [`CacheError::Io`] for any
    /// other failure.
    pub fn entry(&self, name: &EntryName) -> Result<Option<Dir>, CacheError> {
        entry_below(&self.handle, name)
    }

    /// The content of the index entry for the pinned `path:` layer at `dir` and `commit`: the
    /// tree id it names. Only a regular file whose whole content is a lowercase object id counts;
    /// a missing entry, a link, a folder or any other content is a miss, `None`.
    #[must_use]
    pub fn read_index(&self, dir: DirKey, commit: ObjectId) -> Option<ObjectId> {
        match index_below(&self.handle, dir, commit) {
            IndexEntry::Tree(tree) => Some(tree),
            IndexEntry::Missing | IndexEntry::Invalid | IndexEntry::NotOwned => None,
        }
    }

    /// Writes the index entry for `dir` and `commit` with `tree` as its whole content, through a
    /// temporary file made exclusively with mode `0600` and a rename. An entry that already holds
    /// `tree` is left alone, and one that differs is replaced.
    ///
    /// # Errors
    ///
    /// [`IndexError::Blocked`] when a folder is at the name, and [`IndexError::Unwritable`] for
    /// any other failure, such as a read-only cache.
    pub fn write_index(
        &self,
        dir: DirKey,
        commit: ObjectId,
        tree: ObjectId,
    ) -> Result<(), IndexError> {
        let name = index_name(dir, commit);
        let text = name.to_string();
        let unwritable = |fault: Fault| IndexError::Unwritable(name, fault.into());
        if self.read_index(dir, commit) == Some(tree) {
            return Ok(());
        }
        match child_status(&self.handle, text.as_str()) {
            Ok(status) if status.kind() == EntryKind::Folder => {
                return Err(IndexError::Blocked(name));
            }
            Ok(_) => {}
            Err(fault) if fault.kind() == FaultKind::Missing => {}
            Err(fault) => return Err(unwritable(fault)),
        }
        let temporary = temporary_name();
        write_exclusively(&self.handle, &temporary, tree.to_string().as_bytes())
            .map_err(|error| IndexError::Unwritable(name, error))?;
        rename_child(&self.handle, temporary.as_str(), text.as_str()).map_err(|fault| {
            // The temporary file is ours; a failed removal leaves a `.tmp-` file that no
            // reader looks at.
            unlink_child(&self.handle, temporary.as_str()).unwrap_or_default();
            if fault.kind() == FaultKind::IsAFolder {
                IndexError::Blocked(name)
            } else {
                unwritable(fault)
            }
        })
    }
}

/// The entry called `name` below the cache root `root`, opened with `O_NOFOLLOW` and checked with
/// `fstat` on that handle: a folder owned by the effective user. `None` when there is none.
pub(super) fn entry_below(root: &Handle, name: &EntryName) -> Result<Option<Dir>, CacheError> {
    match open_child_folder(root, name.to_string()) {
        Ok(handle) => {
            let status = status_of(&handle).map_err(|fault| CacheError::Io(fault.into()))?;
            if status.owned_by_effective_user() {
                Ok(Some(Dir::from_handle(handle)))
            } else {
                Err(CacheError::EntryNotOwned(*name))
            }
        }
        Err(fault) => match fault.kind() {
            FaultKind::Missing => Ok(None),
            FaultKind::Link | FaultKind::NotAFolder => Err(CacheError::EntryNotDirectory(*name)),
            FaultKind::Exists
            | FaultKind::NotEmpty
            | FaultKind::IsAFolder
            | FaultKind::NoSuchDevice
            | FaultKind::Unsupported
            | FaultKind::Other => Err(CacheError::Io(fault.into())),
        },
    }
}

/// What the index entry for `dir` and `commit` below the cache root `root` holds: only a regular
/// file that this user owns and whose whole content is a lowercase object id is a tree.
pub(super) fn index_below(root: &Handle, dir: DirKey, commit: ObjectId) -> IndexEntry {
    let name = index_name(dir, commit).to_string();
    match read_segments_below(root, &[name.as_str()], INDEX_CAP) {
        Err(ReadError::Missing) => IndexEntry::Missing,
        Err(ReadError::NotRegular | ReadError::TooLarge | ReadError::Io(_)) => IndexEntry::Invalid,
        // Where the user cannot be told, no file is known to be this user's, so none is read.
        Ok(read) => effective_user().map_or(IndexEntry::NotOwned, |user| {
            index_read(read.owner(), read.into_bytes(), user)
        }),
    }
}

/// What a regular index file owned by `owner` holds, for the user `user`: a file that another user
/// owns is never read, whatever it holds.
fn index_read(owner: u32, bytes: Vec<u8>, user: u32) -> IndexEntry {
    if owner == user {
        String::from_utf8(bytes)
            .ok()
            .and_then(|text| ObjectId::try_from(text.as_str()).ok())
            .map_or(IndexEntry::Invalid, IndexEntry::Tree)
    } else {
        IndexEntry::NotOwned
    }
}

fn index_name(dir: DirKey, commit: ObjectId) -> EntryName {
    EntryName::PathIndex { dir, commit }
}

/// Refuses a cache root that is inside the repository when an absolute `XDG_CACHE_HOME` put it
/// there.
fn refuse_inside(
    location: &CacheLocation,
    root: &AbsolutePath,
    repository: &AbsolutePath,
) -> Result<(), CacheError> {
    match location.base() {
        CacheBase::XdgCacheHome if lies_within(root, repository) => {
            Err(CacheError::InsideRepository)
        }
        CacheBase::XdgCacheHome | CacheBase::Home => Ok(()),
    }
}

/// `existing` with the `below` names added.
pub(super) fn joined(existing: &AbsolutePath, below: &[Name]) -> Result<AbsolutePath, CacheError> {
    let parts = existing
        .components()
        .chain(below.iter().map(Name::as_str))
        .collect::<Vec<_>>();
    let text = format!("/{}", parts.join("/"));
    AbsolutePath::try_from(text.as_str())
        .map_err(|_not_absolute| CacheError::Io(io::Error::other("not an absolute path")))
}

/// Creates the folder `name` below `parent`, private to the owner (`0700`), and opens it. A folder
/// that is there already (another alz made it) is opened; one that is a link is refused.
fn make_folder(parent: &Handle, name: &Name) -> Result<Handle, CacheError> {
    ensure_child_folder(parent, name.as_str(), FolderPermissions::OwnerOnly)
        .map_err(|fault| CacheError::Io(fault.into()))?;
    open_child_folder(parent, name.as_str()).map_err(|fault| CacheError::Io(fault.into()))
}

/// `.tmp-<pid>-<n>`: a name no entry has, because entries start with `git2-`, `tree2@` or
/// `pathref@`.
fn temporary_name() -> String {
    format!(
        ".tmp-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

/// Writes `bytes` to a new file `name` below `parent`: it must not exist, is never reached
/// through a link and is private to the owner (`0600`).
fn write_exclusively(parent: &Handle, name: &str, bytes: &[u8]) -> io::Result<()> {
    let mut file = into_file(create_child_file(parent, name)?);
    file.write_all(bytes)?;
    file.sync_all()
}

/// A folder made in the cache root to be filled and then published under its final name.
///
/// It is `.tmp-<pid>-<n>`, made exclusively and private to the owner (`0700`), and its handle
/// is checked with `fstat`: a directory owned by this process's user. It is removed with
/// everything in it, without following a link, when it is dropped, unless it was published.
#[derive(Debug)]
pub struct TempEntry<'c> {
    cache: &'c CacheDir,
    name: String,
    dir: Dir,
    published: bool,
}

impl<'c> TempEntry<'c> {
    /// Makes a new temporary entry in `cache`.
    ///
    /// # Errors
    ///
    /// [`CacheError::TempEntryReplaced`] when the name was swapped before it was opened, and
    /// [`CacheError::Io`] for any other failure.
    pub fn create(cache: &'c CacheDir) -> Result<Self, CacheError> {
        let name = (0..TEMP_ATTEMPTS)
            .map(|_| temporary_name())
            .find_map(|name| {
                match create_child_folder(
                    &cache.handle,
                    name.as_str(),
                    FolderPermissions::OwnerOnly,
                ) {
                    Ok(()) => Some(Ok(name)),
                    Err(fault) if fault.kind() == FaultKind::Exists => None,
                    Err(fault) => Some(Err(CacheError::Io(fault.into()))),
                }
            })
            .unwrap_or_else(|| Err(CacheError::Io(io::Error::other("no free temporary name"))))?;
        let handle = open_child_folder(&cache.handle, &name).map_err(|fault| {
            if matches!(fault.kind(), FaultKind::Link | FaultKind::NotAFolder) {
                CacheError::TempEntryReplaced
            } else {
                CacheError::Io(fault.into())
            }
        })?;
        let status = status_of(&handle).map_err(|fault| CacheError::Io(fault.into()))?;
        if status.kind() == EntryKind::Folder && status.owned_by_effective_user() {
            Ok(Self {
                cache,
                name,
                dir: Dir::from_handle(handle),
                published: false,
            })
        } else {
            // Not ours: the name was swapped, so nothing is removed under it.
            Err(CacheError::TempEntryReplaced)
        }
    }

    /// The name of the entry, `.tmp-<pid>-<n>`, inside the cache root.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The handle on the entry, to read what was written there.
    #[must_use]
    pub const fn dir(&self) -> &Dir {
        &self.dir
    }

    /// Writes the file `path` in the entry, with its folders, and sets its mode to `0644`, or
    /// `0755` when `executable`, whatever the umask. Nothing is followed and nothing is replaced:
    /// a name that exists is an error.
    ///
    /// # Errors
    ///
    /// [`CacheError::Io`] for any failure, such as a file that is there already.
    pub fn write_file(
        &self,
        path: &SafeRelPath,
        bytes: &[u8],
        executable: bool,
    ) -> Result<(), CacheError> {
        write_file_below(self.dir.handle(), path, bytes, executable).map_err(CacheError::Io)
    }

    /// Moves the entry to `name` without replacing anything: an entry that is there already stays
    /// as it is, and is returned to be checked like a cached one, and this entry is removed.
    ///
    /// # Errors
    ///
    /// [`CacheError::EntryNotDirectory`] when what is there is a link or not a folder, and
    /// [`CacheError::Io`] for any other failure.
    pub fn publish(mut self, name: &EntryName) -> Result<Published, CacheError> {
        let target = name.to_string();
        match rename_child_without_replacing(
            &self.cache.handle,
            self.name.as_str(),
            target.as_str(),
        ) {
            Ok(()) => {
                self.published = true;
                Ok(Published::Created(self.dir.try_clone()?))
            }
            Err(fault) if matches!(fault.kind(), FaultKind::Exists | FaultKind::NotEmpty) => self
                .cache
                .entry(name)?
                .map(Published::Existing)
                .ok_or(CacheError::EntryVanished(*name)),
            Err(fault) => Err(CacheError::Io(fault.into())),
        }
    }
}

impl Drop for TempEntry<'_> {
    fn drop(&mut self) {
        if !self.published {
            // Best effort: a destructor never fails, and a `.tmp-` folder that stays is never read.
            remove_tree(&self.cache.handle, self.name.as_str()).unwrap_or_default();
        }
    }
}

/// What publishing a temporary entry did.
#[derive(Debug)]
pub enum Published {
    /// The entry was moved to its name; this is its handle.
    Created(Dir),
    /// An entry was there already and was left as it is; this is its handle, to be checked.
    Existing(Dir),
}

impl From<ReadError> for CacheError {
    fn from(error: ReadError) -> Self {
        Self::Io(io::Error::other(error))
    }
}

#[cfg(test)]
mod tests {
    use alz_core::account::IndexEntry;
    use alz_core::lock::ObjectId;

    use super::index_read;

    #[test]
    fn an_index_file_that_another_user_owns_is_not_read_whatever_it_holds() {
        let tree = "0123456789abcdef0123456789abcdef01234567";
        let expected = ObjectId::try_from(tree).expect("an id");
        assert_eq!(
            index_read(1000, tree.as_bytes().to_vec(), 1000),
            IndexEntry::Tree(expected)
        );
        assert_eq!(
            index_read(0, tree.as_bytes().to_vec(), 1000),
            IndexEntry::NotOwned
        );
        assert_eq!(
            index_read(1000, b"not an id".to_vec(), 1000),
            IndexEntry::Invalid
        );
    }
}
