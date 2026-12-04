//! Removing a folder and everything in it, never following a link.

use std::ffi::{CStr, CString, OsStr};
use std::os::fd::OwnedFd;
use std::os::unix::ffi::OsStrExt;

use rustix::fs::{self, AtFlags, FileType, Mode, OFlags};

use crate::sys::FileId;
use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;
use crate::sys::unix::inspect::status_of;

fn identity(folder: &OwnedFd) -> Result<FileId, Fault> {
    status_of(folder).map(|status| status.id())
}

fn open_directory(parent: &OwnedFd, name: &CStr) -> Result<OwnedFd, Fault> {
    fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(Fault::from)
}

/// A folder on the way down in [`remove_tree`]: its name in its parent, which folder its parent is
/// (`None` for the folder `remove_tree` was given), and the folders in it that are yet to be
/// removed.
struct Level {
    name: CString,
    parent: Option<FileId>,
    pending: Vec<CString>,
}

impl Level {
    /// Enters `folder`: every entry that is not a folder is removed at once, a link as a link, and
    /// the folders are kept to be entered one at a time.
    fn enter(folder: &OwnedFd, name: CString, parent: Option<FileId>) -> Result<Self, Fault> {
        let names = fs::Dir::read_from(folder)?
            .map(|entry| entry.map(|entry| entry.file_name().to_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut pending = Vec::new();
        for child in names
            .into_iter()
            .filter(|child| !matches!(child.to_bytes(), b"." | b".."))
        {
            let status = fs::statat(folder, child.as_c_str(), AtFlags::SYMLINK_NOFOLLOW)?;
            match FileType::from_raw_mode(status.st_mode) {
                FileType::Directory => pending.push(child),
                FileType::RegularFile
                | FileType::Symlink
                | FileType::Fifo
                | FileType::Socket
                | FileType::CharacterDevice
                | FileType::BlockDevice
                | FileType::Unknown => fs::unlinkat(folder, child.as_c_str(), AtFlags::empty())?,
            }
        }
        Ok(Self {
            name,
            parent,
            pending,
        })
    }
}

/// Removes the folder `name` in `parent` and everything in it, never following a link: a link
/// is removed as a link, and a folder is entered only through `O_NOFOLLOW`.
///
/// The walk is a loop over an explicit stack of names, so the depth of the tree costs neither call
/// frames nor open handles: one handle is on the folder being emptied and one more is open for the
/// moment of going up. Going up opens `..` and checks that it is the folder that was left from
/// (device and inode), so a rename of the tree meanwhile removes nothing it should not.
///
/// # Errors
///
/// The failure of the system; `ELOOP` or `ENOTDIR` when `name` is a link or not a folder.
pub(crate) fn remove_tree(parent: &Handle, name: impl AsRef<OsStr>) -> Result<(), Fault> {
    let name = CString::new(name.as_ref().as_bytes()).map_err(|_nul| Fault::INVALID)?;
    remove_named_tree(parent, &name)
}

fn remove_named_tree(parent: &OwnedFd, name: &CStr) -> Result<(), Fault> {
    let mut current = open_directory(parent, name)?;
    let mut levels = vec![Level::enter(&current, name.to_owned(), None)?];
    loop {
        let Some(level) = levels.last_mut() else {
            return Ok(());
        };
        if let Some(child) = level.pending.pop() {
            let from = identity(&current)?;
            let below = open_directory(&current, child.as_c_str())?;
            levels.push(Level::enter(&below, child, Some(from))?);
            current = below;
            continue;
        }
        // Nothing is left in this folder: it is removed from the folder above it.
        let Some(done) = levels.pop() else {
            return Ok(());
        };
        let Some(expected) = done.parent else {
            return fs::unlinkat(parent, done.name.as_c_str(), AtFlags::REMOVEDIR)
                .map_err(Fault::from);
        };
        let above = open_directory(&current, c"..")?;
        if identity(&above)? != expected {
            return Err(Fault::STALE);
        }
        fs::unlinkat(&above, done.name.as_c_str(), AtFlags::REMOVEDIR)?;
        current = above;
    }
}

#[cfg(test)]
mod tests {
    use alz_test_support::ScratchDir;
    use rustix::fs::{self, AtFlags, Mode, OFlags};

    use super::{open_directory, remove_named_tree};
    use crate::sys::Handle;

    /// A handle on the scratch folder, to remove folders below.
    fn open_scratch(scratch: &ScratchDir) -> Handle {
        fs::open(
            scratch.path(),
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .expect("opened")
    }

    #[test]
    fn a_tree_far_deeper_than_the_open_file_limit_is_removed_with_two_handles() {
        let scratch = ScratchDir::new().expect("a scratch folder");
        let root = open_scratch(&scratch);
        fs::mkdirat(&root, c"deep", Mode::RWXU).expect("made");
        // Each level holds a file; only the handle on the deepest folder is kept while building.
        let deepest = (0..600).try_fold(
            open_directory(&root, c"deep").expect("opened"),
            |folder, _| {
                fs::mkdirat(&folder, c"d", Mode::RWXU)?;
                fs::openat(&folder, c"f", OFlags::WRONLY | OFlags::CREATE, Mode::RUSR)?;
                open_directory(&folder, c"d")
            },
        );
        assert!(deepest.is_ok(), "{deepest:?}");
        drop(deepest);
        remove_named_tree(&root, c"deep").expect("removed");
        assert!(!scratch.exists("deep"));
    }

    #[test]
    fn a_link_in_the_tree_is_removed_as_a_link_and_what_it_names_stays() {
        let scratch = ScratchDir::new().expect("a scratch folder");
        scratch.make_dirs("outside/inner").expect("made");
        scratch.write("outside/inner/keep", "x").expect("written");
        scratch.make_dirs("tree/a/b").expect("made");
        scratch.write("tree/a/b/file", "x").expect("written");
        scratch
            .make_link("tree/a/link", scratch.join("outside"))
            .expect("linked");
        scratch.make_link("tree/b-link", "a").expect("linked");
        remove_named_tree(&open_scratch(&scratch), c"tree").expect("removed");
        assert!(!scratch.exists("tree"));
        assert!(scratch.is_file("outside/inner/keep"));
    }

    #[test]
    fn a_name_that_is_a_link_is_not_entered() {
        let scratch = ScratchDir::new().expect("a scratch folder");
        scratch.make_dirs("outside").expect("made");
        scratch.write("outside/keep", "x").expect("written");
        scratch
            .make_link("tree", scratch.join("outside"))
            .expect("linked");
        assert!(remove_named_tree(&open_scratch(&scratch), c"tree").is_err());
        assert!(scratch.is_file("outside/keep"));
        fs::unlinkat(open_scratch(&scratch), c"tree", AtFlags::empty()).expect("unlinked");
    }
}
