//! The history id templates of the `docs` section (spec §9.5 "History ids").

use crate::stack::docs::refusal::DocsRefusal;

const PLACEHOLDER: &str = "<n>";

/// A template `<prefix><n>` for the ids that name a task: a prefix of 1 to 32 characters, each an
/// ASCII letter, digit, `-`, `_`, `.`, `#` or `/`, then the placeholder `<n>` once, at the end. It is
/// text, never a regular expression: no pattern is built from it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HistoryTemplate {
    prefix: String,
}

impl HistoryTemplate {
    /// `task-<n>`, the id of a Backlog.md task with the default prefix, which is always a template.
    #[must_use]
    pub fn task() -> Self {
        Self {
            prefix: "task-".to_owned(),
        }
    }

    /// The prefix, as written.
    #[must_use]
    pub fn prefix(&self) -> &str {
        &self.prefix
    }

    /// The template as written, such as `T-<n>`.
    #[must_use]
    pub fn text(&self) -> String {
        format!("{}{PLACEHOLDER}", self.prefix)
    }

    /// The key two templates share when they match the same ids: templates match ignoring ASCII
    /// case.
    #[must_use]
    pub fn matching_key(&self) -> String {
        self.prefix.to_ascii_lowercase()
    }
}

impl TryFrom<&str> for HistoryTemplate {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        text.strip_suffix(PLACEHOLDER)
            .filter(|prefix| {
                (1..=32).contains(&prefix.len())
                    && prefix.chars().all(|character| {
                        character.is_ascii_alphanumeric() || "-_.#/".contains(character)
                    })
            })
            .map(|prefix| Self {
                prefix: prefix.to_owned(),
            })
            .ok_or(DocsRefusal::HistoryTemplate)
    }
}
