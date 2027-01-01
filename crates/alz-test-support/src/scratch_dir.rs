//! A directory made for one test and removed when the value is dropped.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
#[cfg(unix)]
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

/// Counts the directories this process has made, so two tests never share a name.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// How many taken names [`ScratchDir::new`] skips before it gives up.
const NAME_ATTEMPTS: usize = 1000;

/// A new, empty directory under the system's temporary directory, removed with everything in it
/// when the value is dropped. The name holds the process id and a counter, and the directory is
/// created exclusively. A run that is cut off leaves its directory behind, and a later process
/// may get the same id, so a name that is taken is skipped for the next one: a stale or planted
/// path is never reused and never touched.
#[derive(Debug)]
pub struct ScratchDir {
    path: PathBuf,
}

impl ScratchDir {
    /// Makes the directory.
    ///
    /// # Errors
    ///
    /// The error of creating the directory, or `AlreadyExists` once 1000 names in a
    /// row were taken.
    pub fn new() -> io::Result<Self> {
        Self::in_folder(&std::env::temp_dir(), || {
            NEXT.fetch_add(1, Ordering::Relaxed)
        })
    }

    /// Makes the directory in `base`, taking each number from `numbers` in turn until a name is
    /// free. Separate from [`ScratchDir::new`] so that a test can give it a folder and a counter
    /// of its own, and so share nothing with the tests that run beside it.
    fn in_folder(base: &Path, mut numbers: impl FnMut() -> u64) -> io::Result<Self> {
        std::iter::repeat_with(|| {
            base.join(format!("alz-test-{}-{}", std::process::id(), numbers()))
        })
        .take(NAME_ATTEMPTS)
        .find_map(|path| match fs::create_dir(&path) {
            Ok(()) => Some(Ok(Self { path })),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => None,
            Err(error) => Some(Err(error)),
        })
        .unwrap_or_else(|| {
            Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{NAME_ATTEMPTS} scratch directory names in a row were taken"),
            ))
        })
    }

    /// The directory's path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path of `name` inside the directory.
    #[must_use]
    pub fn join(&self, name: impl AsRef<Path>) -> PathBuf {
        self.path.join(name)
    }

    /// Writes a regular file `name` with `contents`, replacing any file of that name.
    ///
    /// # Errors
    ///
    /// The error of writing the file.
    pub fn write(&self, name: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
        fs::write(self.join(name), contents)
    }

    /// Writes an executable file `name` (mode 0755) with `contents`.
    ///
    /// A short-lived `/bin/sh` child writes the file, so this process never holds it open for
    /// writing. Otherwise a parallel test that forks while the file is open would carry that
    /// handle into its child, and running the file would fail with `ETXTBSY` on Linux
    /// (TASK-74).
    ///
    /// # Errors
    ///
    /// The error of starting the child or of feeding it, or an error naming the child's exit
    /// status when it could not write the file or set its mode.
    #[cfg(unix)]
    pub fn write_executable(
        &self,
        name: impl AsRef<Path>,
        contents: impl AsRef<[u8]>,
    ) -> io::Result<()> {
        use std::io::Write as _;
        use std::process::Stdio;

        let path = self.join(name);
        let mut child = Command::new("/bin/sh")
            .args(["-c", r#"cat > "$1" && chmod 755 "$1""#, "sh"])
            .arg(&path)
            .stdin(Stdio::piped())
            .spawn()?;
        let fed = child
            .stdin
            .take()
            .map_or(Ok(()), |mut stdin| stdin.write_all(contents.as_ref()));
        let status = child.wait()?;
        fed?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "writing the executable {} failed: {status}",
                path.display()
            )))
        }
    }

    /// The bytes of the file `name`.
    ///
    /// # Errors
    ///
    /// The error of reading the file.
    pub fn read(&self, name: impl AsRef<Path>) -> io::Result<Vec<u8>> {
        fs::read(self.join(name))
    }

    /// Whether `name` exists inside the directory, links not followed.
    #[must_use]
    pub fn exists(&self, name: impl AsRef<Path>) -> bool {
        fs::symlink_metadata(self.join(name)).is_ok()
    }

    /// Makes a folder `name`.
    ///
    /// # Errors
    ///
    /// The error of creating the folder.
    pub fn make_dir(&self, name: impl AsRef<Path>) -> io::Result<()> {
        fs::create_dir(self.join(name))
    }

    /// Makes the folder `name` and the folders above it that are missing.
    ///
    /// # Errors
    ///
    /// The error of creating the folders.
    pub fn make_dirs(&self, name: impl AsRef<Path>) -> io::Result<()> {
        fs::create_dir_all(self.join(name))
    }

    /// The real path of the directory itself, every link resolved.
    ///
    /// # Errors
    ///
    /// The error of resolving the path.
    pub fn real_path(&self) -> io::Result<PathBuf> {
        fs::canonicalize(&self.path)
    }

    /// Reads the file `name` as UTF-8 text.
    ///
    /// # Errors
    ///
    /// The error of reading the file, or of the text not being UTF-8.
    pub fn read_text(&self, name: impl AsRef<Path>) -> io::Result<String> {
        fs::read_to_string(self.join(name))
    }

    /// Removes the folder `name` with everything in it.
    ///
    /// # Errors
    ///
    /// The error of removing it.
    pub fn remove_tree(&self, name: impl AsRef<Path>) -> io::Result<()> {
        fs::remove_dir_all(self.join(name))
    }

    /// Removes the file or link `name`; a link is removed as a link, not followed.
    ///
    /// # Errors
    ///
    /// The error of removing it.
    pub fn remove_file(&self, name: impl AsRef<Path>) -> io::Result<()> {
        fs::remove_file(self.join(name))
    }

    /// The permission bits of `name`, such as `0o644`, links followed.
    ///
    /// # Errors
    ///
    /// The error of reading its metadata.
    #[cfg(unix)]
    pub fn mode(&self, name: impl AsRef<Path>) -> io::Result<u32> {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(self.join(name)).map(|meta| meta.permissions().mode() & 0o777)
    }

    /// Renames `from` to `to`, both inside the directory.
    ///
    /// # Errors
    ///
    /// The error of renaming.
    pub fn rename(&self, from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
        fs::rename(self.join(from), self.join(to))
    }

    /// Makes `name` a second name (a hard link) of the file `existing`, both inside the directory.
    ///
    /// # Errors
    ///
    /// The error of linking.
    pub fn make_hard_link(
        &self,
        name: impl AsRef<Path>,
        existing: impl AsRef<Path>,
    ) -> io::Result<()> {
        fs::hard_link(self.join(existing), self.join(name))
    }

    /// Sets the permission bits of `name`, such as `0o500`.
    ///
    /// # Errors
    ///
    /// The error of setting them.
    #[cfg(unix)]
    pub fn set_mode(&self, name: impl AsRef<Path>, mode: u32) -> io::Result<()> {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(self.join(name), fs::Permissions::from_mode(mode))
    }

    /// Whether `name` is a folder, links followed.
    #[must_use]
    pub fn is_dir(&self, name: impl AsRef<Path>) -> bool {
        fs::metadata(self.join(name)).is_ok_and(|meta| meta.is_dir())
    }

    /// Whether `name` is a regular file, links followed.
    #[must_use]
    pub fn is_file(&self, name: impl AsRef<Path>) -> bool {
        fs::metadata(self.join(name)).is_ok_and(|meta| meta.is_file())
    }

    /// The names inside the folder `name`, sorted; none when it cannot be listed.
    #[must_use]
    pub fn list(&self, name: impl AsRef<Path>) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.join(name))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// Makes a symbolic link `name` that points at `target`, which is stored as it is given.
    ///
    /// # Errors
    ///
    /// The error of creating the link. On Windows, creating a link needs the symbolic-link
    /// privilege (an administrator, or developer mode), and the link is a folder link or a file
    /// link by what `target` is, resolved from the link's own folder, when it is made.
    pub fn make_link(&self, name: impl AsRef<Path>, target: impl AsRef<Path>) -> io::Result<()> {
        make_symlink(target, self.join(name))
    }

    /// Makes a FIFO (named pipe) `name`. Opening it for reading blocks until a writer opens it,
    /// unless the open is non-blocking.
    ///
    /// # Errors
    ///
    /// The error of running `mkfifo`, or its failure status.
    #[cfg(unix)]
    pub fn make_fifo(&self, name: impl AsRef<Path>) -> io::Result<()> {
        let status = Command::new("mkfifo").arg(self.join(name)).status()?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other("mkfifo failed"))
        }
    }
}

/// Makes the symbolic link `link` that points at `target`, as stored, for a test that has no
/// [`ScratchDir`] to make it in. See [`ScratchDir::make_link`] for Windows.
///
/// # Errors
///
/// The error of creating the link.
#[cfg(unix)]
pub fn make_symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// Makes the symbolic link `link` that points at `target`, as stored, for a test that has no
/// [`ScratchDir`] to make it in. Windows has a link kind per target kind, so the target decides,
/// read from the link's folder, and creating a link needs the symbolic-link privilege.
///
/// # Errors
///
/// The error of creating the link.
#[cfg(windows)]
pub fn make_symlink(target: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    let (target, link) = (target.as_ref(), link.as_ref());
    let resolved = link
        .parent()
        .map_or_else(|| target.to_path_buf(), |folder| folder.join(target));
    if resolved.is_dir() {
        std::os::windows::fs::symlink_dir(target, link)
    } else {
        std::os::windows::fs::symlink_file(target, link)
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        // A directory that cannot be removed is left to the system's temporary-file cleanup;
        // a destructor never fails.
        fs::remove_dir_all(&self.path).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test plants names in a folder of its own and draws numbers from a counter of its own.
    /// It never reads the process-wide counter, which the other tests of this crate advance while
    /// they make their directories, so no test can take a name this one has planted.
    #[test]
    fn a_taken_name_is_skipped_and_the_folder_of_that_name_is_left_untouched() {
        let base = ScratchDir::new().expect("a folder of its own for the names");
        let name = |n: u64| base.join(format!("alz-test-{}-{n}", std::process::id()));
        let planted = (0..3).map(name).collect::<Vec<_>>();
        for path in &planted {
            fs::create_dir(path).expect("planted");
            fs::write(path.join("keep"), "planted").expect("written");
        }
        let counter = AtomicU64::new(0);
        let scratch =
            ScratchDir::in_folder(base.path(), || counter.fetch_add(1, Ordering::Relaxed))
                .expect("a scratch directory past the taken names");
        assert_eq!(
            scratch.path(),
            name(3),
            "the first free name, after the three taken"
        );
        assert_eq!(
            scratch.list(""),
            Vec::<String>::new(),
            "the new folder is empty"
        );
        for path in &planted {
            assert_eq!(fs::read(path.join("keep")).expect("kept"), b"planted");
        }
    }

    #[test]
    fn gives_up_when_every_name_it_tries_is_taken() {
        let base = ScratchDir::new().expect("a folder of its own for the names");
        let name = |n: u64| base.join(format!("alz-test-{}-{n}", std::process::id()));
        (0_u64..)
            .take(NAME_ATTEMPTS)
            .map(name)
            .for_each(|path| fs::create_dir(path).expect("planted"));
        let counter = AtomicU64::new(0);
        let error = ScratchDir::in_folder(base.path(), || counter.fetch_add(1, Ordering::Relaxed))
            .expect_err("no name is free");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    }
}
