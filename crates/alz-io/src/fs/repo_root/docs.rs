//! Reading the repository for the documentation check (spec §9.5 "What the check reads", "Read
//! limits"). Nothing is written.
//!
//! The walk starts at the repository root handle and goes folder by folder: every folder and every
//! file is opened relative to the handle of the folder above it, with `O_NOFOLLOW` and
//! `O_NONBLOCK`, so a link is reported (DOC901) and never followed, and a pipe or a device cannot
//! hold the open. What was opened is checked with `fstat` on that handle. A doc is read up to
//! 1 MiB, any other file for at most its first 16 bytes, and `alz-core` is told what it found,
//! entry by entry, so no more than one doc is in memory at a time.

use std::collections::BTreeSet;
use std::ffi::{OsStr, OsString};
use std::io::{self, Read};
use std::rc::Rc;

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

/// A folder that is still to be listed, and the open folder above it.
struct Todo {
    parent: Rc<Handle>,
    name: OsString,
    path: Vec<u8>,
}

/// Folds `step` over every entry the check reads: the entries of the root, then those of each doc
/// folder at any depth. A role that reads nothing gives `init`.
pub(super) fn fold<A>(
    root: &Handle,
    scope: &Scope,
    init: A,
    mut step: impl FnMut(A, Entry) -> A,
) -> Result<A, RepoError> {
    let mut state = Some(init);
    walk(root, scope, &mut |entry| {
        state = state.take().map(|acc| step(acc, entry));
    })?;
    state.ok_or_else(|| {
        failure(
            "the repository root",
            io::Error::other("the fold lost its state"),
        )
    })
}

fn failure(path: &str, source: io::Error) -> RepoError {
    RepoError::Io {
        operation: "listing",
        path: path.to_owned(),
        source,
    }
}

fn walk(root: &Handle, scope: &Scope, each: &mut dyn FnMut(Entry)) -> Result<(), RepoError> {
    if !scope.reads() {
        return Ok(());
    }
    let top = duplicate(root).map_err(|source| failure("the repository root", source))?;
    list_entries(&top, &[], Origin::Root, scope, each, &mut |_, _| {})
        .map_err(|fault| failure("the repository root", fault.into()))?;
    let mut visited: BTreeSet<Vec<u8>> = BTreeSet::new();
    let mut reported: BTreeSet<Vec<u8>> = BTreeSet::new();
    for folder in scope.folders() {
        if let Some((handle, path)) = reach(root, folder, scope, &mut reported, each)?
            && visited.insert(path.clone())
        {
            explore(handle, &path, scope, &mut visited, each);
        }
    }
    Ok(())
}

/// Opens the doc folder one segment at a time. A segment that is a link is reported and stops the
/// walk, as does one that is missing or not a folder; a folder that is left out is not entered.
fn reach(
    root: &Handle,
    folder: &DocsPath,
    scope: &Scope,
    reported: &mut BTreeSet<Vec<u8>>,
    each: &mut dyn FnMut(Entry),
) -> Result<Option<(Handle, Vec<u8>)>, RepoError> {
    let mut handle = duplicate(root).map_err(|source| failure("the repository root", source))?;
    let mut path: Vec<u8> = Vec::new();
    for segment in folder.as_str().split('/') {
        path = joined(&path, OsStr::new(segment));
        let text = shown(&path);
        if scope.excludes(&text) {
            return Ok(None);
        }
        // An entry of the root is listed with the root, and a path is reported once.
        let mut report = |what: What| {
            if text.contains('/') && reported.insert(path.clone()) {
                each(Entry::new(text.clone(), Origin::DocFolder, what));
            }
        };
        match step_into(&handle, segment) {
            Ok(Below::Folder(next)) => handle = next,
            Ok(Below::Stop(Observed::Link)) => {
                report(What::Link);
                return Ok(None);
            }
            Ok(Below::Stop(
                Observed::Absent
                | Observed::NotRegular
                | Observed::Regular { .. }
                | Observed::TooLarge,
            )) => return Ok(None),
            Err(_) => {
                report(What::Unreadable);
                return Ok(None);
            }
        }
    }
    Ok(Some((handle, path)))
}

/// Lists the folder at `path` and every folder below it, from an explicit stack.
fn explore(
    handle: Handle,
    path: &[u8],
    scope: &Scope,
    visited: &mut BTreeSet<Vec<u8>>,
    each: &mut dyn FnMut(Entry),
) {
    let mut todo: Vec<Todo> = Vec::new();
    list_below(&Rc::new(handle), path, scope, visited, each, &mut todo);
    while let Some(Todo { parent, name, path }) = todo.pop() {
        match step_into(&parent, name.as_os_str()) {
            Ok(Below::Folder(handle)) => {
                drop(parent);
                list_below(&Rc::new(handle), &path, scope, visited, each, &mut todo);
            }
            Ok(Below::Stop(Observed::Link)) => {
                each(Entry::new(shown(&path), Origin::DocFolder, What::Link));
            }
            Ok(Below::Stop(
                Observed::Absent
                | Observed::NotRegular
                | Observed::Regular { .. }
                | Observed::TooLarge,
            )) => {}
            Err(_) => each(Entry::new(
                shown(&path),
                Origin::DocFolder,
                What::Unreadable,
            )),
        }
    }
}

/// Lists one folder of a doc folder: its entries go to `each`, and each folder in it that is not
/// left out and not listed yet goes to `todo`.
fn list_below(
    handle: &Rc<Handle>,
    path: &[u8],
    scope: &Scope,
    visited: &mut BTreeSet<Vec<u8>>,
    each: &mut dyn FnMut(Entry),
    todo: &mut Vec<Todo>,
) {
    let mut found: Vec<(OsString, Vec<u8>)> = Vec::new();
    let listed = list_entries(
        handle,
        path,
        Origin::DocFolder,
        scope,
        each,
        &mut |name, below| {
            if visited.insert(below.clone()) {
                found.push((name.to_owned(), below));
            }
        },
    );
    if listed.is_err() {
        each(Entry::new(shown(path), Origin::DocFolder, What::Unreadable));
    }
    todo.extend(found.into_iter().map(|(name, path)| Todo {
        parent: Rc::clone(handle),
        name,
        path,
    }));
}

/// Calls `each` with every entry of `handle`, the folder at `prefix`, and `descend` with the name
/// and path of each folder in it that is not left out.
fn list_entries(
    handle: &Handle,
    prefix: &[u8],
    origin: Origin,
    scope: &Scope,
    each: &mut dyn FnMut(Entry),
    descend: &mut dyn FnMut(&OsStr, Vec<u8>),
) -> Result<(), Fault> {
    for listed in list_folder(handle)? {
        let listed = listed?;
        let name = listed.name();
        if matches!(os_str_bytes(name).as_ref(), b"." | b"..") {
            continue;
        }
        let path = joined(prefix, name);
        let text = shown(&path);
        let Some(what) = observe(handle, name, listed.kind(), &text, scope) else {
            continue;
        };
        if what == What::Folder && !scope.excludes(&text) {
            descend(name, path);
        }
        each(Entry::new(text, origin, what));
    }
    Ok(())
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
