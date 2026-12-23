//! Reading the repository for the documentation check (spec §9.5 "What the check reads", "Read
//! limits"). Nothing is written.
//!
//! The walk starts at the repository root handle and goes folder by folder: every folder and every
//! file is opened relative to the handle of the folder above it, with `O_NOFOLLOW` and
//! `O_NONBLOCK`, so a link is reported (DOC901) and never followed, and a pipe or a device cannot
//! hold the open. What was opened is checked with `fstat` on that handle. A doc is read up to
//! 1 MiB, any other file for at most its first 16 bytes, and `alz-core` is told what it found,
//! entry by entry, so no more than one doc is in memory at a time.
//!
//! The walk holds at most two open folders, however deep the tree is: a folder still to be listed
//! is remembered by its names, and is opened again from the root, one segment at a time and with
//! `O_NOFOLLOW` on each, when its turn comes. So the open files of the process do not grow with
//! the depth of the tree.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::vec::IntoIter;

use alz_core::docs_check::{Contents, DocText, Entry, Origin, Scope, Wanted, What};
use alz_core::render::write_plan::Observed;
use alz_core::stack::docs::DocsPath;

use crate::fs::read_below::{read_at_most, require_regular};
use crate::fs::read_error::ReadError;
use crate::fs::repo_root::error::RepoError;
use crate::fs::repo_root::probe::{Below, step_into};
use crate::sys::{
    EntryKind, Fault, FaultKind, Handle, Wait, child_status, duplicate, into_file, list_folder,
    open_child_file, os_str_bytes,
};

/// The most bytes of a doc that are read (spec §9.5 "Read limits").
const DOC_LIMIT: usize = 1_048_576;

/// The bytes of a file that is not a doc that are read, to tell a raw source (DOC106).
const HEAD_LIMIT: u64 = 16;

/// Folds `step` over every entry the check reads: the entries of the root, then those of each doc
/// folder at any depth. A role that reads nothing gives `init`.
pub(super) fn fold<A>(
    root: &Handle,
    scope: &Scope,
    init: A,
    step: impl FnMut(A, Entry) -> A,
) -> Result<A, RepoError> {
    Walk::start(root, scope).map(|walk| walk.fold(init, step))
}

fn failure(path: &str, source: std::io::Error) -> RepoError {
    RepoError::Io {
        operation: "listing",
        path: path.to_owned(),
        source,
    }
}

/// A folder that is open and listed: the names in it still to be looked at, one at a time.
struct Open {
    handle: Handle,
    segments: Vec<OsString>,
    origin: Origin,
    names: IntoIter<(OsString, Option<EntryKind>)>,
}

impl Open {
    /// Lists the folder at `segments` (the repository root when there are none).
    fn list(handle: Handle, segments: Vec<OsString>, origin: Origin) -> Result<Self, Fault> {
        let names = list_folder(&handle)?
            .map(|listed| listed.map(|listed| (listed.name().to_owned(), listed.kind())))
            .filter(|listed| {
                listed.as_ref().map_or(true, |(name, _)| {
                    !matches!(os_str_bytes(name).as_ref(), b"." | b"..")
                })
            })
            .collect::<Result<Vec<_>, Fault>>()?;
        Ok(Self {
            handle,
            segments,
            origin,
            names: names.into_iter(),
        })
    }
}

/// The walk, as an iterator of the entries the check reads. It reads one entry at a time, so what
/// it holds is the names of the folder it is in, and the paths of the folders still to be listed.
struct Walk<'a> {
    root: &'a Handle,
    scope: &'a Scope,
    open: Option<Open>,
    /// Doc folders still to be listed, each as its segments, the next one last.
    todo: Vec<Vec<OsString>>,
    /// The paths of the doc folders that were listed or are in `todo`, so none is listed twice.
    visited: BTreeSet<Vec<u8>>,
    /// Entries for folders that could not be reached, before the next entry of the walk.
    held: VecDeque<Entry>,
}

impl<'a> Walk<'a> {
    /// A walk that has listed the root. A role that reads nothing gives a walk without entries.
    fn start(root: &'a Handle, scope: &'a Scope) -> Result<Self, RepoError> {
        let mut visited = BTreeSet::new();
        let top = scope
            .reads()
            .then(|| {
                duplicate(root)
                    .map_err(|source| failure("the repository root", source))
                    .and_then(|top| {
                        Open::list(top, Vec::new(), Origin::Root)
                            .map_err(|fault| failure("the repository root", fault.into()))
                    })
            })
            .transpose()?;
        let todo = if top.is_some() {
            scope
                .folders()
                .iter()
                .rev()
                .filter_map(|folder| segments_to_read(folder, scope))
                .filter(|segments| visited.insert(joined(segments)))
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            root,
            scope,
            open: top,
            todo,
            visited,
            held: VecDeque::new(),
        })
    }

    /// The entry for `name` in the open folder, and the folder to list later when it is a doc
    /// folder that is not left out and not listed yet. `None` when the name is gone.
    fn look_at(&mut self, name: &OsStr, kind: Option<EntryKind>) -> Option<Entry> {
        let open = self.open.as_ref()?;
        let segments = [open.segments.as_slice(), &[name.to_owned()]].concat();
        let path = joined(&segments);
        let text = shown(&path);
        let what = observe(&open.handle, name, kind, &text, self.scope)?;
        let listable =
            open.origin == Origin::DocFolder && what == What::Folder && !self.scope.excludes(&text);
        let origin = open.origin;
        if listable && self.visited.insert(path) {
            self.todo.push(segments);
        }
        Some(Entry::new(text, origin, what))
    }

    /// Opens the doc folder at `segments` from the root. A segment that is a link, or cannot be
    /// opened, is held as an entry for the path up to it, and the folder is not listed.
    fn enter(&mut self, segments: &[OsString]) {
        match descend(self.root, segments) {
            Ok(handle) => match Open::list(handle, segments.to_vec(), Origin::DocFolder) {
                Ok(open) => self.open = Some(open),
                Err(_) => self.held.push_back(Entry::new(
                    shown(&joined(segments)),
                    Origin::DocFolder,
                    What::Unreadable,
                )),
            },
            Err(Stop::Link(at)) => self.hold(segments, at, What::Link),
            Err(Stop::Unreadable(at)) => self.hold(segments, at, What::Unreadable),
            Err(Stop::Nothing) => {}
        }
    }

    fn hold(&mut self, segments: &[OsString], at: usize, what: What) {
        let reached = segments.get(..=at).unwrap_or(segments);
        self.held
            .push_back(Entry::new(shown(&joined(reached)), Origin::DocFolder, what));
    }
}

impl Iterator for Walk<'_> {
    type Item = Entry;

    fn next(&mut self) -> Option<Entry> {
        loop {
            if let Some(entry) = self.held.pop_front() {
                return Some(entry);
            }
            match self.open.as_mut().map(|open| open.names.next()) {
                Some(Some((name, kind))) => {
                    if let Some(entry) = self.look_at(&name, kind) {
                        return Some(entry);
                    }
                }
                Some(None) => self.open = None,
                None => {
                    let segments = self.todo.pop()?;
                    self.enter(&segments);
                }
            }
        }
    }
}

/// Why a doc folder could not be opened: the segment (by position) that is a link or could not be
/// opened, or a folder that is gone, not a folder, or no longer a folder.
enum Stop {
    Link(usize),
    Unreadable(usize),
    Nothing,
}

/// Opens the folder at `segments` one segment at a time from the root, without following a link.
/// Only the folder reached so far is open.
fn descend(root: &Handle, segments: &[OsString]) -> Result<Handle, Stop> {
    segments.iter().enumerate().try_fold(
        duplicate(root).map_err(|_unreadable| Stop::Unreadable(0))?,
        |handle, (at, segment)| match step_into(&handle, segment) {
            Ok(Below::Folder(next)) => Ok(next),
            Ok(Below::Stop(Observed::Link)) => Err(Stop::Link(at)),
            Ok(Below::Stop(
                Observed::Absent
                | Observed::NotRegular
                | Observed::Regular { .. }
                | Observed::TooLarge,
            )) => Err(Stop::Nothing),
            Err(_) => Err(Stop::Unreadable(at)),
        },
    )
}

/// The segments of a doc folder of the manifest, unless it or a folder above it is left out.
fn segments_to_read(folder: &DocsPath, scope: &Scope) -> Option<Vec<OsString>> {
    let segments: Vec<&str> = folder.as_str().split('/').collect();
    let left_out = (1..=segments.len()).any(|length| {
        segments
            .get(..length)
            .is_some_and(|prefix| scope.excludes(&prefix.join("/")))
    });
    (!left_out).then(|| segments.into_iter().map(OsString::from).collect())
}

/// What the entry `name` of `directory` is, and what of it the check reads. `None` when it is gone.
fn observe(
    directory: &Handle,
    name: &OsStr,
    listed: Option<EntryKind>,
    path: &str,
    scope: &Scope,
) -> Option<What> {
    let kind = listed.map_or_else(
        || child_status(directory, name).map(|status| status.kind()),
        Ok,
    );
    match kind {
        Err(fault) => (fault.kind() != FaultKind::Missing).then_some(What::Unreadable),
        Ok(EntryKind::Folder) => Some(What::Folder),
        Ok(EntryKind::Link) => Some(What::Link),
        Ok(EntryKind::Other) => Some(What::Other),
        Ok(EntryKind::RegularFile) => regular(directory, name, scope.wants(path)),
    }
}

/// A regular file as listed: opened without following a link, checked on the handle, and read as
/// much as `wanted` says.
fn regular(directory: &Handle, name: &OsStr, wanted: Wanted) -> Option<What> {
    if wanted == Wanted::Nothing {
        return Some(What::File(Contents::NotRead));
    }
    match open_child_file(directory, name, Wait::Never) {
        Err(fault) => match fault.kind() {
            FaultKind::Missing => None,
            FaultKind::Link => Some(What::Link),
            FaultKind::NoSuchDevice => Some(What::Other),
            FaultKind::NotAFolder
            | FaultKind::Exists
            | FaultKind::NotEmpty
            | FaultKind::IsAFolder
            | FaultKind::Unsupported
            | FaultKind::Other => Some(What::Unreadable),
        },
        Ok(handle) => Some(match require_regular(&handle) {
            Ok(_) => contents(handle, wanted),
            Err(ReadError::NotRegular) => What::Other,
            Err(ReadError::Missing | ReadError::TooLarge | ReadError::Io(_)) => What::Unreadable,
        }),
    }
}

fn contents(handle: Handle, wanted: Wanted) -> What {
    match wanted {
        Wanted::Nothing => What::File(Contents::NotRead),
        Wanted::Text => match read_at_most(into_file(handle), DOC_LIMIT) {
            Ok(bytes) => What::File(Contents::Doc(match String::from_utf8(bytes) {
                Ok(text) => DocText::Text(text),
                Err(_) => DocText::NotUtf8,
            })),
            Err(ReadError::TooLarge) => What::File(Contents::Doc(DocText::TooLarge)),
            Err(ReadError::Missing | ReadError::NotRegular | ReadError::Io(_)) => What::Unreadable,
        },
        Wanted::Head => {
            let mut head = Vec::new();
            match into_file(handle).take(HEAD_LIMIT).read_to_end(&mut head) {
                Ok(_) => What::File(Contents::Head(head)),
                Err(_) => What::Unreadable,
            }
        }
    }
}

/// The segments joined with `/`.
fn joined(segments: &[OsString]) -> Vec<u8> {
    segments
        .iter()
        .map(|segment| os_str_bytes(segment).into_owned())
        .collect::<Vec<_>>()
        .join(&b'/')
}

/// The path as the rules read it: a name that is not Unicode with replacement characters.
fn shown(path: &[u8]) -> String {
    String::from_utf8_lossy(path).into_owned()
}
