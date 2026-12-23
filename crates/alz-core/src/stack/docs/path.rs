//! The paths and file names of the `docs` section (spec §5.2 "The docs section").

use crate::render::tree::fold_text;
use crate::stack::docs::refusal::DocsRefusal;
use crate::stack::workspace::{WorkspaceDir, WorkspaceDirError};
use crate::untrusted_text::has_control_or_format;

/// The most bytes in one segment of a docs path, and in a file name.
const MAX_SEGMENT_BYTES: usize = 255;
/// The most bytes in a whole docs path.
const MAX_PATH_BYTES: usize = 1024;

/// The names Windows reserves for devices, compared ignoring ASCII case, with or without an
/// extension.
const DEVICE_NAMES: [&str; 24] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9", "conin$",
    "conout$",
];

/// A path of the `docs` section: a doc folder, the sources folder or a path in the allow-list. It
/// is read as `workspace.hub` is (a `\` is read as `/`, the path is normalised, a trailing `/`
/// removed) and then stays inside the repository, the same on every platform: it is not empty,
/// not absolute, does not start with `~` or a Windows drive (`C:/x`, `C:\x`, `c:x`), holds no
/// `:` (a stream name), has no `..` segment, is not `.`, holds no control or format character,
/// does not start inside `.git` (its first segment is not `.git`, compared after the case folding of
/// §4.3), has at most 1024 bytes, and each segment has at most 255 bytes, has no leading or trailing white
/// space, does not end in `.` and is not a Windows device name (`CON`, `NUL`, `COM1`, `LPT1` and
/// the rest, with or without an extension).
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
        let mut segments = normalised.as_str().split('/');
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
        } else if normalised
            .as_str()
            .split('/')
            .next()
            .is_some_and(|first| fold_text(first) == ".git")
        {
            Err(DocsRefusal::PathGit)
        } else if normalised.as_str().len() > MAX_PATH_BYTES
            || segments.any(|segment| segment.len() > MAX_SEGMENT_BYTES)
        {
            Err(DocsRefusal::PathTooLong)
        } else if normalised
            .as_str()
            .split('/')
            .any(|segment| !is_plain(segment))
        {
            Err(DocsRefusal::PathSegment)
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

/// Whether a segment or file name means the same on every platform: no leading or trailing white
/// space, no trailing `.` (so not `.` or `..`), and not a Windows device name.
fn is_plain(segment: &str) -> bool {
    let stem = segment
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_lowercase();
    !segment.starts_with(char::is_whitespace)
        && !segment.ends_with(char::is_whitespace)
        && !segment.ends_with('.')
        && !DEVICE_NAMES.contains(&stem.as_str())
}

/// A file name of the sources folder (`sources.manifest`, `sources.checksums`): one plain segment
/// of 1 to 255 bytes with no `/`, `\`, `:`, control or format character, no leading or trailing
/// white space, not ending in `.` (so not `.` or `..`) and not a Windows device name.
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
        if (1..=MAX_SEGMENT_BYTES).contains(&text.len())
            && is_plain(text)
            && !text.contains(['/', '\\', ':'])
            && !has_control_or_format(text)
        {
            Ok(Self(text.to_owned()))
        } else {
            Err(DocsRefusal::FileName)
        }
    }
}
