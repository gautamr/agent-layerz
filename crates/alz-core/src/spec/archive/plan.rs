//! What `alz spec archive` decided: the plan, or why there is none (spec §9.6 "Archive"). A plan is
//! built only by [`merge`](super::Reconciled::merge), after every check, so no plan exists without
//! them.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use thiserror::Error;

use crate::path::SafeRelPath;
use crate::render::diff::{Comparison, Hunk, Row, compare_text};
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
    files: BTreeMap<ChangeFileName, String>,
}

impl FolderMove {
    pub(super) const fn new(files: BTreeMap<ChangeFileName, String>) -> Self {
        Self { files }
    }

    /// The files of the change's folder that were read, by file name.
    #[must_use]
    pub const fn files(&self) -> &BTreeMap<ChangeFileName, String> {
        &self.files
    }
}

/// The name of a file directly in a change's folder: one safe path segment, so it can be joined to
/// the archive folder without leaving it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChangeFileName(String);

/// Text that is not the name of one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not the name of one file: a single safe path segment")]
pub struct ChangeFileNameError;

impl ChangeFileName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for ChangeFileName {
    type Error = ChangeFileNameError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        SafeRelPath::try_from(text)
            .ok()
            .filter(|path| path.segments().count() == 1)
            .map(|_| Self(text.to_owned()))
            .ok_or(ChangeFileNameError)
    }
}

impl std::borrow::Borrow<str> for ChangeFileName {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ChangeFileName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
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
    warnings: Vec<Finding>,
}

impl ArchivePlan {
    pub(super) const fn new(
        change: KebabName,
        target: ArchiveName,
        files: Vec<FilePlan>,
        folder: FolderMove,
        notes: Vec<Finding>,
        warnings: Vec<Finding>,
    ) -> Self {
        Self {
            change,
            target,
            files,
            folder,
            notes,
            warnings,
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

    /// The warnings of the lint of the store before the merge, which print and never refuse. The lint
    /// has no warning rule yet, so the list is always empty today. Step 1 refuses on any finding, so
    /// when the first warning rule lands, `check` must split the findings by level first, or the
    /// warning would block archives.
    #[must_use]
    pub fn warnings(&self) -> &[Finding] {
        &self.warnings
    }

    /// How many files change or are created.
    #[must_use]
    pub fn files_changed(&self) -> usize {
        self.files.len()
    }

    /// The patch (spec §9.6 "Archive"): a unified diff of each file in path order, in the form of
    /// §10.3 "`alz diff`" (a created file is compared with empty text), then the two rename lines.
    /// Each control and format character of a line is written `\u{XXXX}` and each `\` as `\\`, so
    /// the patch never hides a change behind a NUL and never carries a terminal escape. It is written
    /// into one buffer, so it costs time in proportion to its size.
    #[must_use]
    pub fn patch(&self) -> String {
        Patch(self).to_string()
    }
}

/// The patch of a plan, written row by row.
struct Patch<'a>(&'a ArchivePlan);

impl fmt::Display for Patch<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.files.iter().try_for_each(|plan| {
            let shown = Stripped::from_untrusted(&plan.file.path_text());
            let comparison = compare_text(plan.before.as_deref().unwrap_or_default(), &plan.after);
            writeln!(formatter, "--- a/{shown}\n+++ b/{shown}")?;
            match comparison {
                Comparison::Text(hunks) => hunks
                    .iter()
                    .try_for_each(|hunk| write_hunk(formatter, hunk)),
                Comparison::Unchanged | Comparison::Binary => Ok(()),
            }
        })?;
        write!(
            formatter,
            "rename from specs/changes/{}/\nrename to specs/archive/{}/\n",
            self.0.change,
            self.0.target.as_str()
        )
    }
}

fn write_hunk(formatter: &mut fmt::Formatter<'_>, hunk: &Hunk) -> fmt::Result {
    writeln!(
        formatter,
        "@@ -{},{} +{},{} @@",
        hunk.old_start, hunk.old_count, hunk.new_start, hunk.new_count
    )?;
    hunk.rows.iter().try_for_each(|row| {
        let (marker, line) = match row {
            Row::Context(line) => (' ', line),
            Row::Removed(line) => ('-', line),
            Row::Added(line) => ('+', line),
        };
        writeln!(formatter, "{marker}{}", Written(&line.text))?;
        if line.terminated {
            Ok(())
        } else {
            writeln!(formatter, "\\ No newline at end of file")
        }
    })
}

/// A line of the patch with class 1 characters written out and backslashes doubled.
struct Written<'a>(&'a str);

impl fmt::Display for Written<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.chars().try_for_each(|found| {
            if found == '\\' {
                formatter.write_str("\\\\")
            } else if has_control_or_format(found.encode_utf8(&mut [0; 4])) {
                write!(formatter, "\\u{{{:04X}}}", u32::from(found))
            } else {
                formatter.write_char(found)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ChangeFileName;

    /// A file of a change's folder is named by one safe path segment, so that it cannot leave the
    /// archive folder it moves to.
    #[test]
    fn a_change_file_name_is_one_safe_segment() {
        for good in ["deltas.md", "design.md", "a b.md", "notes-1.txt"] {
            assert!(ChangeFileName::try_from(good).is_ok(), "{good}");
        }
        for bad in [
            "", ".", "..", "a/b", "/a", "a/", ".git", ".GIT.", "a\\b", "a\0b",
        ] {
            assert!(ChangeFileName::try_from(bad).is_err(), "{bad:?}");
        }
    }
}
