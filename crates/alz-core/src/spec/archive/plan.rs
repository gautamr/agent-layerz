//! What `alz spec archive` decided: the plan, or why there is none (spec §9.6 "Archive"). A plan is
//! built only by [`merge`](super::Reconciled::merge), after every check, so no plan exists without
//! them.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::render::diff::{Comparison, Row, compare};
use crate::spec::archive::file::LivingFile;
use crate::spec::archive::history::HistoryFailure;
use crate::spec::finding::Finding;
use crate::spec::names::{ArchiveName, KebabName};
use crate::spec::source::SourceFailure;
use crate::untrusted_text::{Stripped, has_control_or_format};

/// Why archive returned no plan.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArchiveError {
    /// The change names no open change of the store: a usage error.
    #[error("no open change {0} in specs/changes/")]
    NoSuchChange(KebabName),
    /// A step found errors, and only that step's findings are here: nothing is written.
    #[error("refused with {} findings", .0.len())]
    Refused(Vec<Finding>),
    /// The operating system failed while the store was read.
    #[error(transparent)]
    Unreadable(#[from] SourceFailure),
    /// The history cannot be read at all.
    #[error(transparent)]
    History(#[from] HistoryFailure),
}

/// A living file the archive rewrites or creates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePlan {
    file: LivingFile,
    before: Option<String>,
    after: String,
}

impl FilePlan {
    pub(super) const fn new(file: LivingFile, before: Option<String>, after: String) -> Self {
        Self {
            file,
            before,
            after,
        }
    }

    /// The file.
    #[must_use]
    pub const fn file(&self) -> &LivingFile {
        &self.file
    }

    /// The bytes step 1 read, or none for a file the archive creates.
    #[must_use]
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// The bytes the file gets.
    #[must_use]
    pub fn after(&self) -> &str {
        &self.after
    }
}

/// The move of the change's folder into the archive: the bytes of each file of it that step 1
/// read, which the folder keeps byte for byte, its REMOVED blocks and its Board line included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FolderMove {
    files: BTreeMap<String, String>,
}

impl FolderMove {
    pub(super) const fn new(files: BTreeMap<String, String>) -> Self {
        Self { files }
    }

    /// The files of the change's folder that were read, by file name.
    #[must_use]
    pub const fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }
}

/// Everything archive will write, decided: the merged files in path order, the move of the folder
/// and the notes of what other open changes must still do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchivePlan {
    change: KebabName,
    target: ArchiveName,
    files: Vec<FilePlan>,
    folder: FolderMove,
    notes: Vec<Finding>,
}

impl ArchivePlan {
    pub(super) const fn new(
        change: KebabName,
        target: ArchiveName,
        files: Vec<FilePlan>,
        folder: FolderMove,
        notes: Vec<Finding>,
    ) -> Self {
        Self {
            change,
            target,
            files,
            folder,
            notes,
        }
    }

    /// The change that is archived.
    #[must_use]
    pub const fn change(&self) -> &KebabName {
        &self.change
    }

    /// The name of the archive folder: the UTC day of the run and the change.
    #[must_use]
    pub const fn target(&self) -> &ArchiveName {
        &self.target
    }

    /// The files that change or are created, in path order.
    #[must_use]
    pub fn files(&self) -> &[FilePlan] {
        &self.files
    }

    /// The move of the change's folder.
    #[must_use]
    pub const fn folder(&self) -> &FolderMove {
        &self.folder
    }

    /// The errors of the merged store in the folders of other open changes, which do not refuse:
    /// each of those changes is rebased before its own archive.
    #[must_use]
    pub fn notes(&self) -> &[Finding] {
        &self.notes
    }

    /// How many files change or are created.
    #[must_use]
    pub fn files_changed(&self) -> usize {
        self.files.len()
    }

    /// The patch (spec §9.6 "Archive"): a unified diff of each file in path order, in the form of
    /// §10.3 "`alz diff`" (a created file is compared with empty text), then the two rename lines.
    /// Each control and format character of a line is written `\u{XXXX}` and each `\` as `\\`.
    #[must_use]
    pub fn patch(&self) -> String {
        let diffs = self.files.iter().map(|plan| {
            let path = plan.file.path_text();
            render(
                &path,
                &compare(
                    plan.before.as_deref().unwrap_or_default().as_bytes(),
                    plan.after.as_bytes(),
                ),
            )
        });
        diffs
            .chain([format!(
                "rename from specs/changes/{}/\nrename to specs/archive/{}/\n",
                self.change,
                self.target.as_str()
            )])
            .collect()
    }
}

/// A line of the patch with class 1 characters written out and backslashes doubled.
fn escaped(text: &str) -> String {
    text.chars()
        .map(|found| {
            if found == '\\' {
                "\\\\".to_owned()
            } else if has_control_or_format(found.encode_utf8(&mut [0; 4])) {
                format!("\\u{{{:04X}}}", u32::from(found))
            } else {
                found.to_string()
            }
        })
        .collect()
}

fn render(path: &str, comparison: &Comparison) -> String {
    let shown = Stripped::from_untrusted(path);
    match comparison {
        Comparison::Binary => format!("Binary file {shown} changes\n"),
        Comparison::Unchanged => format!("--- a/{shown}\n+++ b/{shown}\n"),
        Comparison::Text(hunks) => {
            hunks
                .iter()
                .fold(format!("--- a/{shown}\n+++ b/{shown}\n"), |text, hunk| {
                    let rows = hunk.rows.iter().fold(String::new(), |rows, row| {
                        let (marker, line) = match row {
                            Row::Context(line) => (' ', line),
                            Row::Removed(line) => ('-', line),
                            Row::Added(line) => ('+', line),
                        };
                        let end = if line.terminated {
                            ""
                        } else {
                            "\\ No newline at end of file\n"
                        };
                        format!("{rows}{marker}{}\n{end}", escaped(&line.text))
                    });
                    format!(
                        "{text}@@ -{},{} +{},{} @@\n{rows}",
                        hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
                    )
                })
        }
    }
}
