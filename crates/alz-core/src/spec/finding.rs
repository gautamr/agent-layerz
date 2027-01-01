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
    /// Whether the problem was found in the store as `alz spec archive` would leave it, so its
    /// message ends with ` after the merge` (spec §9.6 "Archive" 6).
    after_merge: bool,
}

impl Problem {
    /// A problem at a line.
    #[must_use]
    pub const fn at(line: NonZeroU32, rule: Rule, message: Message) -> Self {
        Self {
            line: Some(line),
            rule,
            message,
            after_merge: false,
        }
    }

    /// A problem with the whole file or folder.
    #[must_use]
    pub const fn whole(rule: Rule, message: Message) -> Self {
        Self {
            line: None,
            rule,
            message,
            after_merge: false,
        }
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

    /// The same finding, found in the store as the merge leaves it and moved to `path` and `line`,
    /// a path and a line that exist now: its message then ends with ` after the merge`.
    #[must_use]
    pub(crate) fn after_merge(self, path: &str, line: Option<NonZeroU32>) -> Self {
        Self {
            path: Stripped::from_untrusted(path).into_string(),
            problem: Problem {
                line,
                after_merge: true,
                ..self.problem
            },
        }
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
        self.diagnose(Diagnostic::error)
    }

    /// The finding as a note: what `alz spec archive` found in the folder of another open change,
    /// which does not refuse the archive (§9.6 "Archive" 6).
    #[must_use]
    pub fn into_note(self) -> Diagnostic {
        self.diagnose(Diagnostic::note)
    }

    /// The finding as a warning: reported, and the command goes on.
    #[must_use]
    pub fn into_warning(self) -> Diagnostic {
        self.diagnose(Diagnostic::warning)
    }

    fn diagnose(self, level: fn(Code, Option<Where>, Message) -> Diagnostic) -> Diagnostic {
        let path = Stripped::from_untrusted(&self.path);
        let at = self.problem.line.map_or_else(
            || Where::repository_file(path.clone()),
            |line| Where::repository_line(path.clone(), line),
        );
        level(Code::Spec, Some(at), {
            let message = Message::new(self.problem.rule.as_str())
                .then(" ")
                .and(self.problem.message);
            if self.problem.after_merge {
                message.then(" after the merge")
            } else {
                message
            }
        })
    }
}
