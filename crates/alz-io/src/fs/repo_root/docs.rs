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
//! The walk holds at most three open folders, however deep the tree is: the folder it lists, the
//! folder above it, and the one it was in before, which is the folder above the next one when the
//! next one is a sibling or a child. A folder still to be listed is a node with its own name and
//! a share of its parent's node, so siblings share their parents and what is remembered grows with
//! the number of folders, not with the number of folders times their depth. A folder whose parent
//! is not open is reached again from the root, one segment at a time, with `O_NOFOLLOW` on each; a
//! folder whose parent is open costs one `openat`.

use std::collections::{BTreeSet, VecDeque};
use std::ffi::{OsStr, OsString};
use std::io::Read;
use std::rc::Rc;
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

/// A doc folder, by its own name and a share of the node of the folder above it (none for a folder
/// directly in the root). Siblings share one parent, so a tree of any depth costs a node a folder.
struct Node {
    name: OsString,
    /// Whether the walk itself listed it as a folder, so that finding it gone, or something else,
    /// when it comes to open it is a change that is reported. A folder of `docs.folders` was not
    /// listed by the walk, and one that is missing or no folder is no finding (§9.5).
    listed: bool,
    parent: Option<Rc<Node>>,
}

impl Drop for Node {
    /// Frees a long chain of parents without recursion.
    fn drop(&mut self) {
        let mut next = self.parent.take();
        while let Some(parent) = next {
            next = Rc::try_unwrap(parent)
                .ok()
                .and_then(|mut node| node.parent.take());
        }
    }
}

/// The nodes from the first folder below the root down to `at`, which is none for the root.
fn ancestry(at: Option<&Rc<Node>>) -> Vec<Rc<Node>> {
    let mut chain: Vec<Rc<Node>> =
        std::iter::successors(at.cloned(), |node| node.parent.clone()).collect();
    chain.reverse();
    chain
}

/// The path of the folder `at`, with `/` between names; empty for the root.
fn path_of(at: Option<&Rc<Node>>) -> Vec<u8> {
    ancestry(at)
        .iter()
        .map(|node| os_str_bytes(&node.name).into_owned())
        .collect::<Vec<_>>()
        .join(&b'/')
}

fn same_folder(a: Option<&Rc<Node>>, b: Option<&Rc<Node>>) -> bool {
    match (a, b) {
        (None, None) => true,
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// An open folder and the node it is.
struct Anchor {
    at: Option<Rc<Node>>,
    handle: Handle,
}

/// A folder that is open and listed: the names in it still to be looked at, one at a time.
struct Open {
    anchor: Anchor,
    /// The path of the folder; empty for the root.
    prefix: Vec<u8>,
    origin: Origin,
    names: IntoIter<(OsString, Option<EntryKind>)>,
}

impl Open {
    /// Lists the folder `handle`, which is `at`.
    fn list(handle: Handle, at: Option<Rc<Node>>, origin: Origin) -> Result<Self, Fault> {
        let names = list_folder(&handle)?
            .map(|listed| listed.map(|listed| (listed.name().to_owned(), listed.kind())))
            .filter(|listed| {
                listed
                    .as_ref()
                    .is_ok_and(|(name, _)| !matches!(os_str_bytes(name).as_ref(), b"." | b".."))
                    || listed.is_err()
            })
            .collect::<Result<Vec<_>, Fault>>()?;
        Ok(Self {
            prefix: path_of(at.as_ref()),
            anchor: Anchor { at, handle },
            origin,
            names: names.into_iter(),
        })
    }
}

/// Why a doc folder could not be opened: the folder that is a link or could not be opened, or one
/// that is gone, or is no folder where nothing was promised.
enum Stop {
    Link(Rc<Node>),
    Unreadable(Rc<Node>),
    Nothing,
}

/// Whether a segment is one plain name: not empty, not `.` or `..`, no `/` and no NUL.
fn is_plain(name: &OsStr) -> bool {
    let bytes = os_str_bytes(name);
    !bytes.is_empty()
        && !matches!(bytes.as_ref(), b"." | b"..")
        && !bytes.iter().any(|byte| matches!(byte, b'/' | 0))
}

/// Opens the folder `node` in `parent`, without following a link. A link is DOC901. A folder the
/// walk listed that cannot be opened, or opens as no folder, is DOC904; one that is gone is the
/// walk's race with whoever deleted it, and no finding.
fn open_child(parent: &Handle, node: &Rc<Node>) -> Result<Handle, Stop> {
    if !is_plain(&node.name) {
        return Err(Stop::Nothing);
    }
    match step_into(parent, node.name.as_os_str()) {
        Ok(Below::Folder(handle)) => Ok(handle),
        Ok(Below::Stop(Observed::Link)) => Err(Stop::Link(Rc::clone(node))),
        Ok(Below::Stop(Observed::Absent)) => Err(Stop::Nothing),
        Ok(Below::Stop(Observed::NotRegular | Observed::Regular { .. } | Observed::TooLarge)) => {
            if node.listed {
                Err(Stop::Unreadable(Rc::clone(node)))
            } else {
                Err(Stop::Nothing)
            }
        }
        Err(_) => Err(Stop::Unreadable(Rc::clone(node))),
    }
}

/// Opens the folder `at` from the root, one segment at a time. Only the folder reached so far is
/// open. `entering` is the folder that was to be opened, for the failure of the root itself.
fn reopen(root: &Handle, at: Option<&Rc<Node>>, entering: &Rc<Node>) -> Result<Anchor, Stop> {
    ancestry(at)
        .iter()
        .try_fold(
            duplicate(root).map_err(|_unreadable| Stop::Unreadable(Rc::clone(entering)))?,
            |handle, node| open_child(&handle, node),
        )
        .map(|handle| Anchor {
            at: at.cloned(),
            handle,
        })
}

/// The walk, as an iterator of the entries the check reads. It reads one entry at a time, so what
/// it holds is the names of the folder it is in and the nodes of the folders still to be listed.
struct Walk<'a> {
    root: &'a Handle,
    scope: &'a Scope,
    open: Option<Open>,
    /// The folder above the one being listed, kept open, so a sibling opens with one `openat`.
    above: Option<Anchor>,
    /// The folder listed before, kept open: the folder above the next one when it is a child.
    last: Option<Anchor>,
    /// Doc folders still to be listed, the next one last.
    todo: Vec<Rc<Node>>,
    /// The paths of the folders of `docs.folders`, each listed as its own start, so it is not
    /// queued again when the folder above it lists it. A tree reached without following a link
    /// has one parent a folder, so no other folder can be listed twice.
    starts: BTreeSet<Vec<u8>>,
    /// Entries for folders that could not be reached, before the next entry of the walk.
    held: VecDeque<Entry>,
}

impl<'a> Walk<'a> {
    /// A walk that has listed the root. A role that reads nothing gives a walk without entries.
    fn start(root: &'a Handle, scope: &'a Scope) -> Result<Self, RepoError> {
        let top = scope
            .reads()
            .then(|| {
                duplicate(root)
                    .map_err(|source| failure("the repository root", source))
                    .and_then(|top| {
                        Open::list(top, None, Origin::Root)
                            .map_err(|fault| failure("the repository root", fault.into()))
                    })
            })
            .transpose()?;
        let starts: Vec<(Rc<Node>, Vec<u8>)> = if top.is_some() {
            scope
                .folders()
                .iter()
                .filter_map(|folder| start_of(folder, scope))
                .collect()
        } else {
            Vec::new()
        };
        Ok(Self {
            root,
            scope,
            open: top,
            above: None,
            last: None,
            starts: starts.iter().map(|(_, path)| path.clone()).collect(),
            todo: starts.into_iter().rev().map(|(node, _)| node).collect(),
            held: VecDeque::new(),
        })
    }

    /// The entry for `name` in the open folder, and the folder to list later when it is a doc
    /// folder that is not left out and not a start of its own. `None` when the name is gone.
    fn look_at(&mut self, name: &OsStr, kind: Option<EntryKind>) -> Option<Entry> {
        let open = self.open.as_ref()?;
        let path = joined(&open.prefix, name);
        let text = shown(&path);
        let what = observe(&open.anchor.handle, name, kind, &text, self.scope)?;
        let listable = open.origin == Origin::DocFolder
            && what == What::Folder
            && !self.scope.excludes(&text)
            && !self.starts.contains(&path);
        if listable {
            self.todo.push(Rc::new(Node {
                name: name.to_owned(),
                listed: true,
                parent: open.anchor.at.clone(),
            }));
        }
        Some(Entry::new(text, open.origin, what))
    }

    /// The open folder that is `at`: one the walk still holds, or the folder opened again from
    /// the root. The others are closed.
    fn folder_at(&mut self, at: Option<&Rc<Node>>, entering: &Rc<Node>) -> Result<Anchor, Stop> {
        [self.above.take(), self.last.take()]
            .into_iter()
            .flatten()
            .find(|anchor| same_folder(anchor.at.as_ref(), at))
            .map_or_else(|| reopen(self.root, at, entering), Ok)
    }

    /// Opens the doc folder `node` and lists it. A folder that is a link, or cannot be opened, is
    /// held as an entry for the path up to it, and is not listed.
    fn enter(&mut self, node: &Rc<Node>) {
        let opened = self
            .folder_at(node.parent.as_ref(), node)
            .and_then(|above| open_child(&above.handle, node).map(|handle| (above, handle)));
        match opened {
            Ok((above, handle)) => {
                self.above = Some(above);
                match Open::list(handle, Some(Rc::clone(node)), Origin::DocFolder) {
                    Ok(open) => self.open = Some(open),
                    Err(_) => self.hold(node, What::Unreadable),
                }
            }
            Err(Stop::Link(at)) => self.hold(&at, What::Link),
            Err(Stop::Unreadable(at)) => self.hold(&at, What::Unreadable),
            Err(Stop::Nothing) => {}
        }
    }

    fn hold(&mut self, at: &Rc<Node>, what: What) {
        self.held.push_back(Entry::new(
            shown(&path_of(Some(at))),
            Origin::DocFolder,
            what,
        ));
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
                Some(None) => self.last = self.open.take().map(|open| open.anchor),
                None => {
                    let node = self.todo.pop()?;
                    self.enter(&node);
                }
            }
        }
    }
}

/// A doc folder of the manifest as a node and its path, unless it or a folder above it is left
/// out.
fn start_of(folder: &DocsPath, scope: &Scope) -> Option<(Rc<Node>, Vec<u8>)> {
    let segments: Vec<&str> = folder.as_str().split('/').collect();
    let left_out = (1..=segments.len()).any(|length| {
        segments
            .get(..length)
            .is_some_and(|prefix| scope.excludes(&prefix.join("/")))
    });
    (!left_out)
        .then(|| {
            segments.iter().fold(None, |parent, segment| {
                Some(Rc::new(Node {
                    name: OsString::from(segment),
                    listed: false,
                    parent,
                }))
            })
        })
        .flatten()
        .map(|node| (node, folder.as_str().as_bytes().to_vec()))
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

/// `parent` and `name` joined with `/`; `parent` is empty for the repository root.
fn joined(parent: &[u8], name: &OsStr) -> Vec<u8> {
    let separator: &[u8] = if parent.is_empty() { b"" } else { b"/" };
    [parent, separator, os_str_bytes(name).as_ref()].concat()
}

/// The path as the rules read it: a name that is not Unicode with replacement characters.
fn shown(path: &[u8]) -> String {
    String::from_utf8_lossy(path).into_owned()
}

#[cfg(test)]
mod tests;
