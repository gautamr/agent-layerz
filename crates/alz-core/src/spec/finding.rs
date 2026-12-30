//! A finding of a spec command (spec §9.6 "Findings"): where, which rule and what to say. It holds
//! no text of a file, only rule ids, line numbers, paths and ids that passed their grammars.

use std::num::NonZeroU32;

use crate::diagnostic::{Code, Diagnostic, Message, Where};
use crate::spec::rule::Rule;
use crate::untrusted_text::Stripped;

/// A problem found in one file, before the file's path is attached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    line: Option<NonZeroU32>,
    rule: Rule,
    message: Message,
}

impl Problem {
    /// A problem at a line.
    #[must_use]
    pub const fn at(line: NonZeroU32, rule: Rule, message: Message) -> Self {
        Self {
            line: Some(line),
            rule,
            message,
        }
    }

    /// A problem with the whole file or folder.
    #[must_use]
    pub const fn whole(rule: Rule, message: Message) -> Self {
        Self {
            line: None,
            rule,
            message,
        }
    }

    /// The line, when the problem is about one.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        self.line
    }

    /// The rule that found it.
    #[must_use]
    pub const fn rule(&self) -> Rule {
        self.rule
    }
}

/// A [`Problem`] in a file or folder of the repository. The path is the path from the repository
/// root with `/` between segments, stripped (class 1 of §10.1); a folder's ends in `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    path: String,
    problem: Problem,
}

impl Finding {
    /// The problem in the file at `path`.
    #[must_use]
    pub fn new(path: &str, problem: Problem) -> Self {
        Self {
            path: Stripped::from_untrusted(path).into_string(),
            problem,
        }
    }

    /// The printed path.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// The line, when the finding is about one.
    #[must_use]
    pub const fn line(&self) -> Option<NonZeroU32> {
        self.problem.line
    }

    /// The rule that found it.
    #[must_use]
    pub const fn rule(&self) -> Rule {
        self.problem.rule
    }

    /// What orders findings and keeps one for each: the printed path, the line (none first) and the
    /// rule.
    pub(crate) fn key(&self) -> (&str, Option<NonZeroU32>, Rule) {
        (&self.path, self.problem.line, self.problem.rule)
    }

    /// The finding as the error `spec`: `<path>:<line>: <rule> <message>` or `<path>: <rule>
    /// <message>`.
    #[must_use]
    pub fn into_diagnostic(self) -> Diagnostic {
        let path = Stripped::from_untrusted(&self.path);
        let at = self.problem.line.map_or_else(
            || Where::repository_file(path.clone()),
            |line| Where::repository_line(path.clone(), line),
        );
        Diagnostic::error(
            Code::Spec,
            Some(at),
            Message::new(self.problem.rule.as_str())
                .then(" ")
                .and(self.problem.message),
        )
    }
}
