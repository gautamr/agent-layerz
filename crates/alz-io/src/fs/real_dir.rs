//! Opening a folder whose real path is already known, without trusting that nothing changed since
//! it was found (decision-27): each component is opened relative to the one before it with
//! `O_NOFOLLOW | O_DIRECTORY`, so a name that was swapped for a link after the real path was found
//! is refused instead of followed.

use std::io;
use std::os::fd::OwnedFd;
use std::path::{Component, Path};

use rustix::fs::{self, Mode, OFlags};

/// Opens the folder at `real`, an absolute path with no link in it, one component at a time from
/// `/`.
///
/// # Errors
///
/// `InvalidInput` for a path that is not absolute or holds a `.` or `..` component, and the error
/// of the operating system otherwise, `ELOOP` or `ENOTDIR` when a component is a link or not a
/// folder.
pub(crate) fn open_real_dir(real: &Path) -> io::Result<OwnedFd> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let root = fs::open("/", flags, Mode::empty()).map_err(io::Error::from)?;
    if !real.is_absolute() {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    real.components()
        .try_fold(root, |directory, component| match component {
            Component::RootDir => Ok(directory),
            Component::Normal(name) => {
                fs::openat(&directory, name, flags, Mode::empty()).map_err(io::Error::from)
            }
            Component::CurDir | Component::ParentDir | Component::Prefix(_) => {
                Err(io::Error::from(io::ErrorKind::InvalidInput))
            }
        })
}

#[cfg(test)]
mod tests {
    use alz_test_support::ScratchDir;

    use super::open_real_dir;

    /// A folder is opened by its real path, and a link on the way is refused rather than followed.
    #[test]
    fn a_real_path_opens_and_a_link_on_the_way_is_refused() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("a/b").expect("made");
        scratch.make_link("l", "a").expect("linked");
        let real = scratch.real_path().expect("a real path");
        assert!(open_real_dir(&real.join("a/b")).is_ok());
        assert!(open_real_dir(&real.join("l/b")).is_err());
        assert!(open_real_dir(&real.join("a/../a")).is_err());
        assert!(open_real_dir(std::path::Path::new("a/b")).is_err());
    }
}
