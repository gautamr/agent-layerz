//! The rules applied to what the walk found, one entry at a time (spec §9.5).

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message, Where};
use crate::docs_check::allow::covers;
use crate::docs_check::entry::{Contents, DocText, Entry, Origin, What};
use crate::docs_check::finding::{Finding, Key};
use crate::docs_check::front_matter::{Verdict, judge};
use crate::docs_check::lines::{Breach, Reads, breaches, lines_of};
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
            unused_allow: (0..allow.len()).filter(|at| !used.contains(at)).collect(),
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

    /// The findings as errors, in order, then a warning for each `allow` entry that kept nothing
    /// back, in the order of the manifest.
    #[must_use]
    pub fn diagnostics(&self) -> Diagnostics {
        self.findings
            .iter()
            .cloned()
            .map(Finding::into_diagnostic)
            .chain(self.unused_allow.iter().map(|at| {
                Diagnostic::warning(
                    Code::Docs,
                    Some(Where::repository_file(Stripped::from_untrusted(
                        "layer.yaml",
                    ))),
                    Message::new("docs.allow[")
                        .then(*at)
                        .then("] matches no finding; remove it"),
                )
            }))
            .fold(Diagnostics::new(), Diagnostics::with)
    }
}

// ---- the rules of one entry ----

fn rules_of(section: &DocsSection, scope: &Scope, entry: &Entry) -> (Vec<Finding>, usize) {
    let board = board(entry);
    if scope.excludes(entry.path()) {
        return (board, 0);
    }
    let (rest, read) = match entry.what() {
        What::Link => (
            vec![Finding::of_file(
                entry.path(),
                None,
                RuleId::Link,
                Message::new("a link; the docs check does not follow links"),
            )],
            0,
        ),
        What::Folder => (evidence(entry), 0),
        What::Unreadable => (vec![Finding::unreadable(entry.path())], 0),
        What::Other => (Vec::new(), 0),
        What::File(contents) => file(section, entry, contents),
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
    let text = Message::new("a task board belongs on the hub");
    vec![match entry.what() {
        What::Folder => Finding::of_folder(entry.path(), RuleId::TaskBoard, text),
        What::Link | What::Other | What::Unreadable | What::File(_) => {
            Finding::of_file(entry.path(), None, RuleId::TaskBoard, text)
        }
    }]
}

/// DOC105: an evidence or audit folder.
fn evidence(entry: &Entry) -> Vec<Finding> {
    names::is_evidence_folder(entry.name())
        .then(|| {
            Finding::of_folder(
                entry.path(),
                RuleId::EvidenceFolder,
                Message::new("an evidence or audit folder; evidence belongs on the hub"),
            )
        })
        .into_iter()
        .collect()
}

/// The rules of a regular file, and whether it was read as a doc.
fn file(section: &DocsSection, entry: &Entry, contents: &Contents) -> (Vec<Finding>, usize) {
    match contents {
        Contents::Doc(DocText::TooLarge) => (
            vec![Finding::of_file(
                entry.path(),
                None,
                RuleId::OverLimit,
                Message::new("larger than 1 MiB; not read"),
            )],
            0,
        ),
        Contents::Doc(DocText::NotUtf8) => (
            vec![Finding::of_file(
                entry.path(),
                None,
                RuleId::NotUtf8,
                Message::new("not valid UTF-8; not read"),
            )],
            0,
        ),
        Contents::Doc(DocText::Text(text)) => (doc(section, entry, text), 1),
        Contents::Head(head) => (
            raw_source_of(
                entry,
                raw_source::by_name(entry.path()).or_else(|| raw_source::by_content(head)),
            ),
            0,
        ),
        Contents::NotRead => (raw_source_of(entry, raw_source::by_name(entry.path())), 0),
    }
}

/// DOC106.
fn raw_source_of(entry: &Entry, kind: Option<raw_source::Kind>) -> Vec<Finding> {
    if is_doc(entry.path()) {
        return Vec::new();
    }
    kind.map(|kind| {
        Finding::of_file(
            entry.path(),
            None,
            RuleId::RawSource,
            Message::new("a raw source (")
                .then(kind.label())
                .then("); keep it in the ignored sources folder or on the hub"),
        )
    })
    .into_iter()
    .collect()
}

/// DOC102 to DOC104, and DOC107 and DOC108 for a doc in a doc folder.
fn doc(section: &DocsSection, entry: &Entry, text: &str) -> Vec<Finding> {
    let lines = lines_of(text);
    let reads = if entry.origin() == Origin::Root && entry.path().eq_ignore_ascii_case(CHANGELOG) {
        Reads::ExceptHeadings
    } else {
        Reads::All
    };
    let by_line = breaches(&lines, section.history_ids(), reads)
        .into_iter()
        .map(|found| match found.breach {
            Breach::TaskId(template) => Finding::of_file(
                entry.path(),
                Some(found.line),
                RuleId::TaskHistoryId,
                Message::new("names a task by the history id ")
                    .then(Stripped::from_untrusted(&template))
                    .then("; point to one decision or story with the front matter ref"),
            ),
            Breach::Narration => Finding::of_file(
                entry.path(),
                Some(found.line),
                RuleId::MoveOrReviewNarration,
                Message::new("narrates a move or a review; that history belongs on the hub"),
            ),
            Breach::HistoryHeading => Finding::of_file(
                entry.path(),
                Some(found.line),
                RuleId::HistoryHeading,
                Message::new("a changelog or history section; that history belongs on the hub"),
            ),
        });
    let front: Vec<Finding> = if entry.origin() == Origin::DocFolder {
        front_matter(section, entry, &lines)
    } else {
        Vec::new()
    };
    by_line.chain(front).collect()
}

fn front_matter(section: &DocsSection, entry: &Entry, lines: &[&str]) -> Vec<Finding> {
    match judge(lines, section.front_matter_keys()) {
        Verdict::Valid => Vec::new(),
        Verdict::Absent => vec![Finding::of_file(
            entry.path(),
            Some(std::num::NonZeroU32::MIN),
            RuleId::NoFrontMatter,
            Message::new("no front matter; add created, last-reviewed and owner"),
        )],
        Verdict::Invalid(problems) => problems
            .into_iter()
            .map(|problem| {
                Finding::of_file(
                    entry.path(),
                    Some(problem.line),
                    RuleId::InvalidFrontMatter,
                    problem.message,
                )
            })
            .collect(),
    }
}
