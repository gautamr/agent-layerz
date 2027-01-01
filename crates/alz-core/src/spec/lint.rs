//! `alz spec lint` (spec §9.6, §10): walks the store, reads each file once, runs the rules of each
//! file and the rules that compare files, and returns the findings in their fixed order.

use thiserror::Error;

use crate::spec::cross::{compare, gate_rules};
use crate::spec::finding::Finding;
use crate::spec::names::KebabName;
use crate::spec::source::{SourceFailure, SpecSource};
use crate::spec::survey::{Surveyed, survey};
use crate::workflow::Gate;

/// The part of the store a run is limited to: one open change, and the rules of a gate for it. A
/// gate exists only with a change, so the two are one value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Scope {
    /// The open change.
    pub change: KebabName,
    /// Adds the rules of this gate and of each gate before it.
    pub gate: Option<Gate>,
}

/// What a run of lint is asked to check.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LintOptions {
    /// Limits the run to one open change; without it the whole store is checked.
    pub scope: Option<Scope>,
    /// Also lists and reads the hidden scenarios.
    pub scenarios: bool,
}

/// Why a run could not say what the store holds.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LintError {
    /// `--change` names no open change of the store.
    #[error("no open change {0} in specs/changes/")]
    NoSuchChange(KebabName),
    /// The operating system failed while the store was read.
    #[error(transparent)]
    Unreadable(#[from] SourceFailure),
}

/// What a run found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    findings: Vec<Finding>,
    files_read: usize,
    open_markers: Vec<(String, usize)>,
}

impl Report {
    /// The findings, sorted by printed path, then line (none first), then rule, each at most once.
    #[must_use]
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    /// How many files were read.
    #[must_use]
    pub const fn files_read(&self) -> usize {
        self.files_read
    }

    /// The open clarification markers of each file that has any, by path.
    #[must_use]
    pub fn open_markers(&self) -> &[(String, usize)] {
        &self.open_markers
    }
}

/// Sorts findings by path, line and rule and keeps the first of each (path, line, rule).
pub(super) fn ordered(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| a.key().cmp(&b.key()));
    findings.dedup_by(|later, earlier| later.key() == earlier.key());
    findings
}

/// Whether a finding belongs to a run limited to `change`: the change's own files, the README the
/// contexts come from, and the entry limit; and, for a file or entry that could not be read or is
/// not part of the layout (SPEC102 and SPEC901 to SPEC904), every path but the files of another open
/// change other than its `deltas.md` and `design.md`, because a rule of the change may need that file
/// and cannot be decided without it (spec §9.6 "Read limits").
fn in_scope(finding: &Finding, change: &KebabName) -> bool {
    let folder = format!("specs/changes/{change}/");
    let path = finding.path();
    path.starts_with(&folder)
        || path == "specs/README.md"
        || path == "specs/"
        || (finding.rule().is_unread_or_stray() && !in_another_change(path, change))
}

/// Whether `path` is a file of another open change that no rule of `change` needs: its `deltas.md`
/// is needed (SPEC112 compares the ids of every open change) and so is its `design.md` (SPEC182
/// compares the element ids of every open change), the rest of its folder is not.
fn in_another_change(path: &str, change: &KebabName) -> bool {
    path.strip_prefix("specs/changes/")
        .and_then(|rest| rest.split_once('/'))
        .is_some_and(|(name, inside)| {
            // A folder is shown with a trailing slash; a folder named `design.md` is that file's
            // finding all the same.
            let inside = inside.strip_suffix('/').unwrap_or(inside);
            name != change.as_str()
                && !inside.is_empty()
                && inside != "deltas.md"
                && inside != "design.md"
        })
}

/// Every rule on the whole store and, for `change`, the rules that `gate` adds: what step 1 of
/// `alz spec archive` runs (spec §9.6 "Archive" 1). The findings are ordered and each is kept once.
pub(super) fn whole_store_at_gate(
    surveyed: &Surveyed,
    change: &KebabName,
    gate: Gate,
) -> Vec<Finding> {
    let store = &surveyed.store;
    ordered(
        surveyed
            .findings
            .iter()
            .cloned()
            .chain(compare(store))
            .chain(gate_rules(store, change, gate))
            .collect(),
    )
}

/// Runs the lint over the store that `source` reads.
///
/// # Errors
///
/// [`LintError::NoSuchChange`] when `options.change` names no open change, and
/// [`LintError::Unreadable`] when the operating system fails.
pub fn lint(source: &mut impl SpecSource, options: &LintOptions) -> Result<Report, LintError> {
    let surveyed = survey(source, options.scenarios)?;
    let store = &surveyed.store;
    if let Some(scope) = &options.scope
        && !store.changes.contains_key(&scope.change)
    {
        return Err(LintError::NoSuchChange(scope.change.clone()));
    }
    let gate = options
        .scope
        .as_ref()
        .and_then(|scope| {
            scope
                .gate
                .map(|gate| gate_rules(store, &scope.change, gate))
        })
        .unwrap_or_default();
    let all = surveyed
        .findings
        .iter()
        .cloned()
        .chain(compare(store))
        .collect::<Vec<_>>();
    let scoped = match &options.scope {
        Some(scope) => all
            .into_iter()
            .filter(|finding| in_scope(finding, &scope.change))
            .collect(),
        None => all,
    };
    let open_markers = store
        .open_markers
        .iter()
        .filter(|(path, _)| {
            options
                .scope
                .as_ref()
                .is_none_or(|scope| path.starts_with(&format!("specs/changes/{}/", scope.change)))
        })
        .map(|(path, lines)| (path.clone(), lines.len()))
        .collect();
    Ok(Report {
        findings: ordered(scoped.into_iter().chain(gate).collect()),
        files_read: surveyed.files_read,
        open_markers,
    })
}
