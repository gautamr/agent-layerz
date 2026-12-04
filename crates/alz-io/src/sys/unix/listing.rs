//! Listing a folder, one entry at a time.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use rustix::fs::{Dir, DirEntry};

use crate::sys::ListedEntry;
use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;
use crate::sys::unix::inspect::entry_kind;

/// The entries of a folder, read as they are asked for, so that a walk never reads past a limit.
#[derive(Debug)]
pub(crate) struct Listing(Dir);

/// The entries of the folder behind `handle`, `.` and `..` included, in the order the system
/// lists them. The listing has a handle of its own.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn list_folder(handle: &Handle) -> Result<Listing, Fault> {
    Dir::read_from(handle).map(Listing).map_err(Fault::from)
}

fn listed(entry: &DirEntry) -> ListedEntry {
    ListedEntry::new(
        OsStr::from_bytes(entry.file_name().to_bytes()).to_owned(),
        entry_kind(entry.file_type()),
    )
}

impl Iterator for Listing {
    type Item = Result<ListedEntry, Fault>;

    fn next(&mut self) -> Option<Self::Item> {
        self.0
            .next()
            .map(|entry| entry.map(|entry| listed(&entry)).map_err(Fault::from))
    }
}
