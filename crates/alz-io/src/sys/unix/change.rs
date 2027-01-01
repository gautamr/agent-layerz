//! Changing the file system, relative to a folder handle.

use std::ffi::OsStr;
use std::fs::File;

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

/// The permission bits, the set-user-id, set-group-id and sticky bits, by the flag that names each. A
/// table, not a conversion, because the raw type of a mode is `u16` on macOS and `u32` on Linux.
const MODE_BITS: [(u16, Mode); 12] = [
    (0o4000, Mode::SUID),
    (0o2000, Mode::SGID),
    (0o1000, Mode::SVTX),
    (0o0400, Mode::RUSR),
    (0o0200, Mode::WUSR),
    (0o0100, Mode::XUSR),
    (0o0040, Mode::RGRP),
    (0o0020, Mode::WGRP),
    (0o0010, Mode::XGRP),
    (0o0004, Mode::ROTH),
    (0o0002, Mode::WOTH),
    (0o0001, Mode::XOTH),
];

/// The mode of permission bits `bits`.
pub(super) fn bits_mode(bits: u16) -> Mode {
    MODE_BITS
        .iter()
        .filter(|(bit, _)| bits & bit != 0)
        .fold(Mode::empty(), |mode, (_, flag)| mode | *flag)
}

/// The permission bits of `mode`, with the set-user-id, set-group-id and sticky bits.
pub(super) fn mode_bits(mode: Mode) -> u16 {
    MODE_BITS
        .iter()
        .filter(|(_, flag)| mode.contains(*flag))
        .fold(0, |bits, (bit, _)| bits | bit)
}

fn file_mode(permissions: FilePermissions) -> Mode {
    match permissions {
        FilePermissions::OwnerOnly => Mode::RUSR.union(Mode::WUSR),
        FilePermissions::Shared => Mode::from_raw_mode(0o644),
        FilePermissions::SharedExecutable => Mode::from_raw_mode(0o755),
        FilePermissions::Kept(bits) | FilePermissions::Umasked(bits) => bits_mode(bits),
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

/// Sets the permissions of an open file, whatever the umask is (`fchmod`). A
/// [`FilePermissions::Umasked`] file keeps what the system gave it when it was created.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn set_file_permissions(
    handle: &Handle,
    permissions: FilePermissions,
) -> Result<(), Fault> {
    match permissions {
        FilePermissions::Umasked(_) => Ok(()),
        FilePermissions::OwnerOnly
        | FilePermissions::Shared
        | FilePermissions::SharedExecutable
        | FilePermissions::Kept(_) => {
            fs::fchmod(handle, file_mode(permissions)).map_err(Fault::from)
        }
    }
}

/// Gives the open file the group `group` (`fchown` with the owner left as it is).
///
/// # Errors
///
/// The failure of the system, `EPERM` for a group the user is not in.
pub(crate) fn set_file_group(handle: &Handle, group: u32) -> Result<(), Fault> {
    let file = File::from(handle.try_clone()?);
    std::os::unix::fs::fchown(&file, None, Some(group)).map_err(Fault::from)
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

/// Whether a rename refused the no-replace flag itself, and not the names: `EINVAL`, `ENOSYS` and
/// `EOPNOTSUPP` on Linux, and `ENOTSUP` on a macOS volume that has no `RENAME_EXCL` (on Linux the two
/// are one number, so the test is on the name only where they differ).
fn flag_unsupported(error: Errno) -> bool {
    matches!(error, Errno::INVAL | Errno::NOSYS | Errno::OPNOTSUPP)
        || (cfg!(target_vendor = "apple") && error == Errno::NOTSUP)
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
        Err(error) if flag_unsupported(error) => fs::renameat(folder, from, folder, to),
        other => other,
    }
    .map_err(Fault::from)
}

/// Moves the folder `from` in `from_parent` to `to` in `to_parent`, and never replaces a folder that
/// holds anything: as [`rename_child_without_replacing`], across two folders.
///
/// # Errors
///
/// The failure of the system: `EEXIST` or `ENOTEMPTY` for a name that is taken.
pub(crate) fn move_child_folder_without_replacing(
    from_parent: &Handle,
    from: impl AsRef<OsStr>,
    to_parent: &Handle,
    to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    let (from, to) = (from.as_ref(), to.as_ref());
    match fs::renameat_with(from_parent, from, to_parent, to, RenameFlags::NOREPLACE) {
        Err(error) if flag_unsupported(error) => fs::renameat(from_parent, from, to_parent, to),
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

    use super::{move_child_folder_without_replacing, rename_child_without_replacing};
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

    /// Spec §9.6 "Archive": the change's folder moves from `specs/changes/` into `specs/archive/`
    /// across two folders, and never replaces a folder that holds anything.
    #[test]
    fn a_folder_moves_across_two_folders_and_never_replaces_one_that_holds_files() {
        let scratch = ScratchDir::new().expect("a scratch folder");
        scratch.make_dirs("changes/id").expect("made");
        scratch.write("changes/id/a", "new").expect("written");
        scratch.make_dirs("archive/taken").expect("made");
        scratch.write("archive/taken/a", "old").expect("written");
        let open = |name: &str| -> Handle {
            fs::open(
                scratch.join(name),
                OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .expect("opened")
        };
        let (changes, archive) = (open("changes"), open("archive"));
        assert!(move_child_folder_without_replacing(&changes, "id", &archive, "taken").is_err());
        assert_eq!(scratch.read_text("changes/id/a").expect("kept"), "new");
        assert_eq!(scratch.read_text("archive/taken/a").expect("kept"), "old");
        move_child_folder_without_replacing(&changes, "id", &archive, "free").expect("moved");
        assert_eq!(scratch.read_text("archive/free/a").expect("moved"), "new");
        assert!(!scratch.exists("changes/id"));
    }
}
