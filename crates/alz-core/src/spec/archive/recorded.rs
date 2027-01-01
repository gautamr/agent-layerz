//! What step 1 of archive reads, kept (spec §9.6 "Archive" 1): the bytes of the files archive may
//! write and of the change's files, and every listing. Later steps and the write check of
//! `alz-io` work on those bytes, so a file that changes after it was read cannot put a line of the
//! merge in the wrong place.
//!
//! Only files that archive may write are kept: the `spec.md` and `architecture.md` of the contexts
//! that the change's ids name, the files of the change's folder and the README. Which contexts the
//! change names is known only after the README and the change's own files are read, so those are
//! read first and served to the walk from memory, each file read through the port once.

use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;

use crate::path::SafeRelPath;
use crate::spec::archive::plan::ChangeFileName;
use crate::spec::delta_file::read_deltas;
use crate::spec::design_file::read_design;
use crate::spec::lines::{Bounded, lines, scan};
use crate::spec::names::{ContextName, KebabName};
use crate::spec::readme::{Contexts, read as read_readme};
use crate::spec::source::{Contents, Listing, Presence, SourceFailure, SpecSource};

const README: &str = "specs/README.md";

/// Counts what `Recorded` is asked, so that a test can bound it: a kept file read again for each
/// block would not reach the port, and would show here. It counts nothing outside the tests.
pub(in crate::spec) mod tally {
    #[cfg(test)]
    use std::cell::Cell;

    #[cfg(test)]
    thread_local! {
        static ASKED: Cell<usize> = const { Cell::new(0) };
    }

    #[cfg(test)]
    pub(super) fn asked() {
        ASKED.with(|count| count.set(count.get().saturating_add(1)));
    }

    #[cfg(not(test))]
    pub(super) const fn asked() {}

    /// The questions since the last call on this thread, and the count starts again.
    #[cfg(test)]
    pub(in crate::spec) fn take() -> usize {
        ASKED.with(Cell::take)
    }
}

/// A [`SpecSource`] that remembers what it gave.
pub(super) struct Recorded<'s, S> {
    inner: &'s mut S,
    change: KebabName,
    contexts: BTreeSet<ContextName>,
    files: BTreeMap<String, Contents>,
    listings: BTreeMap<String, Listing>,
}

pub(super) fn safe(path: &str) -> Result<SafeRelPath, SourceFailure> {
    SafeRelPath::try_from(path).map_err(|_invalid| SourceFailure {
        path: path.to_owned(),
        kind: ErrorKind::InvalidInput,
    })
}

impl<'s, S: SpecSource> Recorded<'s, S> {
    /// Reads the README and the files of `change`, and works out which contexts the change names.
    pub(super) fn open(inner: &'s mut S, change: &KebabName) -> Result<Self, SourceFailure> {
        let folder = format!("specs/changes/{change}");
        let mut files = BTreeMap::new();
        for path in [
            README.to_owned(),
            format!("{folder}/deltas.md"),
            format!("{folder}/design.md"),
        ] {
            let contents = inner.read(&safe(&path)?)?;
            files.insert(path, contents);
        }
        let contexts = named_contexts(&files, change, &folder);
        Ok(Self {
            inner,
            change: change.clone(),
            contexts,
            files,
            listings: BTreeMap::new(),
        })
    }

    /// Whether the file at `path` is one archive keeps.
    fn keeps(&self, path: &str) -> bool {
        let mut segments = path.split('/');
        match (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) {
            (Some("specs"), Some(context), Some("spec.md" | "architecture.md"), None, None) => {
                ContextName::try_from(context).is_ok_and(|name| self.contexts.contains(&name))
            }
            (Some("specs"), Some("changes"), Some(name), Some(_), None) => {
                name == self.change.as_str()
            }
            _ => false,
        }
    }

    /// What was read at `path`, when archive kept it.
    pub(super) fn contents(&self, path: &str) -> Option<&Contents> {
        tally::asked();
        self.files.get(path)
    }

    /// The text of the file at `path`, when archive kept it and read it as text.
    pub(super) fn text(&self, path: &str) -> Option<&str> {
        tally::asked();
        match self.files.get(path) {
            Some(Contents::Text(text)) => Some(text),
            Some(_) | None => None,
        }
    }

    /// The listing of the folder at `path`, when the walk listed it.
    pub(super) fn listing(&self, path: &str) -> Option<&Listing> {
        tally::asked();
        self.listings.get(path)
    }

    /// The text of each file of the change's folder that was read, by file name.
    ///
    /// # Errors
    ///
    /// A kept file of the folder whose name is not one safe path segment: it is not dropped, the
    /// move would then leave it behind.
    pub(super) fn change_files(&self) -> Result<BTreeMap<ChangeFileName, String>, SourceFailure> {
        let prefix = format!("specs/changes/{}/", self.change);
        self.files
            .iter()
            .filter_map(
                |(path, contents)| match (path.strip_prefix(&prefix), contents) {
                    (Some(name), Contents::Text(text)) => Some((path, name, text)),
                    _ => None,
                },
            )
            .map(|(path, name, text)| {
                ChangeFileName::try_from(name)
                    .map(|name| (name, text.clone()))
                    .map_err(|_invalid| SourceFailure {
                        path: path.clone(),
                        kind: ErrorKind::InvalidInput,
                    })
            })
            .collect()
    }

    /// Reads `path` again through the port, not from what was kept.
    pub(super) fn read_again(&mut self, path: &SafeRelPath) -> Result<Contents, SourceFailure> {
        tally::asked();
        self.inner.read(path)
    }

    /// Looks at `path` through the port.
    pub(super) fn look_again(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        tally::asked();
        self.inner.look(path)
    }
}

/// The contexts whose prefix an id of the change's `deltas.md` or `design.md` has, by the README.
fn named_contexts(
    files: &BTreeMap<String, Contents>,
    change: &KebabName,
    folder: &str,
) -> BTreeSet<ContextName> {
    let text = |path: &str| match files.get(path) {
        Some(Contents::Text(text)) => Some(text.as_str()),
        Some(_) | None => None,
    };
    let Some(Contexts::Known(rows)) = text(README).map(|text| read_readme(&lines(text)).0) else {
        return BTreeSet::new();
    };
    let contexts = Contexts::Known(rows);
    let requirement_prefixes = text(&format!("{folder}/deltas.md"))
        .map(|text| read_deltas(&lines(text), change, false).deltas)
        .into_iter()
        .flat_map(|deltas| {
            deltas
                .blocks
                .into_iter()
                .map(|(_, block)| block.id.prefix().clone())
        });
    let element_prefixes = text(&format!("{folder}/design.md"))
        .map(|text| read_design(&scan(text, Some(Bounded::DesignSections)), change).design)
        .into_iter()
        .flat_map(|design| {
            design
                .elements
                .into_iter()
                .map(|(_, element)| element.id.prefix().clone())
        });
    requirement_prefixes
        .chain(element_prefixes)
        .filter_map(|prefix| contexts.context_of(&prefix).cloned())
        .collect()
}

impl<S: SpecSource> SpecSource for Recorded<'_, S> {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        tally::asked();
        let listing = self.inner.list(folder, limit)?;
        self.listings
            .insert(folder.as_str().to_owned(), listing.clone());
        Ok(listing)
    }

    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        tally::asked();
        if let Some(kept) = self.files.get(file.as_str()) {
            return Ok(kept.clone());
        }
        let contents = self.inner.read(file)?;
        if self.keeps(file.as_str()) {
            self.files
                .insert(file.as_str().to_owned(), contents.clone());
        }
        Ok(contents)
    }

    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        tally::asked();
        self.inner.look(path)
    }
}
