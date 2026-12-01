//! Reading the notes of one memory folder in an account folder (spec §7.14 "Sources", §9.1
//! exception, decision-51 (c)).
//!
//! The folder is opened by its real path, one component at a time without following a link
//! ([`open_real_dir`]). Every entry is listed with the kind the listing reports; only a regular
//! file whose name is a note name is opened, relative to the folder's handle, with `O_NOFOLLOW`
//! and `O_NONBLOCK`, checked with `fstat` on the handle it read and read for at most 1 MiB. A
//! link, a folder, a pipe, a name that is not a note name and a file that is too large are listed
//! and never opened.

use std::io;
use std::path::Path;

use alz_core::memory::migrate::{MAX_NOTE_BYTES, NoteName, SourceEntry, SourceNote, Unread};
use rustix::fs::{AtFlags, Dir as Listing, FileType, statat};

use crate::fs::read_below::read_segments_below;
use crate::fs::read_error::ReadError;
use crate::fs::real_dir::open_real_dir;

/// The most entries of a memory folder that are listed; a folder with more is refused.
const MAX_ENTRIES: usize = 10_000;

/// Reads the entries of the folder at `real`, an existing folder's real path, in the order the
/// system lists them.
///
/// # Errors
///
/// The error of the system when the folder cannot be opened or listed, or `InvalidData` when it
/// holds more than 10 000 entries.
pub(crate) fn read_entries(real: &Path) -> io::Result<Vec<SourceEntry>> {
    let handle = open_real_dir(real)?;
    let listed = Listing::read_from(&handle)
        .map_err(io::Error::from)?
        .take(MAX_ENTRIES + 1)
        .map(|entry| {
            entry
                .map_err(io::Error::from)
                .map(|entry| (entry.file_name().to_bytes().to_vec(), entry.file_type()))
        })
        .filter(|listed| {
            listed
                .as_ref()
                .map_or(true, |(name, _)| name != b"." && name != b"..")
        })
        .collect::<io::Result<Vec<_>>>()?;
    if listed.len() > MAX_ENTRIES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "too many entries in a memory folder",
        ));
    }
    Ok(listed
        .into_iter()
        .map(|(name, kind)| entry_of(&handle, name, kind))
        .collect())
}

/// What the folder's entry `raw` of listed kind `kind` is.
fn entry_of(handle: &std::os::fd::OwnedFd, raw: Vec<u8>, kind: FileType) -> SourceEntry {
    let shown = String::from_utf8_lossy(&raw).into_owned();
    let unread = |why| SourceEntry::Unread {
        name: shown.clone(),
        why,
    };
    let Ok(text) = String::from_utf8(raw) else {
        return unread(Unread::NotANoteName);
    };
    // A file system that does not report the kind of an entry is asked, without following links.
    let kind = if kind == FileType::Unknown {
        statat(handle, text.as_str(), AtFlags::SYMLINK_NOFOLLOW)
            .map_or(FileType::Unknown, |status| {
                FileType::from_raw_mode(status.st_mode)
            })
    } else {
        kind
    };
    match kind {
        FileType::Symlink => unread(Unread::Link),
        FileType::RegularFile => NoteName::try_from(text.as_str()).map_or_else(
            |_not_a_note| unread(Unread::NotANoteName),
            |name| note_of(handle, &text, name),
        ),
        FileType::Directory
        | FileType::Fifo
        | FileType::Socket
        | FileType::CharacterDevice
        | FileType::BlockDevice
        | FileType::Unknown => unread(Unread::NotARegularFile),
    }
}

/// Opens and reads the note `name`, which the listing said is a regular file.
fn note_of(handle: &std::os::fd::OwnedFd, text: &str, name: NoteName) -> SourceEntry {
    let unread = |why| SourceEntry::Unread {
        name: text.to_owned(),
        why,
    };
    match read_segments_below(handle, &[text], MAX_NOTE_BYTES) {
        Ok(file) => {
            SourceNote::new(name, file.into_bytes()).map_or_else(&unread, SourceEntry::Note)
        }
        Err(ReadError::TooLarge) => unread(Unread::TooLarge),
        // The entry was a regular file when it was listed, and is not one now: a link put there.
        Err(ReadError::NotRegular | ReadError::Missing) => unread(Unread::NotARegularFile),
        Err(ReadError::Io(_)) => unread(Unread::Unreadable),
    }
}
