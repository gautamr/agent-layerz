//! The Claude account folders and the names they hold, for `alz doctor` (spec §8.4, §9.1).
//!
//! The only reads are the ones spec §9.1 allows: listing `$HOME` for names that start with
//! `.claude-`, listing `agents/` and `skills/` for the names they hold, and asking whether
//! `CLAUDE.md` exists with `lstat`. No file in an account folder is opened here, so nothing about
//! a login or a trusted repository can be learned there.
//!
//! This module is also the one place that decides which folders are account folders and whether a
//! memory folder lies in one ([`memory_folders`]), which the names-only detection of unmigrated
//! memory and `alz memory migrate` share (spec §7.14 "Sources").

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use alz_core::Stripped;
use alz_core::doctor::AccountFolder;
use alz_core::memory::migrate::ProjectKey;

use crate::env::EnvSnapshot;

/// The name of the folder `CLAUDE_CONFIG_DIR` is not set for.
const DEFAULT_FOLDER: &str = ".claude";
/// What the folders of other accounts start with.
const ACCOUNT_PREFIX: &str = ".claude-";
/// The blocked folders (spec §7.13), which are not accounts: Claude's, then Codex's.
const BLOCKED_FOLDERS: [&str; 2] = [".claude-alz-blocked", ".codex-alz-blocked"];

/// Whether `path` is the blocked folder of Claude, in `home` or anywhere `CLAUDE_CONFIG_DIR`
/// points at one by that name.
fn is_blocked(path: &Path) -> bool {
    path.file_name()
        .and_then(OsStr::to_str)
        .is_some_and(|name| name.eq_ignore_ascii_case(".claude-alz-blocked"))
}

fn absolute(value: Option<&OsStr>) -> Option<PathBuf> {
    value
        .map(Path::new)
        .filter(|path| path.is_absolute())
        .map(Path::to_path_buf)
}

/// The names of the entries of `folder` that `wanted` turns into a name; none when it cannot be
/// listed.
fn names_in(
    folder: &Path,
    wanted: impl Fn(fs::FileType, &str) -> Option<String>,
) -> BTreeSet<String> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let kind = entry.file_type().ok()?;
            let name = entry.file_name().into_string().ok()?;
            wanted(kind, &name)
        })
        .collect()
}

/// `agents/<name>.md` files, as `<name>`. A link is not a file here.
fn agent_name(kind: fs::FileType, name: &str) -> Option<String> {
    kind.is_file()
        .then(|| name.strip_suffix(".md"))
        .flatten()
        .map(str::to_owned)
}

/// `skills/<name>`: a folder or a link.
fn skill_name(kind: fs::FileType, name: &str) -> Option<String> {
    (kind.is_dir() || kind.is_symlink()).then(|| name.to_owned())
}

fn observe(folder: &Path) -> AccountFolder {
    AccountFolder {
        path: Stripped::from_untrusted(&folder.to_string_lossy()),
        agents: names_in(&folder.join("agents"), agent_name),
        skills: names_in(&folder.join("skills"), skill_name),
        has_claude_md: fs::symlink_metadata(folder.join("CLAUDE.md")).is_ok(),
    }
}

/// The candidates in report order: `CLAUDE_CONFIG_DIR`, `~/.claude`, then each `~/.claude-*` in
/// name order.
fn candidates(env: &EnvSnapshot) -> Vec<PathBuf> {
    let configured = absolute(env.claude_config_dir());
    let home = absolute(env.home());
    let default = home.iter().map(|home| home.join(DEFAULT_FOLDER));
    let others = home.iter().flat_map(|home| {
        let named: BTreeSet<String> = fs::read_dir(home)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name.to_lowercase().starts_with(ACCOUNT_PREFIX))
            .collect();
        named.into_iter().map(|name| home.join(name))
    });
    let all = configured
        .into_iter()
        .chain(default)
        .chain(others)
        .filter(|path| !is_blocked(path));
    all.fold(Vec::new(), |mut unique, path| {
        if !unique.contains(&path) {
            unique.push(path);
        }
        unique
    })
}

/// A Claude account folder that exists: where the listing names it, and its real path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AccountDir {
    /// The path as `CLAUDE_CONFIG_DIR` or the listing of `$HOME` names it.
    pub(crate) named: PathBuf,
    /// Its real path: every link resolved.
    pub(crate) real: PathBuf,
}

/// The real paths of the blocked folders that exist in `$HOME`.
fn blocked_real_paths(env: &EnvSnapshot) -> Vec<PathBuf> {
    absolute(env.home())
        .iter()
        .flat_map(|home| BLOCKED_FOLDERS.iter().map(|name| home.join(name)))
        .filter_map(|folder| fs::canonicalize(folder).ok())
        .collect()
}

/// The Claude account folders that exist, in report order. Each is looked at with `stat` and its
/// real path found; a folder whose real path is a blocked folder, or lies inside one, is no
/// account folder (spec §7.13, §9.1: blocked folders are compared by real path, so a link named
/// like an account that leads there does not pass). A folder whose real path is `$HOME` or above it
/// is none either.
pub(crate) fn account_dirs(env: &EnvSnapshot) -> Vec<AccountDir> {
    let blocked = blocked_real_paths(env);
    let home = absolute(env.home()).and_then(|home| fs::canonicalize(home).ok());
    candidates(env)
        .into_iter()
        .filter(|folder| fs::metadata(folder).is_ok_and(|metadata| metadata.is_dir()))
        .filter_map(|named| {
            fs::canonicalize(&named)
                .ok()
                .map(|real| AccountDir { named, real })
        })
        .filter(|account| {
            !is_blocked(&account.real)
                && !blocked.iter().any(|path| account.real.starts_with(path))
                // `$HOME` or a folder above it holds every account folder, so it is none.
                && !home
                    .as_ref()
                    .is_some_and(|home| home.starts_with(&account.real))
        })
        .collect()
}

/// The paths of the Claude account folders that exist, in report order.
pub(crate) fn existing_account_folders(env: &EnvSnapshot) -> Vec<PathBuf> {
    account_dirs(env)
        .into_iter()
        .map(|account| account.named)
        .collect()
}

/// Where one account folder's memory folder for a key really is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MemoryFolder {
    /// Its real path lies in an account folder.
    Inside(PathBuf),
    /// Its real path lies elsewhere (a link that leaves the account folders): never read.
    OutsideAccounts,
}

/// One memory folder `<account>/projects/<key>/memory` that exists, found through the account
/// folders in report order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LocatedMemory {
    /// The account folder as named.
    pub(crate) account: PathBuf,
    /// The memory folder as named, through whatever links lie on the way.
    pub(crate) named: PathBuf,
    /// Where it really is.
    pub(crate) folder: MemoryFolder,
}

/// The memory folders for `key` that exist, one for each real path inside the account folders (a
/// linked `projects/` reached from two account folders counts once, under the first), in the
/// order of the account folders. This is the one place that decides whether a memory folder is
/// inside an account folder: its real path, found by the system, must lie in the real path of an
/// account folder (spec §7.14 "Sources") and not inside a blocked folder. The names-only detection and `alz memory migrate` both
/// use it.
pub(crate) fn memory_folders(env: &EnvSnapshot, key: &ProjectKey) -> Vec<LocatedMemory> {
    let accounts = account_dirs(env);
    let blocked = blocked_real_paths(env);
    accounts
        .iter()
        .filter_map(|account| {
            let named = account
                .named
                .join("projects")
                .join(key.as_str())
                .join("memory");
            fs::canonicalize(&named)
                .ok()
                .filter(|real| real.is_dir())
                .map(|real| LocatedMemory {
                    account: account.named.clone(),
                    named,
                    folder: if accounts.iter().any(|other| real.starts_with(&other.real))
                        && !blocked.iter().any(|path| real.starts_with(path))
                    {
                        MemoryFolder::Inside(real)
                    } else {
                        MemoryFolder::OutsideAccounts
                    },
                })
        })
        .fold(Vec::<LocatedMemory>::new(), |mut found, next| {
            let again = match &next.folder {
                MemoryFolder::Inside(real) => found
                    .iter()
                    .any(|earlier| earlier.folder == MemoryFolder::Inside(real.clone())),
                MemoryFolder::OutsideAccounts => false,
            };
            if !again {
                found.push(next);
            }
            found
        })
}

/// The Claude account folders that exist, each with the names it holds.
#[must_use]
pub fn claude_account_folders(env: &EnvSnapshot) -> Vec<AccountFolder> {
    existing_account_folders(env)
        .iter()
        .map(|folder| observe(folder))
        .collect()
}

/// The blocked folders that exist in `$HOME`, `~/.claude-alz-blocked` first. A folder or a link
/// counts, as in the listing of account folders; each is looked at with `lstat` alone, so nothing
/// inside it is opened (spec §7.13, §9.1).
#[must_use]
pub fn blocked_folders(env: &EnvSnapshot) -> Vec<Stripped> {
    absolute(env.home())
        .iter()
        .flat_map(|home| BLOCKED_FOLDERS.iter().map(|name| home.join(name)))
        .filter(|folder| {
            fs::symlink_metadata(folder)
                .is_ok_and(|metadata| metadata.is_dir() || metadata.is_symlink())
        })
        .map(|folder| Stripped::from_untrusted(&folder.to_string_lossy()))
        .collect()
}
