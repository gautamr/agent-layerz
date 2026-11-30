//! Writing a cache entry from a git tree and verifying it (spec §6 "Writing and verifying an
//! entry"): the part that a pinned `path:` layer and a cloned `git:` or `github:` layer share.
//!
//! Every file is written from the tree's own blob (`git cat-file --batch`), checked against its
//! id in Rust, never by a checkout, so no attributes file, filter or line-end setting changes a
//! byte. The callers turn a failure into the diagnostic of their own kind.

use std::collections::BTreeMap;
use std::path::Path;

use alz_core::git::{
    BlobId, EntryDifference, FetchFailureLine, ObjectCheck, ObjectContent, ObjectFormat,
    ObjectKind, TreeListing, verify_entry,
};
use alz_core::layer::{LayerContents, Purpose, ReadLayer, scan_verdict};
use alz_core::lock::ObjectId;
use alz_core::path::SafeRelPath;
use alz_core::{Diagnostic, Stripped};

use crate::fs::{CacheError, Dir, ReadError, TempEntry};
use crate::git::{GitFailure, GitRunner};

/// The most bytes read from one file of an entry that the walk of a layer cannot see.
const SKIPPED_FILE_CAP: usize = 64 * 1024 * 1024;

/// What reading one entry gives: the files and the `.env` files that were listed.
pub(super) type Verified = (LayerContents, Vec<SafeRelPath>);

/// Why the tree could not be read.
#[derive(Debug)]
pub(super) enum TreeFailure {
    /// A git step failed.
    Git(GitFailure),
    /// The repository does not hold a file the tree lists.
    Missing(SafeRelPath),
    /// Git answered with something that is not the tree.
    Wrong(&'static str),
}

impl TreeFailure {
    /// The line that tells why, for the message of the caller's diagnostic.
    pub(super) fn detail(&self) -> Option<Stripped> {
        match self {
            Self::Git(failure) => git_detail(failure),
            Self::Missing(path) => Some(Stripped::from_untrusted(&format!(
                "the repository does not hold the file '{path}'"
            ))),
            Self::Wrong(what) => Some(Stripped::from_untrusted(what)),
        }
    }
}

/// The line git's failure gives, or the failure's own words: a deadline, for one.
pub(super) fn git_detail(failure: &GitFailure) -> Option<Stripped> {
    match failure {
        GitFailure::Exited { stderr, .. } => FetchFailureLine::from_stderr(stderr),
        GitFailure::Spawn(_)
        | GitFailure::Io(_)
        | GitFailure::TimedOut { .. }
        | GitFailure::OutputTooLarge
        | GitFailure::Unreadable(_) => {
            FetchFailureLine::from_stderr(failure.to_string().as_bytes())
        }
    }
    .map(FetchFailureLine::into_stripped)
}

/// Why an entry could not be written.
#[derive(Debug)]
pub(super) enum WriteFailure {
    /// The tree could not be read.
    Tree(TreeFailure),
    /// The cache could not take a file.
    Cache(CacheError),
}

/// Why an entry was not accepted.
pub(super) enum Refusal {
    /// A diagnostic that does not depend on where the entry came from.
    Named(Diagnostic),
    /// The entry differs from its tree.
    Differs,
}

/// The repository holds every blob the tree lists, as a blob, so another repository's tree id
/// never selects an entry whose content this repository lacks.
pub(super) fn require_blobs(
    git: &GitRunner,
    top: &Path,
    listing: &TreeListing,
) -> Result<(), TreeFailure> {
    let checks = git
        .cat_file_batch_check(top, &listing.blob_ids())
        .map_err(TreeFailure::Git)?;
    let held: BTreeMap<ObjectId, bool> = checks
        .iter()
        .map(|check| match check {
            ObjectCheck::Present { id, kind, .. } => (*id, *kind == ObjectKind::Blob),
            ObjectCheck::Missing { id } => (*id, false),
        })
        .collect();
    listing
        .files()
        .find(|(_, file)| !held.get(&file.blob).copied().unwrap_or(false))
        .map_or(Ok(()), |(path, _)| Err(TreeFailure::Missing(path.clone())))
}

/// Writes every file of `listing` into `temp` from the tree's own blobs, each checked against
/// its id.
pub(super) fn write_tree(
    git: &GitRunner,
    top: &Path,
    temp: &TempEntry<'_>,
    listing: &TreeListing,
    format: ObjectFormat,
) -> Result<(), WriteFailure> {
    let ids = listing.blob_ids();
    let contents = git
        .cat_file_batch(top, &ids)
        .map_err(|failure| WriteFailure::Tree(TreeFailure::Git(failure)))?;
    let blobs = blobs(listing, format, ids.len(), contents).map_err(WriteFailure::Tree)?;
    for (path, file) in listing.files() {
        let bytes = blobs
            .get(&file.blob)
            .ok_or_else(|| WriteFailure::Tree(TreeFailure::Missing(path.clone())))?;
        temp.write_file(path, bytes, file.executable)
            .map_err(WriteFailure::Cache)?;
    }
    Ok(())
}

/// The content of each blob by id, once each has been checked to hash to its id.
fn blobs(
    listing: &TreeListing,
    format: ObjectFormat,
    asked: usize,
    contents: Vec<ObjectContent>,
) -> Result<BTreeMap<ObjectId, Vec<u8>>, TreeFailure> {
    if contents.len() != asked {
        return Err(TreeFailure::Wrong(
            "git answered for another number of blobs",
        ));
    }
    contents
        .into_iter()
        .map(|content| match content {
            ObjectContent::Present {
                id,
                kind: ObjectKind::Blob,
                bytes,
            } if BlobId::of(format, &bytes).id() == id => Ok((id, bytes)),
            ObjectContent::Present { .. } => {
                Err(TreeFailure::Wrong("a blob does not match its id"))
            }
            ObjectContent::Missing { id } => Err(listing
                .files()
                .find(|(_, file)| file.blob == id)
                .map_or(TreeFailure::Wrong("a blob is missing"), |(path, _)| {
                    TreeFailure::Missing(path.clone())
                })),
        })
        .collect()
}

/// Reads an entry and compares it with the tree (spec §6): the walk with each file's blob id, the
/// files the walk cannot see read by their path, then the check of `alz-core`. The names are
/// judged first, as in every layer (§5.3 "File names"); `unreadable` is the diagnostic for a file
/// of the entry that cannot be read.
pub(super) fn verified(
    dir: &Dir,
    listing: &TreeListing,
    format: ObjectFormat,
    source: &Stripped,
    unreadable: impl Fn() -> Diagnostic,
) -> Result<Verified, Refusal> {
    let scan = dir.scan_against_tree(Purpose::Build, format);
    let read: ReadLayer = scan_verdict(Purpose::Build, scan.clone()).map_err(|refusal| {
        refusal
            .file_name_diagnostic(source.clone())
            .map_or(Refusal::Differs, Refusal::Named)
    })?;
    // A skipped name that cannot be read as a regular file is absent from the entry, which
    // `verify_entry` reports as a difference; a read that failed for any other reason says
    // nothing about the entry and is a failed read, never a difference.
    let skipped: BTreeMap<SafeRelPath, ObjectId> = listing
        .skipped()
        .map(|(path, _)| match dir.read_file(path, SKIPPED_FILE_CAP) {
            Ok(bytes) => Ok(Some((path.clone(), BlobId::of(format, &bytes).id()))),
            Err(ReadError::Missing | ReadError::NotRegular | ReadError::TooLarge) => Ok(None),
            Err(ReadError::Io(_)) => Err(Refusal::Named(unreadable())),
        })
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .flatten()
        .collect();
    verify_entry(listing, &scan, &skipped)
        .map_err(|_difference: EntryDifference| Refusal::Differs)?;
    Ok(read.into_parts())
}
