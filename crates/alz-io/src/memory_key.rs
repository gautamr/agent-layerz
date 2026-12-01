//! The key folder `alz memory migrate` reads (spec §7.14 "Moving existing memory", decision-51):
//! `<account>/projects/<key>/memory/`, `<key>` the main worktree's root path written as Claude
//! writes it, or `CLAUDE_CODE_PROJECT_DIR_NAME`.
//!
//! The command reads note contents under this key, so the key is trusted less loosely than the
//! names-only detection trusts it. A linked worktree's `.git` pointer names the main worktree, but
//! the text of one file cannot say that the main repository agrees, so the pointer is bound with
//! git's back-pointer: `<gitdir>/gitdir` must name this checkout's own `.git`. And a key that a
//! tool manager moved is refused, as an `XDG_*` variable that mise or direnv moved is (§7.13):
//! `CLAUDE_CODE_PROJECT_DIR_NAME` set while `__MISE_DIFF` or `DIRENV_DIFF` is set must give the
//! key the root gives, so a repository's environment cannot silently redirect the read.

use std::fs;
use std::path::{Path, PathBuf};

use alz_core::memory::migrate::{KeyProblem, ProjectKey};
use alz_core::path::{AbsolutePath, SafeRelPath};
use thiserror::Error;

use crate::env::EnvSnapshot;
use crate::fs::{Dir, RepoRoot};
use crate::memory_names::{lexically_clean, linked_worktree};
use crate::resolve::folders::account_folders;

/// The most `<gitdir>/gitdir` may hold: one path.
const MAX_BACK_POINTER: usize = 8 * 1024;

/// Why the key cannot be trusted or named. Each says what to do, and holds no path from the
/// repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum KeyRefusal {
    /// The key cannot be named (too long, or a `.` or `..` component, or an override that is not
    /// one path component).
    #[error("{0}")]
    Problem(KeyProblem),
    /// The repository's `.git` points into a linked-worktree folder that does not point back to
    /// this checkout, so the main worktree it names is not known to be this repository's.
    #[error("the worktree's git folder does not point back to this checkout")]
    NotLinkedBack,
    /// `CLAUDE_CODE_PROJECT_DIR_NAME` is set while mise or direnv is active and does not give the
    /// key of the repository's root.
    #[error(
        "CLAUDE_CODE_PROJECT_DIR_NAME is set by mise or direnv and is not the key of this repository's root"
    )]
    OverrideMoved,
    /// The repository root is not a path that has a key.
    #[error("the repository root is not text")]
    RootNotText,
}

impl From<KeyProblem> for KeyRefusal {
    fn from(problem: KeyProblem) -> Self {
        Self::Problem(problem)
    }
}

/// The key of the repository at `root`, opened as `repository`.
///
/// # Errors
///
/// [`KeyRefusal`] when the key cannot be named, when a linked worktree's pointer is not bound by
/// git's back-pointer, or when `CLAUDE_CODE_PROJECT_DIR_NAME` was moved by a tool manager.
pub fn migration_key(
    env: &EnvSnapshot,
    repository: &RepoRoot,
    root: &AbsolutePath,
) -> Result<ProjectKey, KeyRefusal> {
    let of_root = || key_of_root(env, repository, root);
    match env.claude_code_project_dir_name() {
        None => of_root(),
        Some(name) => {
            let name = name
                .to_str()
                .ok_or(KeyRefusal::Problem(KeyProblem::NotOneComponent))?;
            let overridden = ProjectKey::from_override(name)?;
            if env.mise_or_direnv_active() && of_root().ok().as_ref() != Some(&overridden) {
                Err(KeyRefusal::OverrideMoved)
            } else {
                Ok(overridden)
            }
        }
    }
}

/// The key of the main worktree's root: the root itself, or for a linked worktree whose pointer
/// is bound by the back-pointer, the root of the main worktree.
fn key_of_root(
    env: &EnvSnapshot,
    repository: &RepoRoot,
    root: &AbsolutePath,
) -> Result<ProjectKey, KeyRefusal> {
    let own = Path::new(root.as_str());
    let main = match linked_worktree(repository, own) {
        None => own.to_path_buf(),
        Some(linked) if points_back(env, &linked.gitdir, own) => linked.main,
        Some(_unbound) => return Err(KeyRefusal::NotLinkedBack),
    };
    let text = main.to_str().ok_or(KeyRefusal::RootNotText)?;
    let absolute = AbsolutePath::try_from(text).map_err(|_relative| KeyRefusal::RootNotText)?;
    ProjectKey::of_root(&absolute).map_err(KeyRefusal::from)
}

/// Whether `<gitdir>/gitdir` names `<root>/.git`. The file is opened by the component walk, so no
/// link is followed and a folder inside an account folder is refused, and at most 8 KiB are read.
/// The two paths are compared as written, cleaned lexically, and by their real paths, because git
/// writes a real path.
fn points_back(env: &EnvSnapshot, gitdir: &Path, root: &Path) -> bool {
    let wanted = root.join(".git");
    read_back_pointer(env, gitdir).is_some_and(|written| {
        lexically_clean(&written) == lexically_clean(&wanted)
            || matches!(
                (fs::canonicalize(&written), fs::canonicalize(&wanted)),
                (Ok(left), Ok(right)) if left == right
            )
    })
}

fn read_back_pointer(env: &EnvSnapshot, gitdir: &Path) -> Option<PathBuf> {
    let directory = Dir::open(
        &AbsolutePath::try_from(gitdir.to_str()?).ok()?,
        &account_folders(env),
    )
    .ok()?;
    let bytes = directory
        .read_file(&SafeRelPath::try_from("gitdir").ok()?, MAX_BACK_POINTER)
        .ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let line = text.lines().next()?.trim();
    Path::new(line).is_absolute().then(|| PathBuf::from(line))
}
