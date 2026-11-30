//! The comparison of a repository with `layer.lock` alone (spec §10.4): what `alz check
//! --lock-only` decides, from the lock, the manifest, what is on disk and the hash of each
//! in-repository layer, without reading a layer outside the repository.
//!
//! It is a drift check. The lock is repository content and untrusted, so a lock edited together
//! with the files it lists passes; only a rebuild from the layers shows that the lock matches them.
//! Pure and total: every input gives a [`LockCheck`].

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message, MessagePart, Where};
use crate::layer::LayerName;
use crate::lock::{ContentHash, FileHash, Lock};
use crate::path::SafeRelPath;
use crate::render::gitattributes;
use crate::render::gitignore::{self, Generated};
use crate::render::territory::Territory;
use crate::render::tree::{FileTree, OutputPath};
use crate::render::write_plan::{
    Collision, Disk, Observed, covered, gitattributes_path, gitignore_path, is_reserved, refusal,
    synced_text,
};
use crate::stack::{Manifest, Source, StackEntry};
use crate::untrusted_text::Stripped;

/// One way the repository differs from the lock, or the lock from what it must be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockFinding {
    /// A listed file is not there.
    Missing(SafeRelPath),
    /// A listed file holds other bytes than the lock records.
    Differs(SafeRelPath),
    /// A file in a managed folder that the lock does not list and no protected path covers.
    Unlisted(SafeRelPath),
    /// A listed path that is a link, a folder or too large, or an ignore file that cannot be read.
    Collision(Collision),
    /// An `AGENTS.override.md`, which hides the generated `AGENTS.md` from Codex.
    Shadowing(Stripped),
    /// The `.gitattributes` block is not the one the lock's files make.
    GitattributesOutOfDate,
    /// The lock lists a path a build never lists.
    NeverGenerated(SafeRelPath),
    /// The lock's layers are not the stack of `layer.yaml`.
    StackMismatch,
    /// An in-repository layer has another content hash than the lock records.
    LayerChanged(LayerName),
    /// The lock's bytes are not the text alz writes for its values.
    NotCanonical,
}

impl LockFinding {
    /// The error `check` (or `collision`) that reports the finding, as §10.4 words it.
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        let at = |path: &str| Where::repository_file(Stripped::from_untrusted(path));
        let check =
            |path: &str, message: Message| Diagnostic::error(Code::Check, Some(at(path)), message);
        let lock = |message: Message| check("layer.lock", message);
        match self {
            Self::Missing(path) => check(path.as_str(), Message::new("missing")),
            Self::Differs(path) => check(path.as_str(), Message::new("differs from layer.lock")),
            Self::Unlisted(path) => {
                check(path.as_str(), Message::new("is not listed in layer.lock"))
            }
            Self::Collision(found) => Diagnostic::error(
                Code::Collision,
                Some(at(found.path().as_str())),
                Message::new(Stripped::from_untrusted(&found.reason().to_string())),
            ),
            Self::Shadowing(path) => Diagnostic::error(
                Code::Collision,
                Some(Where::repository_file(path.clone())),
                Message::new(
                    "AGENTS.override.md silently shadows the generated AGENTS.md; remove it",
                ),
            ),
            Self::GitattributesOutOfDate => check(
                gitattributes_path().as_str(),
                Message::new("the agent-layerz block is missing or out of date"),
            ),
            Self::NeverGenerated(path) => lock(
                Message::new("lists ")
                    .then(Stripped::from_untrusted(path.as_str()))
                    .then(", which a build never generates"),
            ),
            Self::StackMismatch => lock(Message::new(
                "out of date: its layers are not the stack of layer.yaml",
            )),
            Self::LayerChanged(name) => lock(
                Message::new("out of date: layer '")
                    .then(MessagePart::printable(name))
                    .then("' changed since the lock was written"),
            ),
            Self::NotCanonical => lock(Message::new("out of date: it is not the text alz writes")),
        }
    }
}

/// What the comparison found, in the order of §10.4 "Output", and how many files the lock lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockCheck {
    findings: Vec<LockFinding>,
    files: usize,
}

impl LockCheck {
    /// The findings; none means the repository matches the lock.
    #[must_use]
    pub fn findings(&self) -> &[LockFinding] {
        &self.findings
    }

    /// How many files the lock lists.
    #[must_use]
    pub const fn files(&self) -> usize {
        self.files
    }

    /// Whether nothing differs.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.findings.is_empty()
    }

    /// The findings as errors, in order.
    #[must_use]
    pub fn diagnostics(&self) -> Diagnostics {
        self.findings
            .iter()
            .map(LockFinding::diagnostic)
            .fold(Diagnostics::new(), Diagnostics::with)
    }
}

/// Everything the comparison reads, all of it already observed.
#[derive(Debug, Clone, Copy)]
pub struct Evidence<'a> {
    /// The lock, parsed and validated.
    pub lock: &'a Lock,
    /// The bytes the lock was parsed from.
    pub lock_bytes: &'a [u8],
    /// `layer.yaml`.
    pub manifest: &'a Manifest,
    /// The territory of the manifest, as a build sees it.
    pub territory: &'a Territory,
    /// The files observed for [`paths_to_observe`], the managed folders, the lock and the ignore
    /// files.
    pub disk: &'a Disk,
    /// Each unpinned `path:` layer inside the repository, with the content hash of its working
    /// tree.
    pub repo_layers: &'a [(Source, ContentHash)],
    /// The `AGENTS.override.md` files found in the repository.
    pub shadowing: &'a [Stripped],
}

/// The error `check` at `layer.yaml` for `options.commit_generated: false`, which leaves nothing
/// committed to compare; `None` otherwise. It is decided before anything is read.
#[must_use]
pub fn refuse_uncommitted(manifest: &Manifest) -> Option<Diagnostic> {
    (!manifest.options().commit_generated()).then(|| {
        Diagnostic::error(
            Code::Check,
            Some(Where::repository_file(Stripped::from_untrusted(
                "layer.yaml",
            ))),
            Message::new(
                "--lock-only compares committed output, and options.commit_generated is false; run alz check",
            ),
        )
    })
}

/// Whether a build never lists `path`: a protected path, `layer.yaml`, a file of an
/// in-repository layer, `layer.lock`, `.gitignore` or `.gitattributes`.
fn never_listed(path: &SafeRelPath, territory: &Territory) -> bool {
    covered(territory.protected(), path) || is_reserved(path, territory.inputs())
}

/// The paths of the lock that must be read: its files without the ones a build never lists, so a
/// protected file or an input is never opened.
#[must_use]
pub fn paths_to_observe(lock: &Lock, territory: &Territory) -> Vec<SafeRelPath> {
    lock.files
        .keys()
        .filter(|path| !never_listed(path, territory))
        .cloned()
        .collect()
}

/// Compares the repository with the lock (§10.4).
#[must_use]
pub fn check_against_lock(evidence: &Evidence<'_>) -> LockCheck {
    let Evidence {
        lock,
        lock_bytes,
        manifest,
        territory,
        disk,
        repo_layers,
        shadowing,
    } = *evidence;
    let listed: Vec<(&SafeRelPath, &FileHash)> = lock
        .files
        .iter()
        .filter(|(path, _)| !never_listed(path, territory))
        .collect();
    let named = named_findings(lock, &listed, territory, disk);
    let generated: Vec<OutputPath> = listed
        .iter()
        .filter_map(|(path, _)| OutputPath::try_from((*path).clone()).ok())
        .collect();
    let (gitattributes, attributes_collision) = gitattributes_findings(&generated, territory, disk);
    let (ignore_collision, never) = (
        ignore_collision(disk),
        lock.files
            .keys()
            .filter(|path| never_listed(path, territory))
            .cloned()
            .map(LockFinding::NeverGenerated),
    );
    let mut collisions: Vec<Collision> = listed
        .iter()
        .filter_map(|(path, _)| refusal(path, disk.get(path)))
        .chain(attributes_collision)
        .chain(ignore_collision)
        .collect();
    collisions.sort_by(|left, right| left.path().cmp(right.path()));
    let findings = named
        .into_iter()
        .chain(collisions.into_iter().map(LockFinding::Collision))
        .chain(shadowing.iter().cloned().map(LockFinding::Shadowing))
        .chain(gitattributes)
        .chain(never)
        .chain(stack_findings(lock, manifest, repo_layers))
        .chain((lock.emit().as_bytes() != lock_bytes).then_some(LockFinding::NotCanonical))
        .collect();
    LockCheck {
        findings,
        files: lock.files.len(),
    }
}

/// The missing, differing and unlisted paths, in name order.
fn named_findings(
    lock: &Lock,
    listed: &[(&SafeRelPath, &FileHash)],
    territory: &Territory,
    disk: &Disk,
) -> Vec<LockFinding> {
    let drifted = listed.iter().filter_map(|(path, hash)| {
        let finding = match disk.get(path) {
            Observed::Absent => Some(LockFinding::Missing((*path).clone())),
            Observed::Regular { bytes, .. } if FileHash::of(bytes) != **hash => {
                Some(LockFinding::Differs((*path).clone()))
            }
            Observed::Regular { .. }
            | Observed::Link
            | Observed::NotRegular
            | Observed::TooLarge => None,
        };
        finding.map(|finding| ((*path).clone(), finding))
    });
    let unlisted = disk
        .managed()
        .filter(|path| !lock.files.contains_key(*path) && !never_listed(path, territory))
        .map(|path| (path.clone(), LockFinding::Unlisted(path.clone())));
    let mut found: Vec<(SafeRelPath, LockFinding)> = drifted.chain(unlisted).collect();
    found.sort_by(|left, right| left.0.cmp(&right.0));
    found.into_iter().map(|(_, finding)| finding).collect()
}

/// Whether the `.gitattributes` block is the one `generated` makes, and the collision when the
/// file cannot be read as text or its markers do not make one block. A `.gitattributes` that a
/// protected path covers is left alone.
fn gitattributes_findings(
    generated: &[OutputPath],
    territory: &Territory,
    disk: &Disk,
) -> (Option<LockFinding>, Option<Collision>) {
    if covered(territory.protected(), gitattributes_path()) {
        (None, None)
    } else {
        let (changed, collision) = synced_text(gitattributes_path(), disk, |current| {
            gitattributes::synced_paths(current, generated.iter(), territory.inputs().folders())
        });
        (
            changed.map(|_| LockFinding::GitattributesOutOfDate),
            collision,
        )
    }
}

/// The collision of `.gitignore` when its markers do not make one block or it is not text.
fn ignore_collision(disk: &Disk) -> Option<Collision> {
    synced_text(gitignore_path(), disk, |current| {
        gitignore::synced(current, &FileTree::new(), Generated::Committed)
    })
    .1
}

/// The stack and the in-repository layers against the lock's layers.
fn stack_findings(
    lock: &Lock,
    manifest: &Manifest,
    repo_layers: &[(Source, ContentHash)],
) -> Vec<LockFinding> {
    let declared: Vec<&Source> = manifest.stack().iter().map(StackEntry::source).collect();
    let same_stack = declared.len() == lock.layers.len()
        && declared
            .iter()
            .zip(&lock.layers)
            .all(|(source, locked)| **source == locked.source);
    let changed = repo_layers.iter().flat_map(|(source, hash)| {
        lock.layers
            .iter()
            .filter(move |locked| locked.source == *source && locked.content_hash != *hash)
            .map(|locked| LockFinding::LayerChanged(locked.name.clone()))
    });
    (!same_stack)
        .then_some(LockFinding::StackMismatch)
        .into_iter()
        .chain(changed)
        .collect()
}

#[cfg(test)]
mod tests;
