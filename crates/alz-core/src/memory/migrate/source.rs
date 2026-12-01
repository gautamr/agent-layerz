//! What the capability layer reads in the account folders (spec §7.14 "Sources"): the notes of a
//! memory folder, each already a valid name and within the size limit, and the entries that were
//! listed and not read. Note contents are untrusted: nothing here prints them.

use thiserror::Error;

use crate::memory::migrate::{NoteName, TildePath};

/// The largest note that is read, in bytes (1 MiB).
pub const MAX_NOTE_BYTES: usize = 1024 * 1024;

/// Why an entry of a memory folder was listed and not read (spec §7.14 "Sources").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Error)]
pub enum Unread {
    /// A link, which is never followed.
    #[error("a link")]
    Link,
    /// Not a regular file: a folder, a device, a socket.
    #[error("not a regular file")]
    NotARegularFile,
    /// A name that is not a note name (§7.14 "Sources").
    #[error("not a note name")]
    NotANoteName,
    /// Larger than [`MAX_NOTE_BYTES`].
    #[error("larger than 1 MiB")]
    TooLarge,
    /// A regular file that could not be opened or read (a permission, a failing disk).
    #[error("cannot be read")]
    Unreadable,
}

/// A regular file read from a memory folder: a valid name and at most [`MAX_NOTE_BYTES`] bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SourceNote {
    name: NoteName,
    bytes: Vec<u8>,
}

impl SourceNote {
    /// A note read from a folder.
    ///
    /// # Errors
    ///
    /// [`Unread::TooLarge`] when `bytes` is over [`MAX_NOTE_BYTES`].
    pub fn new(name: NoteName, bytes: Vec<u8>) -> Result<Self, Unread> {
        if bytes.len() > MAX_NOTE_BYTES {
            Err(Unread::TooLarge)
        } else {
            Ok(Self { name, bytes })
        }
    }

    /// The note's name.
    #[must_use]
    pub const fn name(&self) -> &NoteName {
        &self.name
    }

    /// The note's bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// One entry of a memory folder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SourceEntry {
    /// A note that was read.
    Note(SourceNote),
    /// An entry that was listed and never opened. `name` is untrusted text, for display after it
    /// is escaped (§10.1).
    Unread {
        /// The entry's name as the folder lists it.
        name: String,
        /// Why it was not read.
        why: Unread,
    },
}

impl SourceEntry {
    /// The entry's name, for ordering and display.
    #[must_use]
    pub fn name(&self) -> &str {
        match self {
            Self::Note(note) => note.name().as_str(),
            Self::Unread { name, .. } => name,
        }
    }
}

/// What reading one memory folder gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderRead {
    /// The entries of the folder, in any order.
    Entries(Vec<SourceEntry>),
    /// The folder's real path is not inside an account folder, so it was not read.
    OutsideAccounts,
}

/// One memory folder, in the order of the account folders (§7.14 "Sources"), with what was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRead {
    /// The folder, written from `~/`.
    pub folder: TildePath,
    /// What was read in it.
    pub read: FolderRead,
}

#[cfg(test)]
mod tests {
    use super::{MAX_NOTE_BYTES, SourceNote, Unread};
    use crate::memory::migrate::NoteName;

    /// Spec §7.14 "Sources": a note is at most 1 MiB.
    #[test]
    fn a_note_of_one_mebibyte_is_read_and_one_byte_more_is_too_large() {
        let name = NoteName::try_from("a.md").expect("a note name");
        assert!(SourceNote::new(name.clone(), vec![b'a'; MAX_NOTE_BYTES]).is_ok());
        assert_eq!(
            SourceNote::new(name, vec![b'a'; MAX_NOTE_BYTES + 1]),
            Err(Unread::TooLarge)
        );
    }
}
