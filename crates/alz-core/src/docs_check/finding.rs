//! A finding of the documentation check (spec §9.5 "Findings").

use std::num::NonZeroU32;

use crate::diagnostic::{Code, Diagnostic, Message, Where};
use crate::stack::docs::RuleId;
use crate::untrusted_text::Stripped;

/// One problem the check found: where, which rule and what to say. It holds no text of a doc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The path from the repository root, as the walk found it (a name that is not Unicode with
    /// replacement characters); a folder's path ends in `/`.
    path: String,
    line: Option<NonZeroU32>,
    /// `None` for an entry the operating system would not let alz read, which no rule names.
    rule: Option<RuleId>,
    message: Message,
}

/// What orders findings and keeps one for each: the printed path, the line (none first) and the
/// rule.
pub(super) type Key = (String, Option<NonZeroU32>, Option<RuleId>);

impl Finding {
    /// A finding of `rule` on a file at `path`, or on a line of it.
    pub(super) fn of_file(
        path: &str,
        line: Option<NonZeroU32>,
        rule: RuleId,
        message: Message,
    ) -> Self {
        Self {
            path: path.to_owned(),
            line,
            rule: Some(rule),
            message,
        }
    }

    /// A finding of `rule` on a folder at `path`.
    pub(super) fn of_folder(path: &str, rule: RuleId, message: Message) -> Self {
        Self {
            path: format!("{path}/"),
            line: None,
            rule: Some(rule),
            message,
        }
    }

    /// An entry that cannot be read.
    pub(super) fn unreadable(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            line: None,
            rule: None,
            message: Message::new("cannot be read"),
        }
    }

    /// The path from the repository root; a folder's ends in `/`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The line, when the finding is about one.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        self.line
    }

    /// The rule, when a rule of the catalogue found it.
    #[must_use]
    pub const fn rule(&self) -> Option<RuleId> {
        self.rule
    }

    pub(super) fn key(&self) -> Key {
        (
            Stripped::from_untrusted(&self.path).as_str().to_owned(),
            self.line,
            self.rule,
        )
    }

    /// The finding as the error `docs`: `<path>:<line>: <rule> <message>` or `<path>: <rule>
    /// <message>`.
    #[must_use]
    pub fn into_diagnostic(self) -> Diagnostic {
        let path = Stripped::from_untrusted(&self.path);
        let at = self.line.map_or_else(
            || Where::repository_file(path.clone()),
            |line| Where::repository_line(path.clone(), line),
        );
        let message = match self.rule {
            Some(rule) => Message::new(rule.as_str()).then(" ").and(self.message),
            None => self.message,
        };
        Diagnostic::error(Code::Docs, Some(at), message)
    }
}
