//! The store as the merge leaves it (spec §9.6 "Archive" 6): an in-memory view over what step 1 read
//! with the merged files in place of the living ones, the change's files at their path under
//! `archive/` and nothing at their old path, and every other file of the store read again. The lint
//! runs on it, and each of its findings is moved to a path and a line that exist now.

use std::collections::BTreeMap;

use crate::path::SafeRelPath;
use crate::spec::archive::merge::Merged;
use crate::spec::archive::origin::LineOrigin;
use crate::spec::archive::recorded::{Recorded, safe};
use crate::spec::finding::Finding;
use crate::spec::lint::{LintError, LintOptions, lint, ordered};
use crate::spec::names::{ArchiveName, KebabName};
use crate::spec::source::{
    Contents, EntryKind, ListedEntry, Listing, Presence, SourceFailure, SpecSource,
};

/// A file larger than this is not read (spec §9.6 "Read limits").
const MAX_FILE: usize = 1_048_576;

/// The view of the merged store.
struct Overlay<'a, 'r, S> {
    recorded: &'a mut Recorded<'r, S>,
    merged: BTreeMap<String, &'a Merged>,
    /// The folder of each context that gets a file, and the names it gets.
    created: BTreeMap<String, Vec<&'static str>>,
    /// `specs/changes/<change-id>`.
    old_folder: String,
    /// `specs/archive/<name>`.
    new_folder: String,
}

/// The entries of a listing, when it has any.
fn entries_of(listing: Option<&Listing>) -> Vec<ListedEntry> {
    match listing {
        Some(Listing::Entries(found)) => found.clone(),
        Some(Listing::Missing | Listing::NotAFolder(_) | Listing::TooMany) | None => Vec::new(),
    }
}

fn with_entry(mut entries: Vec<ListedEntry>, name: &str, kind: EntryKind) -> Vec<ListedEntry> {
    if !entries.iter().any(|entry| entry.name == name) {
        entries.push(ListedEntry {
            name: name.to_owned(),
            kind,
        });
    }
    entries
}

fn bounded(entries: Vec<ListedEntry>, limit: usize) -> Listing {
    if entries.len() > limit {
        Listing::TooMany
    } else {
        Listing::Entries(entries)
    }
}

impl<S: SpecSource> Overlay<'_, '_, S> {
    /// The path that a path under the archive folder had before the move.
    fn before_the_move(&self, path: &str) -> Option<String> {
        path.strip_prefix(&self.new_folder)
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
            .map(|rest| format!("{}{rest}", self.old_folder))
    }

    /// Whether `path` is the old folder of the change or lies in it.
    fn in_old_folder(&self, path: &str) -> bool {
        path.strip_prefix(&self.old_folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    }
}

impl<S: SpecSource> SpecSource for Overlay<'_, '_, S> {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        let path = folder.as_str();
        if self.in_old_folder(path) {
            return Ok(Listing::Missing);
        }
        if let Some(old) = self.before_the_move(path) {
            let listing = self.recorded.listing(&old).cloned();
            return Ok(match listing {
                Some(Listing::Entries(found)) => bounded(found, limit),
                Some(other) => other,
                None => Listing::Missing,
            });
        }
        if path == "specs" {
            let entries = entries_of(self.recorded.listing(path));
            return Ok(bounded(
                with_entry(entries, "archive", EntryKind::Folder),
                limit,
            ));
        }
        if path == "specs/archive" {
            let entries = entries_of(self.recorded.listing(path));
            let name = self
                .new_folder
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            return Ok(bounded(
                with_entry(entries, &name, EntryKind::Folder),
                limit,
            ));
        }
        if path == "specs/changes" {
            let change = self
                .old_folder
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned();
            let entries = entries_of(self.recorded.listing(path))
                .into_iter()
                .filter(|entry| entry.name != change)
                .collect();
            return Ok(bounded(entries, limit));
        }
        if let Some(names) = self.created.get(path) {
            let entries = names
                .iter()
                .fold(entries_of(self.recorded.listing(path)), |entries, name| {
                    with_entry(entries, name, EntryKind::File)
                });
            return Ok(bounded(entries, limit));
        }
        match self.recorded.listing(path).cloned() {
            Some(Listing::Entries(found)) => Ok(bounded(found, limit)),
            Some(other) => Ok(other),
            None => self.recorded.list(folder, limit),
        }
    }

    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        let path = file.as_str();
        if self.in_old_folder(path) {
            return Ok(Contents::Missing);
        }
        if let Some(old) = self.before_the_move(path) {
            return match self.recorded.contents(&old) {
                Some(kept) => Ok(kept.clone()),
                None => self.recorded.read_again(&safe(&old)?),
            };
        }
        if let Some(merged) = self.merged.get(path) {
            return Ok(if merged.after.len() > MAX_FILE {
                Contents::TooLarge
            } else {
                Contents::Text(merged.after.clone())
            });
        }
        match self.recorded.contents(path) {
            Some(kept) => Ok(kept.clone()),
            None => self.recorded.read_again(file),
        }
    }

    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        let text = path.as_str();
        if self.in_old_folder(text) {
            return Ok(Presence::Absent);
        }
        if text == "specs/archive" || text == self.new_folder {
            return Ok(Presence::Present);
        }
        if let Some(old) = self.before_the_move(text) {
            return self.recorded.look_again(&safe(&old)?);
        }
        if self.merged.contains_key(text) {
            return Ok(Presence::Present);
        }
        self.recorded.look_again(path)
    }
}

/// What the lint of the merged store found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct AfterMerge {
    /// Errors outside the folders of the other open changes: each refuses the archive.
    pub errors: Vec<Finding>,
    /// Errors inside the folder of another open change: that change is rebased before its own archive.
    pub notes: Vec<Finding>,
}

/// Whether an error of the merged store is a note: it stands in a folder of an open change and is a
/// finding about the change's own content. A finding about a file that was not read, or an entry
/// outside the layout (SPEC102, SPEC901 to SPEC904), leaves the rules that need it undecided
/// wherever it is, so it always refuses.
fn is_note(finding: &Finding) -> bool {
    finding.path().starts_with("specs/changes/") && !finding.rule().is_unread_or_stray()
}

/// Moves a finding of the merged store to a path and a line that exist now.
fn relocate(
    finding: Finding,
    merged: &BTreeMap<String, &Merged>,
    change: &KebabName,
    new_folder: &str,
) -> Finding {
    let path = finding.path().to_owned();
    if let Some(file) = merged.get(path.as_str()) {
        let origin = finding
            .line()
            .and_then(|line| usize::try_from(line.get().saturating_sub(1)).ok())
            .and_then(|at| file.origins.get(at).copied());
        return match (finding.line(), origin) {
            (Some(_), Some(LineOrigin::Before(line))) => finding.after_merge(&path, Some(line)),
            (Some(_), Some(LineOrigin::Delta { file, line })) => {
                finding.after_merge(&file.path(change), Some(line))
            }
            (None, _) | (Some(_), Some(LineOrigin::Added) | None) => {
                finding.after_merge(&path, None)
            }
        };
    }
    match path.strip_prefix(new_folder) {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => {
            let line = finding.line();
            finding.after_merge(&format!("specs/changes/{change}{rest}"), line)
        }
        Some(_) | None => {
            let line = finding.line();
            finding.after_merge(&path, line)
        }
    }
}

/// Lints the store as the merge leaves it, with no scope and without the hidden scenarios.
///
/// # Errors
///
/// [`SourceFailure`] when the operating system fails while the other files are read again.
pub(super) fn lint_merged<S: SpecSource>(
    recorded: &mut Recorded<'_, S>,
    change: &KebabName,
    archive: &ArchiveName,
    merged: &[Merged],
) -> Result<AfterMerge, SourceFailure> {
    let old_folder = format!("specs/changes/{change}");
    let new_folder = format!("specs/archive/{}", archive.as_str());
    let by_path: BTreeMap<String, &Merged> = merged
        .iter()
        .map(|file| (file.file.path_text(), file))
        .collect();
    let created: BTreeMap<String, Vec<&'static str>> = merged
        .iter()
        .filter(|file| file.before.is_none())
        .fold(BTreeMap::new(), |mut created, file| {
            created
                .entry(format!("specs/{}", file.file.context()))
                .or_default()
                .push(file.file.kind().file_name());
            created
        });
    let mut overlay = Overlay {
        recorded,
        merged: by_path.clone(),
        created,
        old_folder,
        new_folder: new_folder.clone(),
    };
    let report = lint(&mut overlay, &LintOptions::default()).map_err(|error| match error {
        LintError::Unreadable(failure) => failure,
        LintError::NoSuchChange(_) => SourceFailure {
            path: "specs/changes".to_owned(),
            kind: std::io::ErrorKind::InvalidData,
        },
    })?;
    let (notes, errors): (Vec<Finding>, Vec<Finding>) =
        report.findings().iter().cloned().partition(is_note);
    let moved = |findings: Vec<Finding>| {
        ordered(
            findings
                .into_iter()
                .map(|finding| relocate(finding, &by_path, change, &new_folder))
                .collect(),
        )
    };
    Ok(AfterMerge {
        errors: moved(errors),
        notes: moved(notes),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::num::NonZeroU32;

    use super::*;
    use crate::spec::archive::delta::DeltaFile;
    use crate::spec::archive::file::{LivingFile, LivingKind};
    use crate::spec::finding::Problem;
    use crate::spec::names::ContextName;
    use crate::spec::rule::Rule;

    fn line(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).expect("a line number")
    }

    fn merged() -> Merged {
        Merged {
            file: LivingFile::new(
                ContextName::try_from("orders").expect("a context"),
                LivingKind::Spec,
            ),
            before: Some(String::new()),
            after: String::new(),
            origins: vec![
                LineOrigin::Before(line(7)),
                LineOrigin::Delta {
                    file: DeltaFile::Deltas,
                    line: line(12),
                },
                LineOrigin::Added,
            ],
            planned: Vec::new(),
        }
    }

    /// An error in the folder of another open change is a note, unless it is about a file that was not
    /// read or an entry outside the layout: then it refuses wherever it is.
    #[test]
    fn a_finding_about_an_unread_or_stray_entry_is_never_a_note() {
        let problem = |rule| Problem::whole(rule, crate::diagnostic::Message::new("x"));
        let note = |path: &str, rule| is_note(&Finding::new(path, problem(rule)));
        assert!(note("specs/changes/other/deltas.md", Rule::ArchiveConflict));
        assert!(!note("specs/orders/spec.md", Rule::ArchiveConflict));
        for rule in [
            Rule::StoreLayout,
            Rule::Link,
            Rule::TooLarge,
            Rule::NotUtf8,
            Rule::TooManyEntries,
        ] {
            assert!(!note("specs/changes/other/deltas.md", rule), "{rule:?}");
        }
    }

    fn at(path: &str, n: u32) -> Finding {
        Finding::new(
            path,
            Problem::at(
                line(n),
                Rule::MergeReadBack,
                crate::diagnostic::Message::new("x"),
            ),
        )
    }

    /// Spec §9.6 "Archive" 6: a finding of the merged store names a path and a line that exist now.
    #[test]
    fn a_finding_is_moved_to_the_line_it_came_from() {
        let merged = merged();
        let by_path = BTreeMap::from([("specs/orders/spec.md".to_owned(), &merged)]);
        let change = KebabName::try_from("refunds").expect("a change");
        let moved: Vec<(String, Option<u32>)> = [1, 2, 3]
            .into_iter()
            .map(|n| {
                relocate(
                    at("specs/orders/spec.md", n),
                    &by_path,
                    &change,
                    "specs/archive/2027-01-15-refunds",
                )
            })
            .map(|finding| {
                (
                    finding.path().to_owned(),
                    finding.line().map(NonZeroU32::get),
                )
            })
            .collect();
        assert_eq!(
            moved,
            [
                ("specs/orders/spec.md".to_owned(), Some(7)),
                ("specs/changes/refunds/deltas.md".to_owned(), Some(12)),
                ("specs/orders/spec.md".to_owned(), None),
            ]
        );
        let inside = relocate(
            at("specs/archive/2027-01-15-refunds/design.md", 4),
            &by_path,
            &change,
            "specs/archive/2027-01-15-refunds",
        );
        assert_eq!(inside.path(), "specs/changes/refunds/design.md");
        assert_eq!(inside.line().map(NonZeroU32::get), Some(4));
    }
}
