//! The names behind the warning `memory-migrate` (spec §7.14 "Detecting unmigrated memory",
//! §9.1): the notes of `<account>/projects/<key>/memory/` in each account folder that
//! `alz doctor` counts, against the notes of the project store.
//!
//! Only directory listings are made of the account folders and the store, and no file in either is
//! opened. A name is taken from a listing entry whose kind the listing itself reports as a regular
//! file, so a link, a folder or a pipe is never a note and a note is never `stat`ed. The path to
//! the memory folder may itself pass through links (a linked `projects/`): `canonicalize` follows
//! them, and the folder is listed only when its real path lies in an account folder, which is how
//! one folder reached twice is counted once ([`memory_folders`]). The one file that is opened is
//! the repository's own `.git` pointer, through the repository-root capability, which opens it
//! without following a link or blocking on a pipe.

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Component, Path, PathBuf};

use alz_core::memory::MemoryStore;
use alz_core::memory::migrate::{NoteName, ProjectKey, missing_from_store};
use alz_core::path::AbsolutePath;
use alz_core::render::write_plan::Observed;

use crate::account_names::{MemoryFolder, existing_account_folders, memory_folders};
use crate::env::EnvSnapshot;
use crate::fs::RepoRoot;

/// An account folder whose memory folder for this repository holds notes the store lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmigratedFolder {
    /// The account folder, written from `~/` when it lies in the home folder.
    pub shown: String,
    /// How many of its notes the store does not hold; never zero.
    pub missing: NonZeroUsize,
}

/// The account folders, in the order `alz doctor` counts them, whose memory folder for the
/// repository at `root`, opened as `repository`, holds `*.md` names that `store` lacks. A memory
/// folder whose real path does not lie in an account folder is not listed, and one that was
/// already listed under an earlier account folder (a linked `projects/`) is left out. The key is
/// the one of the main worktree's root, or `CLAUDE_CODE_PROJECT_DIR_NAME`; a key that cannot be
/// named gives no folder.
#[must_use]
pub fn unmigrated_memory(
    env: &EnvSnapshot,
    repository: &RepoRoot,
    root: &AbsolutePath,
    store: &MemoryStore,
) -> Vec<UnmigratedFolder> {
    let Some(key) = project_key(env, repository, root) else {
        return Vec::new();
    };
    let held = store_names(env, store);
    let home = env.home().map(Path::new).filter(|home| home.is_absolute());
    memory_folders(env, &key)
        .into_iter()
        .filter_map(|located| match located.folder {
            MemoryFolder::Inside(real) => Some((located.account, real)),
            MemoryFolder::OutsideAccounts => None,
        })
        .filter_map(|(account, real)| {
            NonZeroUsize::new(missing_from_store(&note_names(&real), &held)).map(|missing| {
                UnmigratedFolder {
                    shown: shown(&account, home),
                    missing,
                }
            })
        })
        .collect()
}

/// The notes of the project store that the memory folder of one account folder lacks, for account
/// mode (spec §7.14 "Memory mode"): the same names-only listing as [`unmigrated_memory`], the
/// other way round. `account` is the account folder as the listing of `$HOME` names it (for
/// instance `~/.claude-work`); it has to be one that `alz doctor` counts. `shown` is the account's
/// memory folder for this repository, which need not exist yet (then it holds no note). `None`
/// when the key cannot be named, the account is not a counted account folder, its memory folder
/// leaves the account folders, or the store has no note the folder lacks.
#[must_use]
pub fn store_notes_missing_from(
    env: &EnvSnapshot,
    repository: &RepoRoot,
    root: &AbsolutePath,
    store: &MemoryStore,
    account: &Path,
) -> Option<UnmigratedFolder> {
    let key = project_key(env, repository, root)?;
    existing_account_folders(env)
        .iter()
        .any(|counted| counted == account)
        .then_some(())?;
    let held = match memory_folders(env, &key)
        .into_iter()
        .find(|located| located.account == account)
        .map(|located| located.folder)
    {
        Some(MemoryFolder::Inside(real)) => note_names(&real),
        Some(MemoryFolder::OutsideAccounts) => return None,
        None => Vec::new(),
    };
    let home = env.home().map(Path::new).filter(|home| home.is_absolute());
    let folder = account.join("projects").join(key.as_str()).join("memory");
    NonZeroUsize::new(missing_from_store(&store_names(env, store), &held)).map(|missing| {
        UnmigratedFolder {
            shown: format!("{}/", shown(&folder, home)),
            missing,
        }
    })
}

/// The key of the repository: the override when `CLAUDE_CODE_PROJECT_DIR_NAME` is set, else the
/// key of the main worktree's root.
fn project_key(
    env: &EnvSnapshot,
    repository: &RepoRoot,
    root: &AbsolutePath,
) -> Option<ProjectKey> {
    env.claude_code_project_dir_name().map_or_else(
        || {
            let main = main_worktree_root(repository, Path::new(root.as_str()));
            ProjectKey::of_root(&AbsolutePath::try_from(main.to_str()?).ok()?).ok()
        },
        |name| ProjectKey::from_override(name.to_str()?).ok(),
    )
}

/// The root of the main worktree of the repository whose working tree is at `root`: `root` itself
/// when `.git` is a folder, is missing, is not a regular file or holds no `gitdir:` line, and when
/// the pointer does not name a standard linked-worktree folder; else `<main>`, for a pointer to
/// `<main>/.git/worktrees/<name>`.
///
/// Only `root/.git` is read, through `repository` (opened without following a link and without
/// blocking on a pipe, then checked with `fstat` on the handle). The path in the pointer is
/// untrusted: it is read as text and cleaned lexically, and nothing is opened there, so a pointer
/// into an account folder or onto a slow mount opens nothing. (`alz memory migrate`, which reads,
/// binds the pointer with git's back-pointer before it trusts it: `memory_key`.)
fn main_worktree_root(repository: &RepoRoot, root: &Path) -> PathBuf {
    linked_worktree(repository, root).map_or_else(|| root.to_path_buf(), |linked| linked.main)
}

/// What the `.git` pointer of a linked worktree names: the root of the main worktree and the
/// worktree's own git folder `<main>/.git/worktrees/<name>`, both as written in the pointer and
/// cleaned lexically, never looked at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LinkedWorktree {
    /// The root of the main worktree.
    pub(crate) main: PathBuf,
    /// The folder the pointer names.
    pub(crate) gitdir: PathBuf,
}

/// The linked worktree that `root/.git` points from, when it is a pointer to a standard
/// linked-worktree folder.
pub(crate) fn linked_worktree(repository: &RepoRoot, root: &Path) -> Option<LinkedWorktree> {
    let Observed::Regular { bytes, .. } = repository.look_at_git_entry().ok()? else {
        return None;
    };
    let pointer = String::from_utf8(bytes).ok()?;
    let gitdir = lexically_clean(
        &root.join(
            pointer
                .lines()
                .find_map(|line| line.strip_prefix("gitdir:"))?
                .trim(),
        ),
    );
    match gitdir.components().collect::<Vec<_>>().as_slice() {
        [
            head @ ..,
            Component::Normal(dot_git),
            Component::Normal(worktrees),
            Component::Normal(_),
        ] if *dot_git == ".git" && *worktrees == "worktrees" && !head.is_empty() => {
            Some(LinkedWorktree {
                main: head.iter().collect(),
                gitdir: gitdir.clone(),
            })
        }
        _ => None,
    }
}

/// `path` with `.` removed and each `..` taken against the component before it, without asking the
/// file system.
pub(crate) fn lexically_clean(path: &Path) -> PathBuf {
    path.components()
        .fold(Vec::<Component<'_>>::new(), |mut parts, part| {
            match part {
                Component::CurDir => {}
                Component::ParentDir if matches!(parts.last(), Some(Component::Normal(_))) => {
                    parts.pop();
                }
                other @ (Component::Prefix(_)
                | Component::RootDir
                | Component::ParentDir
                | Component::Normal(_)) => parts.push(other),
            }
            parts
        })
        .into_iter()
        .collect()
}

/// The names of the notes of the store, none when it does not exist.
fn store_names(env: &EnvSnapshot, store: &MemoryStore) -> Vec<NoteName> {
    env.home()
        .map(Path::new)
        .filter(|home| home.is_absolute())
        .zip(store.path().strip_prefix("~/").map(str::to_owned))
        .map_or_else(Vec::new, |(home, below)| note_names(&home.join(below)))
}

/// The `*.md` names that a note may have among the regular files directly in `folder`.
fn note_names(folder: &Path) -> Vec<NoteName> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter_map(|name| NoteName::try_from(name.as_str()).ok())
        .collect()
}

/// `folder` written from `~/` when it lies in `home`, else as it is.
pub(crate) fn shown(folder: &Path, home: Option<&Path>) -> String {
    home.and_then(|home| folder.strip_prefix(home).ok())
        .map_or_else(
            || folder.to_string_lossy().into_owned(),
            |below| format!("~/{}", below.to_string_lossy()),
        )
}
