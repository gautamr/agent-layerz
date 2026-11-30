//! An unpinned `path:` layer (spec §6, §7.13): the working tree, opened by the component walk and
//! walked with no budget. It needs no cache and runs no git, so a check that compares an
//! in-repository layer with the lock (§10.4) can read it alone.

use alz_core::account::AccountFolders;
use alz_core::layer::{LayerContents, Purpose, ReadLayer, scan_verdict};
use alz_core::path::{AbsolutePath, SafeRelPath};
use alz_core::stack::SourceDir;
use alz_core::stack::resolution_failure::{
    layer_directory_not_found, layer_touches_account_folder, layer_unreadable,
};
use alz_core::{Diagnostic, Diagnostics, Stripped};

use crate::EnvSnapshot;
use crate::fs::{Dir, WalkError};
use crate::resolve::folders::account_folders;

/// What the walk of a working tree found: the opened directory, the files and the env files.
pub(crate) struct WorkingTree {
    pub(crate) dir: Dir,
    pub(crate) contents: LayerContents,
    pub(crate) env_files: Vec<SafeRelPath>,
}

/// The absolute path of a `path:` source: relative to `repository`, as written.
pub(crate) fn directory_of(
    repository: &AbsolutePath,
    dir: &SourceDir,
    text: &Stripped,
) -> Result<AbsolutePath, Diagnostics> {
    let written = dir.as_str();
    let joined = if written.starts_with('/') {
        written.to_owned()
    } else {
        format!("{}/{written}", repository.as_str().trim_end_matches('/'))
    };
    AbsolutePath::try_from(joined.as_str())
        .map_err(|_not_absolute| single(layer_directory_not_found(text.clone())))
}

/// Opens and walks the working tree of the `path:` source `dir`, relative to `repository`.
pub(crate) fn open_working_tree(
    folders: &AccountFolders,
    repository: &AbsolutePath,
    dir: &SourceDir,
    text: &Stripped,
) -> Result<WorkingTree, Diagnostics> {
    let path = directory_of(repository, dir, text)?;
    let opened = Dir::open(&path, folders).map_err(|error| walk_failure(&error, text))?;
    let (contents, env_files) = scan_verdict(Purpose::Build, opened.scan(Purpose::Build))
        .map(ReadLayer::into_parts)
        .map_err(|refusal| {
            single(
                refusal
                    .file_name_diagnostic(text.clone())
                    .unwrap_or_else(|| layer_unreadable(text.clone())),
            )
        })?;
    Ok(WorkingTree {
        dir: opened,
        contents,
        env_files,
    })
}

/// The files of the unpinned `path:` layer `dir` inside or beside `repository`, as the build reads
/// them (§6). It makes no cache location and runs no git.
///
/// # Errors
///
/// The diagnostics of the walk: a directory that is not there, that touches an account folder or
/// the home folder, or that holds a file name or an amount the walk refuses.
pub fn working_tree_layer(
    env: &EnvSnapshot,
    repository: &AbsolutePath,
    dir: &SourceDir,
    text: &Stripped,
) -> Result<LayerContents, Diagnostics> {
    open_working_tree(&account_folders(env), repository, dir, text).map(|tree| tree.contents)
}

fn single(diagnostic: Diagnostic) -> Diagnostics {
    Diagnostics::new().with(diagnostic)
}

/// A walk that failed for a `path:` layer: a directory that touches an account folder or the home
/// folder is refused as such (§6), anything else is a directory that is not there.
pub(crate) fn walk_failure(error: &WalkError, text: &Stripped) -> Diagnostics {
    single(match error {
        WalkError::Refused(_) => layer_touches_account_folder(text.clone()),
        WalkError::Missing
        | WalkError::NotADirectory
        | WalkError::TooManyLinks
        | WalkError::Io(_) => layer_directory_not_found(text.clone()),
    })
}
