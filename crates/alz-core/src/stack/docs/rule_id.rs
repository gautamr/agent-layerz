//! The rule ids of the documentation rules (spec §9.5 "Rule catalogue").

use crate::stack::docs::refusal::DocsRefusal;

/// One rule of the catalogue. An id is never reused or renumbered. The rules themselves are built by
/// `alz check docs`; the manifest only names them, in `allow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RuleId {
    /// DOC101: a Backlog.md board in a repository that is not a hub.
    TaskBoard,
    /// DOC102: a doc line that names a task by a history id.
    TaskHistoryId,
    /// DOC103: a doc line that narrates a move or a review.
    MoveOrReviewNarration,
    /// DOC104: a heading that opens a changelog or history section.
    HistoryHeading,
    /// DOC105: an evidence or audit folder.
    EvidenceFolder,
    /// DOC106: a raw source among the root files or in a doc folder.
    RawSource,
    /// DOC107: a doc without front matter.
    NoFrontMatter,
    /// DOC108: front matter that is not valid.
    InvalidFrontMatter,
    /// DOC201: a file of the sources folder that git tracks or does not ignore.
    SourceNotIgnored,
    /// DOC202: a committed sources file that a `.gitignore` ignores.
    SourcesFileIgnored,
    /// DOC901: a link in scope, which the check does not follow.
    Link,
    /// DOC902: a file the check reads that is over its limit.
    OverLimit,
    /// DOC903: a file the check reads that is not valid UTF-8.
    NotUtf8,
    /// DOC904: a file or folder in scope that the operating system would not let the check open or
    /// list. No `allow` entry keeps it back.
    Unreadable,
}

impl RuleId {
    /// Every rule of the catalogue, in the order of its ids.
    pub const ALL: [Self; 14] = [
        Self::TaskBoard,
        Self::TaskHistoryId,
        Self::MoveOrReviewNarration,
        Self::HistoryHeading,
        Self::EvidenceFolder,
        Self::RawSource,
        Self::NoFrontMatter,
        Self::InvalidFrontMatter,
        Self::SourceNotIgnored,
        Self::SourcesFileIgnored,
        Self::Link,
        Self::OverLimit,
        Self::NotUtf8,
        Self::Unreadable,
    ];

    /// The id as written in a manifest and in a finding, such as `DOC104`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TaskBoard => "DOC101",
            Self::TaskHistoryId => "DOC102",
            Self::MoveOrReviewNarration => "DOC103",
            Self::HistoryHeading => "DOC104",
            Self::EvidenceFolder => "DOC105",
            Self::RawSource => "DOC106",
            Self::NoFrontMatter => "DOC107",
            Self::InvalidFrontMatter => "DOC108",
            Self::SourceNotIgnored => "DOC201",
            Self::SourcesFileIgnored => "DOC202",
            Self::Link => "DOC901",
            Self::OverLimit => "DOC902",
            Self::NotUtf8 => "DOC903",
            Self::Unreadable => "DOC904",
        }
    }
}

impl TryFrom<&str> for RuleId {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Self::ALL
            .into_iter()
            .find(|rule| rule.as_str() == text)
            .ok_or(DocsRefusal::RuleId)
    }
}
