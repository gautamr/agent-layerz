//! The repository root: the only capability that writes inside the repository (decision-27,
//! spec §4.3). It looks at paths one component at a time without following a link, and applies a
//! plan the pure core made. Every path it takes is a [`SafeRelPath`], so nothing names a place
//! outside the root.

mod adopt;
mod archive;
mod archive_error;
mod archive_undo;
mod create;
mod docs;
mod error;
mod git_config;
mod list;
mod probe;
mod spec;
mod specs_folder;
mod write;

use std::collections::BTreeSet;

use alz_core::Stripped;
use alz_core::account::AccountFolders;
use alz_core::adopt::AdoptionPlan;
use alz_core::identity::{Blocker, GitConfigPlace};
use alz_core::lock::{Lock, is_env_file};
use alz_core::path::{AbsolutePath, SafeRelPath};
use alz_core::render::tree::{FileTree, OutputPath, fold};
use alz_core::render::write_plan::{
    ClearPlan, Disk, Observed, gitattributes_path, gitignore_path, lock_path,
};

use crate::EnvSnapshot;
use crate::fs::dir::Dir;
use crate::fs::walk_error::WalkError;
use crate::resolve::folders::account_folders;
use crate::sys::same_folder;

pub use adopt::AdoptionBasis;
pub use archive::{Prepared, WriteFaults, WriteStep};
pub use archive_error::ArchiveError;
pub use archive_undo::{CHANGED_SINCE_WRITTEN, Left, Undone, Unremoved, WriteFailure};
pub use error::RepoError;
pub use git_config::{Changed, GitConfigSeal};
pub use spec::SpecReader;
pub use specs_folder::{LockedSpecs, SpecsFolder};
pub use write::Applied;

/// A repository's root folder, opened by the component walk. It reads and writes below itself
/// and nowhere else.
#[derive(Debug)]
pub struct RepoRoot {
    root: Dir,
}

impl RepoRoot {
    /// The root capability for a directory the component walk found.
    #[must_use]
    pub const fn new(root: Dir) -> Self {
        Self { root }
    }

    /// Opens the repository at `path` with the component walk of [`Dir::open`].
    ///
    /// # Errors
    ///
    /// The errors of [`Dir::open`].
    pub fn open(path: &AbsolutePath, folders: &AccountFolders) -> Result<Self, WalkError> {
        Dir::open(path, folders).map(Self::new)
    }

    /// Opens the repository at `directory` with the account folders of `env`.
    ///
    /// # Errors
    ///
    /// The errors of [`Dir::open`].
    pub fn at(env: &EnvSnapshot, directory: &AbsolutePath) -> Result<Self, WalkError> {
        Self::open(directory, &account_folders(env))
    }

    /// The spec store of this repository (spec §9.6), read without following a link, at most 1 MiB
    /// a file. Nothing is written.
    #[must_use]
    pub fn spec_reader(&self) -> SpecReader<'_> {
        SpecReader::new(self.root.handle())
    }

    /// What is at `path`, looked at without following a link: nothing, a regular file, a link or
    /// something else.
    ///
    /// # Errors
    ///
    /// [`RepoError`] when the operating system fails.
    pub fn look_at(&self, path: &SafeRelPath) -> Result<Observed, RepoError> {
        probe::probe(self.root.handle(), path)
    }

    /// What `.git` directly in the root is, for reading the pointer a linked worktree has there:
    /// opened relative to the root with `O_NOFOLLOW | O_NONBLOCK`, so a link is never followed and
    /// a pipe cannot block, then checked with `fstat` on the handle. `look_at` cannot ask, because
    /// a [`SafeRelPath`] never names `.git`.
    ///
    /// # Errors
    ///
    /// The error of the operating system.
    pub fn look_at_git_entry(&self) -> std::io::Result<Observed> {
        probe::git_entry(self.root.handle())
    }

    /// Creates the file `path` with `bytes`, which must not exist: a file, a folder or a link
    /// there is [`RepoError::Exists`], and a link in a folder above it is
    /// [`RepoError::Changed`]. Missing folders are made.
    ///
    /// # Errors
    ///
    /// [`RepoError`] for the reasons above and for a failure of the operating system.
    pub fn create_new(&self, path: &SafeRelPath, bytes: &[u8]) -> Result<(), RepoError> {
        create::create_new(self.root.handle(), path, bytes)
    }

    /// Looks at what the plan asks about, without following a link: each path of `tree`, each path
    /// the previous lock lists, `layer.lock`, `.gitignore` and `.gitattributes`, every file in the
    /// `managed_folders`, and the names beside each generated path that differ from it only in
    /// case.
    ///
    /// # Errors
    ///
    /// [`RepoError`] when the operating system fails, when a managed folder holds an entry whose
    /// name is not a safe relative path.
    pub fn observe(
        &self,
        tree: &FileTree,
        previous: Option<&Lock>,
        managed_folders: &[SafeRelPath],
    ) -> Result<Disk, RepoError> {
        let wanted: BTreeSet<SafeRelPath> = tree
            .paths()
            .map(|path| path.as_safe().clone())
            .chain(
                previous
                    .into_iter()
                    .flat_map(|lock| lock.files.keys())
                    // An env file is never opened, whatever lists it (spec §5.3).
                    .filter(|path| !is_env_file(path))
                    .cloned(),
            )
            .collect();
        let generated: Vec<&OutputPath> = tree.paths().collect();
        self.observe_in(wanted, &generated, managed_folders)
    }

    /// Looks at the same things as [`observe`](Self::observe) for a plain list of `paths`: each
    /// path that is not an env file, `layer.lock`, `.gitignore` and `.gitattributes`, every file in the
    /// `managed_folders`, and the names beside each path that differ from it only in case.
    ///
    /// # Errors
    ///
    /// [`RepoError`] as [`observe`](Self::observe).
    pub fn observe_paths(
        &self,
        paths: &[SafeRelPath],
        managed_folders: &[SafeRelPath],
    ) -> Result<Disk, RepoError> {
        let generated: Vec<OutputPath> = paths
            .iter()
            .filter_map(|path| OutputPath::try_from(path.clone()).ok())
            .collect();
        let generated: Vec<&OutputPath> = generated.iter().collect();
        // An env file is never opened, whatever lists it (spec §5.3).
        let wanted = paths
            .iter()
            .filter(|path| !is_env_file(path))
            .cloned()
            .collect();
        self.observe_in(wanted, &generated, managed_folders)
    }

    /// Looks at `wanted`, the lock, the ignore files, the managed folders, and the names beside
    /// the `generated` paths.
    fn observe_in(
        &self,
        wanted: BTreeSet<SafeRelPath>,
        generated: &[&OutputPath],
        managed_folders: &[SafeRelPath],
    ) -> Result<Disk, RepoError> {
        let handle = self.root.handle();
        let managed: BTreeSet<SafeRelPath> = managed_folders
            .iter()
            .map(|folder| list::files_below(handle, folder))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .collect();
        let wanted: BTreeSet<SafeRelPath> = wanted
            .into_iter()
            .chain([
                lock_path().clone(),
                gitignore_path().clone(),
                gitattributes_path().clone(),
            ])
            .chain(managed.iter().cloned())
            .collect();
        let seen = wanted
            .into_iter()
            .map(|path| probe::probe(handle, &path).map(|observed| (path, observed)))
            .collect::<Result<Vec<(SafeRelPath, Observed)>, _>>()?;
        let folded: BTreeSet<String> = generated.iter().map(|path| path.folded()).collect();
        let parents: BTreeSet<Option<SafeRelPath>> = generated
            .iter()
            .map(|path| parent_of(path.as_safe()))
            .collect();
        let listed = parents
            .iter()
            .map(|parent| list::names_in(handle, parent.as_ref()))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .filter(|name| folded.contains(&fold(name)));
        Ok(Disk::new(seen, managed, listed))
    }

    /// Whether `.git/config` of this root may be written: the root holds a real `.git` folder,
    /// which makes it the top level of its work tree, and `.git/config` is absent or a regular
    /// file. Nothing is followed, and nothing is written.
    #[must_use]
    pub fn git_config_place(&self) -> GitConfigPlace {
        git_config::place(self.root.handle())
    }

    /// Checks the place as [`git_config_place`](Self::git_config_place) does, right before a
    /// write, and remembers `.git` for the check after it.
    ///
    /// # Errors
    ///
    /// The [`Blocker`] that says why nothing may be written.
    pub fn seal_git_config(&self) -> Result<GitConfigSeal, Blocker> {
        git_config::seal(self.root.handle())
    }

    /// Checks the place again, right after a write: `.git` is still the folder that was sealed
    /// and `.git/config` is still not a link.
    ///
    /// # Errors
    ///
    /// What changed: git may have written through a link.
    pub fn verify_git_config(&self, seal: GitConfigSeal) -> Result<(), Changed> {
        git_config::verify(self.root.handle(), seal)
    }

    /// Whether `path`, followed to the end, is the folder this root was opened on.
    ///
    /// # Errors
    ///
    /// The error of looking at either folder.
    pub fn is_this_folder(&self, path: &std::path::Path) -> std::io::Result<bool> {
        same_folder(self.root.handle(), path).map_err(std::io::Error::from)
    }

    /// Folds `step` over what the documentation check reads (spec §9.5 "What the check reads"): the
    /// entries of the root, then every entry of each doc folder at any depth, each as it is
    /// found and never through a link. A link is an entry of its own, reported and not followed;
    /// a doc is read up to 1 MiB and any other file for at most its first 16 bytes; nothing is
    /// written. A role that reads nothing gives `init`.
    ///
    /// # Errors
    ///
    /// [`RepoError`] when the repository root cannot be listed. An entry or folder below it that
    /// cannot be read is an entry of its own (`What::Unreadable`).
    pub fn scan_docs<A>(
        &self,
        scope: &alz_core::docs_check::Scope,
        init: A,
        step: impl FnMut(A, alz_core::docs_check::Entry) -> A,
    ) -> Result<A, RepoError> {
        docs::fold(self.root.handle(), scope, init, step)
    }

    /// Every file named `name` anywhere in the repository, in path order, found without following
    /// a link and without entering `.git`, `.DS_Store` or `node_modules`. A folder may hold any
    /// number of entries and sit at any depth, and its name need not be valid Unicode: the paths
    /// are given as they are shown, not as safe relative paths.
    ///
    /// # Errors
    ///
    /// [`RepoError`] when the operating system fails.
    pub fn files_named(&self, name: &str) -> Result<Vec<Stripped>, RepoError> {
        list::files_named(self.root.handle(), name)
    }

    /// Applies a plan that has no collision: each file as a temporary file in its folder renamed
    /// into place, the deletes, the folders they left empty, `.gitignore`, `.gitattributes`, and `layer.lock` last.
    /// It stops at the first failure, which leaves every file either as it was or complete, and
    /// the lock as it was.
    ///
    /// # Errors
    ///
    /// [`RepoError`] for the first operation that fails, or [`RepoError::Changed`] when a folder
    /// above a path became a link or a file since the plan was made.
    pub fn apply(&self, plan: &ClearPlan) -> Result<Applied, RepoError> {
        write::apply(self.root.handle(), plan)
    }

    /// Applies an adoption plan: the layer files, the files that move into the layer, the files
    /// that are removed and the folders that leaves empty, then the edit of `layer.yaml`. Every
    /// path is checked against `basis` first, and a path that is not as the plan found it is
    /// [`RepoError::Changed`] (or [`RepoError::Exists`] for a file that is to be created) with
    /// nothing written. No link is followed.
    ///
    /// # Errors
    ///
    /// [`RepoError`] for the reasons above and for a failure of the operating system, which can
    /// leave the adoption partly applied: every file is then either as it was or complete.
    pub fn adopt(&self, plan: &AdoptionPlan, basis: &AdoptionBasis<'_>) -> Result<(), RepoError> {
        adopt::apply(self.root.handle(), plan, basis)
    }
}

/// The folder above `path`, or `None` for a path at the root.
fn parent_of(path: &SafeRelPath) -> Option<SafeRelPath> {
    path.as_str()
        .rsplit_once('/')
        .and_then(|(parent, _)| SafeRelPath::try_from(parent).ok())
}
