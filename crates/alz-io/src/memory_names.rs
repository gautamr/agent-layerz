//! The names behind the warning `memory-migrate` (spec §7.14 "Detecting unmigrated memory",
//! §9.1): the notes of `<account>/projects/<key>/memory/` in each account folder that
//! `alz doctor` counts, against the notes of the project store.
//!
//! Only directory listings are made. A name is taken from a listing entry whose kind the listing
//! itself reports as a regular file, so a link, a folder or a pipe is never a note and no file in
//! an account folder or in the store is opened or `stat`ed through a link.

use std::collections::BTreeSet;
use std::fs;
use std::io::Read;
use std::num::NonZeroUsize;
use std::path::{Component, Path, PathBuf};

use alz_core::memory::MemoryStore;
use alz_core::memory::migrate::{NoteName, ProjectKey, missing_from_store};
use alz_core::path::AbsolutePath;

use crate::account_names::existing_account_folders;
use crate::env::EnvSnapshot;

/// The most of a `.git` file that is read: a `gitdir:` line is short.
const GIT_FILE_LIMIT: u64 = 4096;

/// An account folder whose memory folder for this repository holds notes the store lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmigratedFolder {
    /// The account folder, written from `~/` when it lies in the home folder.
    pub shown: String,
    /// How many of its notes the store does not hold; never zero.
    pub missing: NonZeroUsize,
}

/// The account folders, in the order `alz doctor` counts them, whose memory folder for the
/// repository at `root` holds `*.md` names that `store` lacks. A memory folder that was already
/// listed under an earlier account folder (a linked `projects/`) is left out. The key is the one
/// of the main worktree's root, or `CLAUDE_CODE_PROJECT_DIR_NAME`; a key that cannot be named
/// gives no folder.
#[must_use]
pub fn unmigrated_memory(
    env: &EnvSnapshot,
    root: &AbsolutePath,
    store: &MemoryStore,
) -> Vec<UnmigratedFolder> {
    let Some(key) = project_key(env, root) else {
        return Vec::new();
    };
    let held = store_names(env, store);
    let home = env.home().map(Path::new).filter(|home| home.is_absolute());
    existing_account_folders(env)
        .into_iter()
        .fold(
            (BTreeSet::new(), Vec::new()),
            |(mut listed, mut folders), account| {
                let memory = account.join("projects").join(key.as_str()).join("memory");
                let unmigrated = fs::canonicalize(&memory)
                    .ok()
                    .filter(|real| listed.insert(real.clone()))
                    .and_then(|_| {
                        NonZeroUsize::new(missing_from_store(&note_names(&memory), &held))
                    })
                    .map(|missing| UnmigratedFolder {
                        shown: shown(&account, home),
                        missing,
                    });
                folders.extend(unmigrated);
                (listed, folders)
            },
        )
        .1
}

/// The key of the repository: the override when `CLAUDE_CODE_PROJECT_DIR_NAME` is set, else the
/// key of the main worktree's root.
fn project_key(env: &EnvSnapshot, root: &AbsolutePath) -> Option<ProjectKey> {
    env.claude_code_project_dir_name().map_or_else(
        || {
            let main = main_worktree_root(Path::new(root.as_str()));
            ProjectKey::of_root(&AbsolutePath::try_from(main.to_str()?).ok()?).ok()
        },
        |name| ProjectKey::from_override(name.to_str()?).ok(),
    )
}

/// The root of the main worktree of the repository whose working tree is at `root`: `root` itself
/// when `.git` is a folder, when there is none or when it does not point into a main repository,
/// else, for a linked worktree whose `.git` file names `<main>/.git/worktrees/<name>`, `<main>`.
/// Only the `.git` file and the `commondir` file it points to are read, both in the repository.
fn main_worktree_root(root: &Path) -> PathBuf {
    linked_main_root(root).unwrap_or_else(|| root.to_path_buf())
}

fn linked_main_root(root: &Path) -> Option<PathBuf> {
    let pointer = read_small(&root.join(".git"))?;
    let gitdir = root.join(
        pointer
            .lines()
            .find_map(|line| line.strip_prefix("gitdir:"))?
            .trim(),
    );
    let common = lexically_clean(&gitdir.join(read_small(&gitdir.join("commondir"))?.trim()));
    (common.file_name()? == ".git")
        .then(|| common.parent().map(Path::to_path_buf))
        .flatten()
}

/// The text of a small regular file, at most [`GIT_FILE_LIMIT`] bytes; none when it is not one.
fn read_small(path: &Path) -> Option<String> {
    // A pipe or a link is not read: `lstat` first, so opening cannot block or leave the repository.
    fs::symlink_metadata(path)
        .ok()
        .filter(fs::Metadata::is_file)?;
    let mut text = String::new();
    fs::File::open(path)
        .ok()?
        .take(GIT_FILE_LIMIT)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// `path` with `.` removed and each `..` taken against the component before it, without asking the
/// file system.
fn lexically_clean(path: &Path) -> PathBuf {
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
fn shown(folder: &Path, home: Option<&Path>) -> String {
    home.and_then(|home| folder.strip_prefix(home).ok())
        .map_or_else(
            || folder.to_string_lossy().into_owned(),
            |below| format!("~/{}", below.to_string_lossy()),
        )
}
