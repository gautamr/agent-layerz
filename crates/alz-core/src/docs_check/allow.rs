//! The allow-list (spec §9.5 "The allow-list").

use crate::docs_check::finding::Finding;
use crate::render::tree::fold_text;
use crate::stack::docs::{AllowEntry, RuleId};

/// Whether `entry` keeps `finding` back: it lists the finding's rule and its path is the
/// finding's path or a folder above it, compared after the case folding of §4.3.
pub(super) fn covers(entry: &AllowEntry, finding: &Finding) -> bool {
    finding.rule() != RuleId::Unreadable
        && entry.rules().contains(&finding.rule())
        && is_at_or_above(
            &entry.path().folded(),
            &fold_text(finding.path().trim_end_matches('/')),
        )
}

fn is_at_or_above(allowed: &str, path: &str) -> bool {
    path == allowed
        || path
            .strip_prefix(allowed)
            .is_some_and(|rest| rest.starts_with('/'))
}
