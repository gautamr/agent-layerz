//! What `alz` reads to tell the memory mode (spec §7.14 "Memory mode", "Reading the settings
//! files", §9.1, decision-52): the repository's `.claude/settings.local.json` and
//! `.claude/settings.json`, and `CLAUDE_CODE_DISABLE_AUTO_MEMORY`.
//!
//! Both files are repository content, so each is opened through the repository-root capability:
//! one component at a time with `O_NOFOLLOW | O_NONBLOCK`, checked with `fstat` on the handle,
//! and read to at most 1 MiB. A link, a folder or a pipe is never read. Settings of the user
//! scope lie in an account folder, where content is read only by `alz memory migrate`, so they
//! are not read here (the mode does not know the user scope; spec §7.14).

use std::path::Path;

use alz_core::memory::{ScopeFile, SettingsFile, Unreadable};
use alz_core::path::{AbsolutePath, SafeRelPath};

use crate::fs::RepoRoot;
use crate::memory_names::linked_worktree;

/// The settings file `file` of the repository at `root`, opened as `repository`.
///
/// The local file of a linked worktree is not read: Claude reads it at the main checkout's root
/// (target-facts §19.1), and nothing outside the repository root is opened from here.
#[must_use]
pub fn read_settings_file(
    repository: &RepoRoot,
    root: &AbsolutePath,
    file: SettingsFile,
) -> ScopeFile {
    if file == SettingsFile::Local
        && linked_worktree(repository, Path::new(root.as_str())).is_some()
    {
        return ScopeFile::Unreadable(Unreadable::LinkedWorktree);
    }
    SafeRelPath::try_from(file.path())
        .ok()
        .and_then(|path| repository.look_at(&path).ok())
        .map_or(ScopeFile::Unreadable(Unreadable::Failed), |observed| {
            ScopeFile::from_observed(&observed)
        })
}
