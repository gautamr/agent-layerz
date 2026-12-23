//! The paths and file names of the `docs` section (spec §5.2 "The docs section").

use crate::render::tree::fold_text;
use crate::stack::docs::refusal::DocsRefusal;
use crate::stack::workspace::{WorkspaceDir, WorkspaceDirError};
use crate::untrusted_text::has_control_or_format;

/// A path of the `docs` section: a doc folder, the sources folder or a path in the allow-list. It
/// is read as `workspace.hub` is (a `\` is read as `/`, the path is normalised, a trailing `/`
/// removed) and then stays inside the repository: it is not empty, not absolute, does not start
/// with `~`, has no `..` segment, is not `.` and holds no control or format character.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DocsPath(String);

impl DocsPath {
    /// The path as normalised text, with `/` between segments.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path after the case folding of §4.3, which is how docs paths are compared.
    #[must_use]
    pub fn folded(&self) -> String {
        fold_text(&self.0)
    }

    /// A path that is known to be valid, for a default.
    pub(super) fn literal(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

impl TryFrom<&str> for DocsPath {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let normalised = WorkspaceDir::try_from(text).map_err(|error| match error {
            WorkspaceDirError::Empty => DocsRefusal::PathEmpty,
            WorkspaceDirError::NotRelative => DocsRefusal::PathNotRelative,
        })?;
        if has_drive_prefix(text) {
            Err(DocsRefusal::PathNotRelative)
        } else if text
            .replace('\\', "/")
            .split('/')
            .any(|segment| segment == "..")
        {
            Err(DocsRefusal::PathParent)
        } else if normalised.as_str() == "." {
            Err(DocsRefusal::PathCurrent)
        } else if has_control_or_format(text) {
            Err(DocsRefusal::PathUnprintable)
        } else if text.contains(':') {
            Err(DocsRefusal::PathColon)
        } else {
            Ok(Self(normalised.to_string()))
        }
    }
}

/// Whether `text` starts with a Windows drive, one ASCII letter and `:` (`C:/x`, `C:\x`, `c:x`).
fn has_drive_prefix(text: &str) -> bool {
    let mut characters = text.chars();
    characters
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && characters.next() == Some(':')
}

/// A file name of the sources folder (`sources.manifest`, `sources.checksums`): one segment of 1 to
/// 255 bytes that is not `.` or `..` and holds no `/`, `\`, control or format character.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceFileName(String);

impl SourceFileName {
    /// The name as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name after the case folding of §4.3.
    #[must_use]
    pub fn folded(&self) -> String {
        fold_text(&self.0)
    }

    /// A name that is known to be valid, for a default.
    pub(super) fn literal(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

impl TryFrom<&str> for SourceFileName {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        if (1..=255).contains(&text.len())
            && !matches!(text, "." | "..")
            && !text.contains(['/', '\\'])
            && !has_control_or_format(text)
        {
            Ok(Self(text.to_owned()))
        } else {
            Err(DocsRefusal::FileName)
        }
    }
}
