//! Writing a new regular file below a directory handle, never through a link (decision-27). Only
//! the temporary cache entry reaches it.

use std::io::{self, Write};

use alz_core::path::SafeRelPath;

use crate::sys::{
    FilePermissions, FolderPermissions, Handle, create_child_file, duplicate, ensure_child_folder,
    into_file, open_child_folder, set_file_permissions,
};

/// Creates the file `path` below `root` with `bytes` and the mode `0644`, or `0755` when
/// `executable`.
///
/// Each missing folder is made private to the owner (`0700`) and opened without following a link.
/// The file is created exclusively and without following a link, set to its mode (so the umask
/// changes nothing), written and synced.
pub(super) fn write_file_below(
    root: &Handle,
    path: &SafeRelPath,
    bytes: &[u8],
    executable: bool,
) -> io::Result<()> {
    let segments: Vec<&str> = path.segments().collect();
    let (name, parents) = segments
        .split_last()
        .ok_or_else(|| io::Error::other("an empty path"))?;
    let directory = parents
        .iter()
        .try_fold(duplicate(root)?, |directory, segment| {
            ensure_child_folder(&directory, *segment, FolderPermissions::OwnerOnly)?;
            open_child_folder(&directory, *segment).map_err(io::Error::from)
        })?;
    let file = create_child_file(&directory, *name)?;
    set_file_permissions(&file, FilePermissions::shared(executable))?;
    let mut file = into_file(file);
    file.write_all(bytes)?;
    file.sync_all()
}
