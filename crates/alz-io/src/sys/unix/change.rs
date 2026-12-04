//! Changing the file system, relative to a folder handle.

use std::ffi::OsStr;

use rustix::fs::{self, AtFlags, Mode, RenameFlags};
use rustix::io::Errno;

use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;
use crate::sys::{FilePermissions, FolderPermissions};

const fn folder_mode(permissions: FolderPermissions) -> Mode {
    match permissions {
        FolderPermissions::OwnerOnly => Mode::RWXU,
        FolderPermissions::PlatformDefault => Mode::from_raw_mode(0o777),
    }
}

const fn file_mode(permissions: FilePermissions) -> Mode {
    match permissions {
        FilePermissions::OwnerOnly => Mode::RUSR.union(Mode::WUSR),
        FilePermissions::Shared => Mode::from_raw_mode(0o644),
        FilePermissions::SharedExecutable => Mode::from_raw_mode(0o755),
    }
}

/// Makes the folder `name` in `parent`; it fails when the name exists.
///
/// # Errors
///
/// The failure of the system, `EEXIST` when anything is at the name.
pub(crate) fn create_child_folder(
    parent: &Handle,
    name: impl AsRef<OsStr>,
    permissions: FolderPermissions,
) -> Result<(), Fault> {
    fs::mkdirat(parent, name.as_ref(), folder_mode(permissions)).map_err(Fault::from)
}

/// Makes the folder `name` in `parent` unless the name exists already, whatever it is: what is
/// there is found by opening it, which refuses a link.
///
/// # Errors
///
/// The failure of the system, other than `EEXIST`.
pub(crate) fn ensure_child_folder(
    parent: &Handle,
    name: impl AsRef<OsStr>,
    permissions: FolderPermissions,
) -> Result<(), Fault> {
    match fs::mkdirat(parent, name.as_ref(), folder_mode(permissions)) {
        Ok(()) | Err(Errno::EXIST) => Ok(()),
        Err(errno) => Err(Fault::from(errno)),
    }
}

/// Sets the permissions of an open file, whatever the umask is (`fchmod`).
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn set_file_permissions(
    handle: &Handle,
    permissions: FilePermissions,
) -> Result<(), Fault> {
    fs::fchmod(handle, file_mode(permissions)).map_err(Fault::from)
}

/// Removes the file or link `name` in `parent`; a link is removed as a link.
///
/// # Errors
///
/// The failure of the system, `ENOENT` when there is no such name.
pub(crate) fn unlink_child(parent: &Handle, name: impl AsRef<OsStr>) -> Result<(), Fault> {
    fs::unlinkat(parent, name.as_ref(), AtFlags::empty()).map_err(Fault::from)
}

/// Removes the folder `name` in `parent` when it is empty (`rmdir`); a link is not one.
///
/// # Errors
///
/// The failure of the system: `ENOENT`, `ENOTEMPTY`, `ENOTDIR`.
pub(crate) fn remove_child_folder(parent: &Handle, name: impl AsRef<OsStr>) -> Result<(), Fault> {
    fs::unlinkat(parent, name.as_ref(), AtFlags::REMOVEDIR).map_err(Fault::from)
}

/// Renames `from` to `to`, both in `folder`, replacing what is at `to`.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn rename_child(
    folder: &Handle,
    from: impl AsRef<OsStr>,
    to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    fs::renameat(folder, from.as_ref(), folder, to.as_ref()).map_err(Fault::from)
}

/// Moves the folder `from` to `to`, both in `folder`, and never replaces what is at `to`. The
/// file system's own refusal to replace is used (`RENAME_NOREPLACE`). A file system that does not
/// know the flag (`EINVAL`, `ENOSYS`, `EOPNOTSUPP`) is served by a plain rename, which stays free
/// of a race for a folder: the rename is one atomic step, and it replaces nothing but an empty
/// folder and fails with `ENOTEMPTY` on any other folder and with `ENOTDIR` on a name that is not
/// a folder. An empty folder is no published entry, since every one holds the files of a layer.
///
/// # Errors
///
/// The failure of the system: `EEXIST` or `ENOTEMPTY` for a name that is taken.
pub(crate) fn rename_child_without_replacing(
    folder: &Handle,
    from: impl AsRef<OsStr>,
    to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    let (from, to) = (from.as_ref(), to.as_ref());
    match fs::renameat_with(folder, from, folder, to, RenameFlags::NOREPLACE) {
        Err(Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP) => {
            fs::renameat(folder, from, folder, to)
        }
        other => other,
    }
    .map_err(Fault::from)
}

/// Gives the file `from` in `from_folder` a second name `to` in `to_folder`, which fails when
/// anything is there already, a link included (`link`).
///
/// # Errors
///
/// The failure of the system, `EEXIST` when `to` is taken.
pub(crate) fn link_child(
    from_folder: &Handle,
    from: impl AsRef<OsStr>,
    to_folder: &Handle,
    to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    fs::linkat(
        from_folder,
        from.as_ref(),
        to_folder,
        to.as_ref(),
        AtFlags::empty(),
    )
    .map_err(Fault::from)
}

#[cfg(test)]
mod tests {
    use alz_test_support::ScratchDir;
    use rustix::fs::{self, Mode, OFlags};

    use super::rename_child_without_replacing;
    use crate::sys::Handle;

    /// A handle on the scratch folder, to move folders below.
    fn open_scratch(scratch: &ScratchDir) -> Handle {
        fs::open(
            scratch.path(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .expect("opened")
    }

    #[test]
    fn a_folder_is_moved_and_never_replaces_a_folder_that_holds_files_or_a_name_that_is_a_file() {
        let scratch = ScratchDir::new().expect("a scratch folder");
        scratch.make_dirs("from").expect("made");
        scratch.write("from/a", "new").expect("written");
        scratch.make_dirs("held").expect("made");
        scratch.write("held/a", "old").expect("written");
        scratch.write("file", "old").expect("written");
        let root = open_scratch(&scratch);
        for target in ["held", "file"] {
            assert!(
                rename_child_without_replacing(&root, "from", target).is_err(),
                "{target}"
            );
            assert_eq!(scratch.read_text("from/a").expect("kept"), "new");
        }
        assert_eq!(scratch.read_text("held/a").expect("kept"), "old");
        assert_eq!(scratch.read_text("file").expect("kept"), "old");
        // The plain rename that serves a file system without the flag behaves the same way.
        assert_eq!(
            fs::renameat(&root, "from", &root, "held"),
            Err(rustix::io::Errno::NOTEMPTY)
        );
        assert_eq!(
            fs::renameat(&root, "from", &root, "file"),
            Err(rustix::io::Errno::NOTDIR)
        );
        rename_child_without_replacing(&root, "from", "free").expect("moved");
        assert_eq!(scratch.read_text("free/a").expect("moved"), "new");
    }
}
