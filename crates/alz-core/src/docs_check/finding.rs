//! A finding of the documentation check (spec §9.5 "Findings").

use std::fmt;
use std::num::NonZeroU32;
use std::sync::Arc;

use crate::diagnostic::{Code, Diagnostic, Level, Message, Where};
use crate::stack::docs::RuleId;
use crate::untrusted_text::Stripped;

/// What a finding says, built once for every finding of a kind in one doc: a doc with a hundred
/// thousand lines that narrate shares one of these among all its findings.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Said {
    message: Message,
    text: Arc<str>,
}

impl Said {
    pub(super) fn new(message: Message) -> Arc<Self> {
        Arc::new(Self {
            text: Arc::from(message.to_string()),
            message,
        })
    }
}

/// The path of a finding, kept once for every finding of one entry: as the walk found it, as it is
/// printed (stripped, class 1) and, for a folder, with the `/` at its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Subject {
    path: Arc<str>,
    shown: Arc<str>,
}

impl Subject {
    /// A file, or a link or any other entry that is no folder.
    pub(super) fn file(path: &str) -> Self {
        Self::of(path.to_owned())
    }

    /// A folder: its path ends in `/`.
    pub(super) fn folder(path: &str) -> Self {
        Self::of(format!("{path}/"))
    }

    fn of(path: String) -> Self {
        Self {
            shown: Arc::from(Stripped::from_untrusted(&path).as_str()),
            path: Arc::from(path),
        }
    }
}

/// One problem the check found: where, which rule and what to say. It holds no text of a doc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// The path from the repository root, as the walk found it (a name that is not Unicode with
    /// replacement characters); a folder's path ends in `/`.
    subject: Subject,
    line: Option<NonZeroU32>,
    rule: RuleId,
    said: Arc<Said>,
}

impl fmt::Display for Finding {
    /// The line the command prints, without its line feed: `error [docs] <path>[:<line>]: <rule>
    /// <message>`. It is the text of [`into_diagnostic`](Self::into_diagnostic), written straight
    /// from the shared path and message, so printing a finding allocates nothing.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{} [{}] {}",
            Level::Error,
            Code::Docs,
            self.subject.shown
        )?;
        if let Some(line) = self.line {
            write!(formatter, ":{line}")?;
        }
        write!(formatter, ": {} {}", self.rule.as_str(), self.said.message)
    }
}

/// What orders findings and keeps one for each: the printed path, the line (none first), the rule
/// and the text of the message. It shares the allocations of the finding it belongs to.
pub(super) type Key = (Arc<str>, Option<NonZeroU32>, RuleId, Arc<str>);

impl Finding {
    /// A finding of `rule` at `subject`, or at a line of it.
    pub(super) fn new(
        subject: &Subject,
        line: Option<NonZeroU32>,
        rule: RuleId,
        said: &Arc<Said>,
    ) -> Self {
        Self {
            subject: subject.clone(),
            line,
            rule,
            said: Arc::clone(said),
        }
    }

    /// The path from the repository root; a folder's ends in `/`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.subject.path
    }

    /// The line, when the finding is about one.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        self.line
    }

    /// The rule that found it.
    #[must_use]
    pub const fn rule(&self) -> RuleId {
        self.rule
    }

    pub(super) fn key(&self) -> Key {
        (
            Arc::clone(&self.subject.shown),
            self.line,
            self.rule,
            Arc::clone(&self.said.text),
        )
    }

    /// Whether both findings hold the same allocation of the path.
    #[cfg(test)]
    pub(super) fn shares_path_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.subject.path, &other.subject.path)
    }

    /// The finding as the error `docs`: `<path>:<line>: <rule> <message>` or `<path>: <rule>
    /// <message>`.
    #[must_use]
    pub fn into_diagnostic(self) -> Diagnostic {
        let path = Stripped::from_untrusted(&self.subject.path);
        let at = self.line.map_or_else(
            || Where::repository_file(path.clone()),
            |line| Where::repository_line(path.clone(), line),
        );
        Diagnostic::error(
            Code::Docs,
            Some(at),
            Message::new(self.rule.as_str())
                .then(" ")
                .and(self.said.message.clone()),
        )
    }
}
