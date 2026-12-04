//! Listing a folder: unreachable on Windows, because no handle can exist.

use crate::sys::ListedEntry;
use crate::sys::windows::fault::Fault;
use crate::sys::windows::handle::Handle;

/// The entries of a folder. It has no value on Windows yet.
#[derive(Debug)]
pub(crate) enum Listing {}

/// The entries of the folder behind `handle`: unreachable, there is no handle.
pub(crate) fn list_folder(handle: &Handle) -> Result<Listing, Fault> {
    match *handle {}
}

impl Iterator for Listing {
    type Item = Result<ListedEntry, Fault>;

    fn next(&mut self) -> Option<Self::Item> {
        match *self {}
    }
}
