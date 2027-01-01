//! The ways a value of the `docs` section can break its rule (spec §5.2 "The docs section"). One
//! flat enum: every variant is a rule of the spec, and none holds the value it refused.

use thiserror::Error;

/// A list of the `docs` section that has an upper limit on its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// `docs.folders`.
    Folders,
    /// `docs.front_matter`.
    FrontMatter,
    /// `docs.history_ids`.
    HistoryIds,
    /// `docs.ignore`.
    Ignore,
    /// `docs.allow`.
    Allow,
}

impl Limit {
    /// The most entries the list may hold.
    #[must_use]
    pub const fn max(self) -> usize {
        match self {
            Self::Folders => 64,
            Self::FrontMatter => 32,
            Self::HistoryIds => 16,
            Self::Ignore | Self::Allow => 256,
        }
    }
}

/// A value of the `docs` section that breaks the rule of its field. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum DocsRefusal {
    /// A `role` that is neither `hub` nor `repo`.
    #[error("a docs role is hub or repo")]
    Role,
    /// A docs path that is empty or only white space.
    #[error("a docs path is a non-empty path")]
    PathEmpty,
    /// A docs path that is absolute or starts with `~`.
    #[error("a docs path is relative to the repository")]
    PathNotRelative,
    /// A docs path with a `..` segment, so it could leave the repository.
    #[error("a docs path stays inside the repository")]
    PathParent,
    /// A docs path that is the repository itself.
    #[error("a docs path is not the repository itself")]
    PathCurrent,
    /// A docs path with a `:` after its start: a drive prefix is `PathNotRelative`, so this is a
    /// stream name or a drive anywhere else.
    #[error("a docs path holds no ':'")]
    PathColon,
    /// A docs path of more than 1024 bytes, or with a segment of more than 255.
    #[error("a docs path is not too long")]
    PathTooLong,
    /// A docs path with a segment that is not the same on every platform.
    #[error("a docs path segment is plain")]
    PathSegment,
    /// A docs path with a control or format character.
    #[error("a docs path holds no control or format character")]
    PathUnprintable,
    /// A docs path that starts inside `.git`.
    #[error("a docs path is not inside .git")]
    PathGit,
    /// A sources file name that is not one plain file name.
    #[error("a sources file name is one plain file name")]
    FileName,
    /// `sources.checksums` that names the same file as `sources.manifest`.
    #[error("the sources manifest and checksums are two files")]
    SourcesNamesAlike,
    /// A sources file name that is `.gitignore`.
    #[error("a sources file name is not .gitignore")]
    SourcesNameIsGitignore,
    /// An `ignore` glob that is blank, over 512 characters, or holds a control or format character.
    #[error("an ignore glob is plain text of a limited length")]
    Glob,
    /// A `history_ids` entry outside the template grammar.
    #[error("a history id is a template")]
    HistoryTemplate,
    /// A `front_matter` entry that is not a key name.
    #[error("a front matter key is a lower-case name")]
    FrontMatterKey,
    /// An `allow` rule that is not in the catalogue.
    #[error("an allowed rule is in the catalogue")]
    RuleId,
    /// An `allow` entry with no rule.
    #[error("an allow entry names a rule")]
    NoRules,
    /// An `allow` reason that is blank, too long or holds a control or format character.
    #[error("an allow reason is plain text")]
    Reason,
    /// An `allow` entry that names a rule for a path an earlier entry already names it for.
    #[error("an allow entry repeats an earlier one")]
    AllowRepeated,
    /// A list with more entries than the spec allows.
    #[error("a docs list holds too many entries")]
    TooMany(Limit),
}

impl DocsRefusal {
    /// The rule, as the end of a sentence about the field: `must be …`.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        match self {
            Self::Role => "must be hub or repo",
            Self::PathEmpty => "must be a non-empty path",
            Self::PathNotRelative => {
                "must be relative to the repository: not absolute and not starting with '~' or a drive letter and ':'"
            }
            Self::PathParent => "must stay inside the repository: no '..' segment",
            Self::PathCurrent => "must name a file or folder inside the repository, not '.'",
            Self::PathColon => {
                "must not hold a ':' (a stream name, or a drive anywhere but at the start)"
            }
            Self::PathTooLong => "must be at most 1024 bytes, each segment at most 255",
            Self::PathSegment => {
                "must not have a segment with leading or trailing white space, ending in '.', or named like a Windows device (CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9, CONIN$, CONOUT$)"
            }
            Self::PathUnprintable => "must not hold a control or format character",
            Self::PathGit => "must not start with '.git' (names are compared ignoring case)",
            Self::FileName => {
                "must be one file name of 1 to 255 bytes: no '/', '\\', ':', control or format character, no leading or trailing white space, not ending in '.', and not a Windows device name such as CON or NUL"
            }
            Self::SourcesNamesAlike => {
                "must be another file than the other sources file name (names are compared ignoring ASCII case)"
            }
            Self::SourcesNameIsGitignore => {
                "must not be '.gitignore' (names are compared ignoring ASCII case)"
            }
            Self::Glob => {
                "must be a glob of 1 to 512 characters that is not blank, with no control or format character"
            }
            Self::HistoryTemplate => {
                "must be a history id template: a prefix of 1 to 32 letters, digits or '-', '_', '.', '#', '/', then '<n>' at the end"
            }
            Self::FrontMatterKey => {
                "must be a key name: a lower-case letter, then lower-case letters, digits, '-' or '_', 1 to 64 characters"
            }
            Self::RuleId => {
                "must be a rule id of the catalogue: DOC101 to DOC108, DOC201, DOC202 or DOC901 to DOC904"
            }
            Self::NoRules => "must list at least one rule id",
            Self::Reason => {
                "must be text of 1 to 500 characters that is not blank, with no control or format character"
            }
            Self::AllowRepeated => {
                "must not allow a rule that an earlier entry already allows for the same path"
            }
            Self::TooMany(Limit::Folders) => "must hold at most 64 entries",
            Self::TooMany(Limit::FrontMatter) => "must hold at most 32 entries",
            Self::TooMany(Limit::HistoryIds) => "must hold at most 16 entries",
            Self::TooMany(Limit::Ignore | Limit::Allow) => "must hold at most 256 entries",
        }
    }
}
