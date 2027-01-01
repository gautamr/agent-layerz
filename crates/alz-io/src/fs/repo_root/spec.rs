//! Reading the spec store (spec §9.6 "Untrusted content", "Read limits"). Nothing is written.
//!
//! Every folder and file is opened relative to the handle of the folder above it with
//! `O_NOFOLLOW` and `O_NONBLOCK`, so a link is reported and never followed and a pipe or a device
//! cannot hold the open; what was opened is checked with `fstat` on that handle. A file is read
//! up to 1 MiB; a path is looked at with `lstat` and never opened.

use std::io;

use alz_core::path::SafeRelPath;
use alz_core::render::write_plan::Observed;
use alz_core::spec::{
    Contents, EntryKind as SpecKind, ListedEntry, Listing, Presence, SourceFailure, SpecSource,
};

use crate::fs::read_below::{read_at_most, require_regular};
use crate::fs::read_error::ReadError;
use crate::fs::repo_root::probe::{Below, folder_at};
use crate::sys::{
    EntryKind, FaultKind, Handle, Wait, child_status, into_file, list_folder, open_child_file,
    os_str_bytes,
};

/// The most bytes of a file of the store that are read (spec §9.6 "Read limits").
const FILE_LIMIT: usize = 1_048_576;

/// The longest name of a file or folder, in bytes (`NAME_MAX` of Linux and macOS).
const NAME_LIMIT: usize = 255;

/// The spec store of a repository, read through its root capability.
#[derive(Debug)]
pub struct SpecReader<'a> {
    /// The repository root, or the `specs/` folder when `inside_specs` says so.
    root: &'a Handle,
    inside_specs: bool,
    /// The repository root, which a reader below `specs/` asks only whether a path outside `specs/`
    /// is there (`look`): a link of the store may name a file or a folder of the repository (§9.6
    /// "Links"). The folders on the way are opened and no link is followed, and no file is opened.
    repository: Option<&'a Handle>,
}

impl<'a> SpecReader<'a> {
    pub(super) const fn new(root: &'a Handle) -> Self {
        Self {
            root,
            inside_specs: false,
            repository: None,
        }
    }

    /// A reader whose folders are all opened from the handle of `specs/`, which a run of
    /// `alz spec archive` holds locked: a path of the store, which starts with `specs/`, is read
    /// below that handle and never from the repository root again. Only `look`, which opens
    /// nothing and follows no link, answers for a path outside `specs/`, from `repository`.
    pub(super) const fn below_specs(specs: &'a Handle, repository: &'a Handle) -> Self {
        Self {
            root: specs,
            inside_specs: true,
            repository: Some(repository),
        }
    }

    /// The components of `path` below the handle this reader opens from, or none when the path lies
    /// outside `specs/` for a reader that reads only below it.
    fn below<'p>(&self, path: &'p SafeRelPath) -> Option<Vec<&'p str>> {
        let segments: Vec<&str> = path.segments().collect();
        if self.inside_specs {
            segments
                .split_first()
                .filter(|(first, _)| **first == "specs")
                .map(|(_, rest)| rest.to_vec())
        } else {
            Some(segments)
        }
    }
}

fn failure(path: &str, source: &io::Error) -> SourceFailure {
    SourceFailure {
        path: path.to_owned(),
        kind: source.kind(),
    }
}

fn kind_of(kind: EntryKind) -> SpecKind {
    match kind {
        EntryKind::Folder => SpecKind::Folder,
        EntryKind::RegularFile => SpecKind::File,
        EntryKind::Link => SpecKind::Link,
        EntryKind::Other => SpecKind::Other,
    }
}

/// What stopped a walk down to a folder.
fn stopped(observed: &Observed) -> SpecKind {
    match observed {
        Observed::Link => SpecKind::Link,
        Observed::Absent | Observed::NotRegular | Observed::Regular { .. } | Observed::TooLarge => {
            SpecKind::File
        }
    }
}

impl SpecSource for SpecReader<'_> {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        let io_failure = |source: io::Error| failure(folder.as_str(), &source);
        let Some(segments) = self.below(folder) else {
            return Ok(Listing::Missing);
        };
        let handle = match folder_at(self.root, segments).map_err(io_failure)? {
            Below::Folder(handle) => handle,
            Below::Stop(Observed::Absent) => return Ok(Listing::Missing),
            Below::Stop(other) => return Ok(Listing::NotAFolder(stopped(&other))),
        };
        let mut entries = Vec::new();
        for entry in list_folder(&handle).map_err(|fault| io_failure(fault.into()))? {
            let entry = entry.map_err(|fault| io_failure(fault.into()))?;
            if matches!(os_str_bytes(entry.name()).as_ref(), b"." | b"..") {
                continue;
            }
            if entries.len() >= limit {
                return Ok(Listing::TooMany);
            }
            let kind = match entry.kind() {
                Some(kind) => kind,
                None => match child_status(&handle, entry.name()) {
                    Ok(status) => status.kind(),
                    // Gone since the directory gave its name: not an entry any more.
                    Err(fault) if fault.kind() == FaultKind::Missing => continue,
                    Err(fault) => return Err(io_failure(fault.into())),
                },
            };
            entries.push(ListedEntry {
                name: entry.name().to_string_lossy().into_owned(),
                kind: kind_of(kind),
            });
        }
        Ok(Listing::Entries(entries))
    }

    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        let io_failure = |source: io::Error| failure(file.as_str(), &source);
        let Some(segments) = self.below(file) else {
            return Ok(Contents::Missing);
        };
        let Some((name, parents)) = segments.split_last() else {
            return Ok(Contents::Missing);
        };
        let directory = match folder_at(self.root, parents.iter().copied()).map_err(io_failure)? {
            Below::Folder(handle) => handle,
            Below::Stop(Observed::Absent) => return Ok(Contents::Missing),
            Below::Stop(Observed::Link) => return Ok(Contents::Link),
            Below::Stop(Observed::NotRegular | Observed::Regular { .. } | Observed::TooLarge) => {
                return Ok(Contents::NotRegular);
            }
        };
        let handle: Handle = match open_child_file(&directory, name, Wait::Never) {
            Ok(handle) => handle,
            Err(fault) => {
                return match fault.kind() {
                    FaultKind::Missing => Ok(Contents::Missing),
                    FaultKind::Link => Ok(Contents::Link),
                    FaultKind::NotAFolder | FaultKind::NoSuchDevice | FaultKind::IsAFolder => {
                        Ok(Contents::NotRegular)
                    }
                    FaultKind::Exists
                    | FaultKind::NotEmpty
                    | FaultKind::Unsupported
                    | FaultKind::Other => Err(io_failure(fault.into())),
                };
            }
        };
        match require_regular(&handle) {
            Ok(_) => {}
            Err(ReadError::NotRegular) => return Ok(Contents::NotRegular),
            Err(ReadError::Missing) => return Ok(Contents::Missing),
            Err(ReadError::TooLarge) => return Ok(Contents::TooLarge),
            Err(ReadError::Io(source)) => return Err(io_failure(source)),
        }
        match read_at_most(into_file(handle), FILE_LIMIT) {
            Ok(bytes) => Ok(String::from_utf8(bytes).map_or(Contents::NotUtf8, Contents::Text)),
            Err(ReadError::TooLarge) => Ok(Contents::TooLarge),
            Err(ReadError::Missing | ReadError::NotRegular) => Ok(Contents::NotRegular),
            Err(ReadError::Io(source)) => Err(io_failure(source)),
        }
    }

    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        let io_failure = |source: io::Error| failure(path.as_str(), &source);
        let (root, segments) = match (self.below(path), self.repository) {
            (Some(segments), _) => (self.root, segments),
            (None, Some(repository)) => (repository, path.segments().collect()),
            (None, None) => return Ok(Presence::Absent),
        };
        // No component is left only for the `specs/` folder itself, which a reader below it holds
        // locked and opened: a link to it (`../`, `./`) names a folder that is there.
        let Some((name, parents)) = segments.split_last() else {
            return Ok(if self.inside_specs {
                Presence::Present
            } else {
                Presence::Absent
            });
        };
        // A name longer than the file system allows names nothing; asking would only fail with
        // an error that ends the run.
        if segments.iter().any(|segment| segment.len() > NAME_LIMIT) {
            return Ok(Presence::Absent);
        }
        match folder_at(root, parents.iter().copied()).map_err(io_failure)? {
            Below::Stop(_) => Ok(Presence::Absent),
            Below::Folder(directory) => match child_status(&directory, name) {
                Ok(status) => Ok(match status.kind() {
                    EntryKind::RegularFile | EntryKind::Folder => Presence::Present,
                    EntryKind::Link | EntryKind::Other => Presence::Absent,
                }),
                Err(fault) if fault.kind() == FaultKind::Missing => Ok(Presence::Absent),
                Err(fault) => Err(io_failure(fault.into())),
            },
        }
    }
}
