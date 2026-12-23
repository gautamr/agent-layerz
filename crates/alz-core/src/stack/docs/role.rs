//! The role of a repository in the documentation rules (spec §9.5 "Roles").

use crate::stack::docs::refusal::DocsRefusal;

/// Which side of the documentation split the repository is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DocsRole {
    /// A hub keeps the board and the whole audit trail of its docs.
    Hub,
    /// Any other repository keeps only final-state docs.
    Repo,
}

impl DocsRole {
    /// The role as written in `layer.yaml`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hub => "hub",
            Self::Repo => "repo",
        }
    }
}

impl TryFrom<&str> for DocsRole {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        match text {
            "hub" => Ok(Self::Hub),
            "repo" => Ok(Self::Repo),
            _ => Err(DocsRefusal::Role),
        }
    }
}
