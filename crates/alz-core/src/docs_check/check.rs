//! The rules applied to what the walk found, one entry at a time (spec §9.5).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message, Where};
use crate::docs_check::allow::covers;
use crate::docs_check::entry::{Contents, DocText, Entry, Origin, What};
use crate::docs_check::finding::{Finding, Key, Said, Subject};
use crate::docs_check::front_matter::{Verdict, judge};
use crate::docs_check::lines::{Breach, Found, Reads, breaches, lines_of};
use crate::docs_check::scope::{Scope, is_doc};
use crate::docs_check::{names, raw_source};
use crate::stack::docs::{DocsSection, RuleId};
use crate::untrusted_text::Stripped;

/// `CHANGELOG.md` directly in the root, compared ignoring ASCII case: a changelog by nature, so
/// DOC104 does not read it.
const CHANGELOG: &str = "changelog.md";

/// A run of the check: the section it applies and the findings so far. It folds over the entries
/// of the walk, so a run holds the findings and never the docs.
#[derive(Debug)]
pub struct Check<'a> {
    section: &'a DocsSection,
    scope: &'a Scope,
    found: BTreeMap<Key, Finding>,
    files_read: usize,
}

impl<'a> Check<'a> {
    /// A run that has seen nothing.
    #[must_use]
    pub const fn new(section: &'a DocsSection, scope: &'a Scope) -> Self {
        Self {
            section,
            scope,
            found: BTreeMap::new(),
            files_read: 0,
        }
    }

    /// The run after `entry`: the findings of every rule that reads it.
    #[must_use]
    pub fn see(self, entry: &Entry) -> Self {
        let (findings, read) = rules_of(self.section, self.scope, entry);
        Self {
            found: findings.into_iter().fold(self.found, |mut found, finding| {
                found.entry(finding.key()).or_insert(finding);
                found
            }),
            files_read: self.files_read.saturating_add(read),
            ..self
        }
    }

    /// The outcome: the findings that no `allow` entry keeps back, sorted by printed path, then
    /// line (none first), then rule, and the entries that kept nothing back.
    #[must_use]
    pub fn finish(self) -> Outcome {
        let allow = self.section.allow();
        let (allowed, reported): (Vec<_>, Vec<_>) = self
            .found
            .into_values()
            .partition(|finding| allow.iter().any(|entry| covers(entry, finding)));
        let scope = self.scope;
        let used: BTreeSet<usize> = allowed
            .iter()
            .flat_map(|finding| {
                allow
                    .iter()
                    .enumerate()
                    .filter(|(_, entry)| covers(entry, finding))
                    .map(|(at, _)| at)
            })
            .collect();
        Outcome {
            findings: reported,
            unused_allow: allow
                .iter()
                .enumerate()
                .filter(|(at, entry)| {
                    !used.contains(at) && entry.rules().iter().any(|rule| scope.runs(*rule))
                })
                .map(|(at, _)| at)
                .collect(),
            files_read: self.files_read,
        }
    }
}

/// What a run came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    findings: Vec<Finding>,
    unused_allow: Vec<usize>,
    files_read: usize,
}

impl Outcome {
    /// The findings to report, in the order of §9.5 "Findings".
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// How many docs were read as text.
    #[must_use]
    pub const fn files_read(&self) -> usize {
        self.files_read
    }

    /// The findings as errors, in order, then the warnings. It holds every finding as a
    /// diagnostic at once; the command prints the findings one by one instead (`Finding`'s
    /// `Display`), with the same bytes.
    #[must_use]
    pub fn diagnostics(&self) -> Diagnostics {
        self.findings
            .iter()
            .cloned()
            .map(Finding::into_diagnostic)
            .fold(Diagnostics::new(), Diagnostics::with)
            .merge(self.warnings())
    }

    /// A warning for each `allow` entry that kept nothing back, in the order of the manifest.
    #[must_use]
    pub fn warnings(&self) -> Diagnostics {
        self.unused_allow
            .iter()
            .map(|at| {
                Diagnostic::warning(
                    Code::Docs,
                    Some(Where::repository_file(Stripped::from_untrusted(
                        "layer.yaml",
                    ))),
                    Message::new("docs.allow[")
                        .then(*at)
                        .then("] matches no finding; remove it"),
                )
            })
            .fold(Diagnostics::new(), Diagnostics::with)
    }
}

// ---- the rules of one entry ----

fn rules_of(section: &DocsSection, scope: &Scope, entry: &Entry) -> (Vec<Finding>, usize) {
    let board = board(entry);
    if scope.excludes(entry.path()) {
        return (board, 0);
    }
    let file = Subject::file(entry.path());
    let (rest, read) = match entry.what() {
        What::Link => (
            vec![Finding::new(
                &file,
                None,
                RuleId::Link,
                &Said::new(Message::new("a link; the docs check does not follow links")),
            )],
            0,
        ),
        What::Folder => (evidence(entry), 0),
        What::Unreadable => (
            vec![Finding::new(
                &file,
                None,
                RuleId::Unreadable,
                &Said::new(Message::new("cannot be read")),
            )],
            0,
        ),
        What::Other => (Vec::new(), 0),
        What::File(contents) => self::file(section, entry, &file, contents),
    };
    (board.into_iter().chain(rest).collect(), read)
}

/// DOC101: a task board in the root. It is not left out by `docs.ignore`.
fn board(entry: &Entry) -> Vec<Finding> {
    let in_root = entry.origin() == Origin::Root;
    let found = match entry.what() {
        What::Folder => in_root && names::is_board_folder(entry.name()),
        What::File(_) => in_root && names::is_board_file(entry.name()),
        What::Link | What::Other | What::Unreadable => false,
    };
    if !found {
        return Vec::new();
    }
    let subject = match entry.what() {
        What::Folder => Subject::folder(entry.path()),
        What::Link | What::Other | What::Unreadable | What::File(_) => Subject::file(entry.path()),
    };
    vec![Finding::new(
        &subject,
        None,
        RuleId::TaskBoard,
        &Said::new(Message::new("a task board belongs on the hub")),
    )]
}

/// DOC105: an evidence or audit folder.
fn evidence(entry: &Entry) -> Vec<Finding> {
    names::is_evidence_folder(entry.name())
        .then(|| {
            Finding::new(
                &Subject::folder(entry.path()),
                None,
                RuleId::EvidenceFolder,
                &Said::new(Message::new(
                    "an evidence or audit folder; evidence belongs on the hub",
                )),
            )
        })
        .into_iter()
        .collect()
}

/// The rules of a regular file, and whether it was read as a doc.
fn file(
    section: &DocsSection,
    entry: &Entry,
    subject: &Subject,
    contents: &Contents,
) -> (Vec<Finding>, usize) {
    match contents {
        Contents::Doc(DocText::TooLarge) => (
            vec![Finding::new(
                subject,
                None,
                RuleId::OverLimit,
                &Said::new(Message::new("larger than 1 MiB; not read")),
            )],
            0,
        ),
        Contents::Doc(DocText::NotUtf8) => (
            vec![Finding::new(
                subject,
                None,
                RuleId::NotUtf8,
                &Said::new(Message::new("not valid UTF-8; not read")),
            )],
            0,
        ),
        Contents::Doc(DocText::Text(text)) => (doc(section, entry, subject, text), 1),
        Contents::Head(head) => (
            raw_source_of(
                entry,
                subject,
                raw_source::by_name(entry.path()).or_else(|| raw_source::by_content(head)),
            ),
            0,
        ),
        Contents::NotRead => (
            raw_source_of(entry, subject, raw_source::by_name(entry.path())),
            0,
        ),
    }
}

/// DOC106.
fn raw_source_of(entry: &Entry, subject: &Subject, kind: Option<raw_source::Kind>) -> Vec<Finding> {
    if is_doc(entry.path()) {
        return Vec::new();
    }
    kind.map(|kind| {
        Finding::new(
            subject,
            None,
            RuleId::RawSource,
            &Said::new(
                Message::new("a raw source (")
                    .then(kind.label())
                    .then("); keep it in the ignored sources folder or on the hub"),
            ),
        )
    })
    .into_iter()
    .collect()
}

/// DOC102 to DOC104, and DOC107 and DOC108 for a doc in a doc folder.
fn doc(section: &DocsSection, entry: &Entry, subject: &Subject, text: &str) -> Vec<Finding> {
    let lines = lines_of(text);
    let reads = if entry.origin() == Origin::Root && entry.path().eq_ignore_ascii_case(CHANGELOG) {
        Reads::ExceptHeadings
    } else {
        Reads::All
    };
    let found = breaches(&lines, section.history_ids(), reads);
    let by_line = lines_findings(section, subject, &found);
    let front: Vec<Finding> = if entry.origin() == Origin::DocFolder {
        front_matter(section, subject, &lines)
    } else {
        Vec::new()
    };
    by_line.into_iter().chain(front).collect()
}

/// A finding for each line that breaks a rule. The text of each kind is built once for the doc, so
/// a doc of many such lines holds each message and its path once.
fn lines_findings(section: &DocsSection, subject: &Subject, found: &[Found]) -> Vec<Finding> {
    if found.is_empty() {
        return Vec::new();
    }
    let ids: Vec<Arc<Said>> = section
        .history_ids()
        .iter()
        .map(|template| {
            Said::new(
                Message::new("names a task by the history id ")
                    .then(Stripped::from_untrusted(&template.text()))
                    .then("; point to one decision or story with the front matter ref"),
            )
        })
        .collect();
    let narration = Said::new(Message::new(
        "narrates a move or a review; that history belongs on the hub",
    ));
    let heading = Said::new(Message::new(
        "a changelog or history section; that history belongs on the hub",
    ));
    found
        .iter()
        .filter_map(|found| {
            let (rule, said) = match found.breach {
                Breach::TaskId(at) => (RuleId::TaskHistoryId, ids.get(at)?),
                Breach::Narration => (RuleId::MoveOrReviewNarration, &narration),
                Breach::HistoryHeading => (RuleId::HistoryHeading, &heading),
            };
            Some(Finding::new(subject, Some(found.line), rule, said))
        })
        .collect()
}

fn front_matter(section: &DocsSection, subject: &Subject, lines: &[&str]) -> Vec<Finding> {
    match judge(lines, section.front_matter_keys()) {
        Verdict::Valid => Vec::new(),
        Verdict::Absent => vec![Finding::new(
            subject,
            Some(std::num::NonZeroU32::MIN),
            RuleId::NoFrontMatter,
            &Said::new(Message::new(
                "no front matter; add created, last-reviewed and owner",
            )),
        )],
        Verdict::Invalid(problems) => problems
            .into_iter()
            .map(|problem| {
                Finding::new(
                    subject,
                    Some(problem.line),
                    RuleId::InvalidFrontMatter,
                    &Said::new(problem.message),
                )
            })
            .collect(),
    }
}
