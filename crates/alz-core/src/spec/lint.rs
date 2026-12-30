//! `alz spec lint` (spec §9.6, §10): walks the store, reads each file once, runs the rules of each
//! file and the rules that compare files, and returns the findings in their fixed order.

use thiserror::Error;

use crate::spec::cross::{compare, gate_rules};
use crate::spec::finding::Finding;
use crate::spec::names::KebabName;
use crate::spec::source::{SourceFailure, SpecSource};
use crate::spec::survey::survey;

/// A gate of the workflow (spec §7.15), in their order. Lint adds its rules from `spec` on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Gate {
    /// Sources ready.
    Sources,
    /// Spec ready.
    Spec,
    /// Contract ready.
    Contract,
    /// Plan ready.
    Plan,
    /// Build.
    Build,
    /// Verified.
    Verify,
    /// Released.
    Release,
}

/// What a run of lint is asked to check.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LintOptions {
    /// Limits the run to one open change.
    pub change: Option<KebabName>,
    /// Adds the rules of this gate and of each gate before it; used only with a change.
    pub gate: Option<Gate>,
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
fn ordered(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|a, b| a.key().cmp(&b.key()));
    findings.dedup_by(|later, earlier| later.key() == earlier.key());
    findings
}

/// Whether a finding belongs to a run limited to `change`: the change's own files, the README the
/// contexts come from, and the entry limit.
fn in_scope(finding: &Finding, change: &KebabName) -> bool {
    let folder = format!("specs/changes/{change}/");
    finding.path().starts_with(&folder)
        || finding.path() == "specs/README.md"
        || finding.path() == "specs/"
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
    if let Some(change) = &options.change
        && !store.changes.contains_key(change)
    {
        return Err(LintError::NoSuchChange(change.clone()));
    }
    let gate = options
        .change
        .as_ref()
        .zip(options.gate)
        .map_or_else(Vec::new, |(change, gate)| gate_rules(store, change, gate));
    let all = surveyed
        .findings
        .iter()
        .cloned()
        .chain(compare(store))
        .collect::<Vec<_>>();
    let scoped = match &options.change {
        Some(change) => all
            .into_iter()
            .filter(|finding| in_scope(finding, change))
            .collect(),
        None => all,
    };
    let open_markers = store
        .open_markers
        .iter()
        .filter(|(path, _)| {
            options
                .change
                .as_ref()
                .is_none_or(|change| path.starts_with(&format!("specs/changes/{change}/")))
        })
        .map(|(path, lines)| (path.clone(), lines.len()))
        .collect();
    Ok(Report {
        findings: ordered(scoped.into_iter().chain(gate).collect()),
        files_read: surveyed.files_read,
        open_markers,
    })
}
