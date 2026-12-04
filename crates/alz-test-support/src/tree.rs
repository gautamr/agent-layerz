//! Whole folders as values: copying one, and reading every file of one with its executable bit.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A regular file of a folder: its bytes and whether the owner-execute bit is set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeFile {
    /// The content.
    pub bytes: Vec<u8>,
    /// The owner-execute bit.
    pub executable: bool,
}

/// Copies the folder `from` to `to`, which is made: every file with its mode, every folder, no
/// link followed or made.
///
/// # Errors
///
/// The first error of reading or writing.
pub fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    fs::read_dir(from)?.try_for_each(|entry| {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)
        } else if kind.is_file() {
            fs::copy(entry.path(), &target).map(|_bytes| ())
        } else {
            Ok(())
        }
    })
}

/// Every regular file below `root`, by its `/`-separated path from `root`, `.git` folders left
/// out. Links and other entries are not listed.
///
/// # Errors
///
/// The first error of listing or reading.
pub fn read_tree(root: &Path) -> io::Result<BTreeMap<String, TreeFile>> {
    let mut found = BTreeMap::new();
    collect(root, "", &mut found)?;
    Ok(found)
}

fn collect(folder: &Path, prefix: &str, found: &mut BTreeMap<String, TreeFile>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" {
            continue;
        }
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let kind = entry.file_type()?;
        if kind.is_dir() {
            collect(&entry.path(), &path, found)?;
        } else if kind.is_file() {
            let executable = is_executable(&entry.metadata()?);
            found.insert(
                path,
                TreeFile {
                    bytes: fs::read(entry.path())?,
                    executable,
                },
            );
        }
    }
    Ok(())
}

/// The permission bits of an entry: the mode on Unix. Windows has no mode, so the bits are what its
/// read-only attribute allows, `0o444` or `0o666`, which still shows a change of that attribute.
#[cfg(unix)]
fn permission_bits(metadata: &fs::Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    metadata.permissions().mode() & 0o7777
}

/// See the Unix version.
#[cfg(not(unix))]
fn permission_bits(metadata: &fs::Metadata) -> u32 {
    if metadata.permissions().readonly() {
        0o444
    } else {
        0o666
    }
}

/// Whether the owner-execute bit is set.
#[cfg(unix)]
fn is_executable(metadata: &fs::Metadata) -> bool {
    permission_bits(metadata) & 0o100 != 0
}

/// Windows has no execute bit, so nothing is executable there.
#[cfg(not(unix))]
fn is_executable(_metadata: &fs::Metadata) -> bool {
    false
}

/// The names of the entries directly in `folder`, sorted; none when it cannot be listed.
#[must_use]
pub fn folder_names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// What one entry of a folder is, without following a link: its kind, its full permission bits and,
/// for a file, its length, so a change of kind, mode, target or size is seen even where the file
/// cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entry {
    /// A folder and its mode.
    Folder {
        /// The permission bits, including the type-independent special bits.
        mode: u32,
    },
    /// A regular file, its mode and its length in bytes.
    File {
        /// The permission bits.
        mode: u32,
        /// The length.
        length: u64,
    },
    /// A symbolic link and where it points.
    Link {
        /// The target as stored.
        target: PathBuf,
    },
    /// A pipe, a socket or a device, and its mode.
    Other {
        /// The permission bits.
        mode: u32,
    },
}

/// Every entry below `root`, folders, links and other entries included, by its `/`-separated path
/// from `root`, each with [`Entry`]. Nothing is opened but folders, so files that cannot be read
/// are listed too; a folder that cannot be listed is an error. `.git` is not skipped.
///
/// # Errors
///
/// The first error of listing or `lstat`.
pub fn snapshot(root: &Path) -> io::Result<BTreeMap<String, Entry>> {
    let mut found = BTreeMap::new();
    walk(root, "", &mut found)?;
    Ok(found)
}

fn walk(folder: &Path, prefix: &str, found: &mut BTreeMap<String, Entry>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = if prefix.is_empty() {
            name
        } else {
            format!("{prefix}/{name}")
        };
        let metadata = fs::symlink_metadata(entry.path())?;
        let mode = permission_bits(&metadata);
        let kind = metadata.file_type();
        if kind.is_dir() {
            found.insert(path.clone(), Entry::Folder { mode });
            walk(&entry.path(), &path, found)?;
        } else if kind.is_symlink() {
            found.insert(
                path,
                Entry::Link {
                    target: fs::read_link(entry.path())?,
                },
            );
        } else if kind.is_file() {
            found.insert(
                path,
                Entry::File {
                    mode,
                    length: metadata.len(),
                },
            );
        } else {
            found.insert(path, Entry::Other { mode });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    // Modes and `set_mode` are Unix concepts (TASK-175.11).
    #[cfg(unix)]
    use {
        super::{Entry, snapshot},
        crate::ScratchDir,
        std::fs,
        std::os::unix::fs::PermissionsExt,
    };

    #[cfg(unix)]
    #[test]
    fn a_snapshot_records_folders_links_and_modes_that_read_tree_ignores() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("a/b").expect("made");
        scratch.write("a/f", "xyz").expect("written");
        scratch.make_link("a/l", "f").expect("linked");
        scratch.set_mode("a/f", 0o640).expect("mode");
        let found = snapshot(&scratch.join("a")).expect("a snapshot");
        assert_eq!(
            found.get("f"),
            Some(&Entry::File {
                mode: 0o640,
                length: 3
            })
        );
        assert_eq!(found.get("l"), Some(&Entry::Link { target: "f".into() }));
        assert!(matches!(found.get("b"), Some(Entry::Folder { .. })));
        scratch.set_mode("a/f", 0o600).expect("mode");
        assert_ne!(snapshot(&scratch.join("a")).expect("again"), found);
        fs::set_permissions(scratch.join("a/b"), fs::Permissions::from_mode(0o700)).expect("mode");
    }
}
