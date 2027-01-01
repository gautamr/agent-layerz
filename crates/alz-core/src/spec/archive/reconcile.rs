//! Step 3 of archive (spec §9.6 "Archive" 3): each MODIFIED and REMOVED block is compared with the
//! block as it was at its `Based on` commit. The history is asked once for each pair of a living
//! file and a commit, every delta of the pair is compared, and the old text is dropped before the
//! next pair is asked.

use std::collections::BTreeMap;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::architecture_file::read_architecture;
use crate::spec::archive::delta::{ChangeDeltas, Delta};
use crate::spec::archive::file::LivingFile;
use crate::spec::archive::file::LivingKind;
use crate::spec::archive::history::{AtCommit, History, HistoryFailure};
use crate::spec::archive::living::LivingFiles;
use crate::spec::archive::needs::Need;
use crate::spec::archive::text::{Doc, Span};
use crate::spec::finding::{Finding, Problem};
use crate::spec::names::KebabName;
use crate::spec::rule::Rule;
use crate::spec::spec_file::read_spec;
use crate::untrusted_text::Stripped;

/// The index of the heading of each block of an old text that the lint's parser reads, by id; the
/// first one of an id that stands twice.
fn old_headings(kind: LivingKind, doc: &Doc<'_>) -> BTreeMap<String, usize> {
    let starts: Vec<(String, usize)> = match kind {
        LivingKind::Spec => read_spec(doc.lines())
            .blocks
            .into_iter()
            .map(|block| (block.id.to_string(), line_index(block.line)))
            .collect(),
        LivingKind::Architecture => read_architecture(doc.scanned())
            .architecture
            .elements
            .into_iter()
            .map(|element| (element.id.to_string(), line_index(element.line)))
            .collect(),
    };
    starts
        .into_iter()
        .fold(BTreeMap::new(), |mut found, (id, line)| {
            found.entry(id).or_insert(line);
            found
        })
}

fn line_index(line: std::num::NonZeroU32) -> usize {
    usize::try_from(line.get().saturating_sub(1)).unwrap_or(usize::MAX)
}

/// The lines of the content of the block at `heading`, each without its line end.
fn content<'t>(doc: &Doc<'t>, boundaries: &[usize], heading: usize) -> Vec<&'t str> {
    let span = Span::of(doc, boundaries, heading);
    span.content()
        .filter_map(|index| doc.line(index))
        .map(|line| line.text)
        .collect()
}

fn conflict(change: &KebabName, delta: &Delta) -> Finding {
    let (rule, rebase) = match delta.file().kind() {
        LivingKind::Spec => (
            Rule::ArchiveConflict,
            " after its Based on commit; rebase the delta",
        ),
        LivingKind::Architecture => (
            Rule::ElementConflict,
            " after its Based on commit; rebase the design",
        ),
    };
    Finding::new(
        &delta.source().path(change),
        Problem::at(
            delta.heading(),
            rule,
            Message::new(MessagePart::printable(delta.id()))
                .then(" changed in ")
                .then(Stripped::from_untrusted(&delta.file().path_text()))
                .then(rebase),
        ),
    )
}

fn unreadable(change: &KebabName, delta: &Delta) -> Option<Finding> {
    delta.based_on().map(|based_on| {
        Finding::new(
            &delta.source().path(change),
            Problem::at(
                based_on.line,
                Rule::BasedOnUnreadable,
                Message::new("git cannot read ")
                    .then(Stripped::from_untrusted(&delta.file().path_text()))
                    .then(" at the Based on commit"),
            ),
        )
    })
}

/// A living file as it is now, scanned once: its lines and the headings of level 1 to 3.
struct Now<'t> {
    doc: Doc<'t>,
    boundaries: Vec<usize>,
    headings: &'t BTreeMap<String, usize>,
}

/// Whether the block of `delta` is the same now as in the old text. A block that the old text lacks,
/// or that the file lacks now, is not.
fn same_block(
    delta: &Delta,
    now: Option<&Now<'_>>,
    old: &Doc<'_>,
    old_boundaries: &[usize],
    old_at: &BTreeMap<String, usize>,
) -> bool {
    let (Some(now), Some(before)) = (now, old_at.get(delta.id().as_str())) else {
        return false;
    };
    let Some(at) = now.headings.get(delta.id().as_str()) else {
        return false;
    };
    content(&now.doc, &now.boundaries, *at) == content(old, old_boundaries, *before)
}

/// Compares every delta of every pair with the history. The findings are SPEC301, SPEC302 and
/// SPEC304, each at a line of `deltas.md` or `design.md`.
///
/// # Errors
///
/// [`HistoryFailure`] when the history cannot be read at all.
pub(super) fn reconcile(
    history: &mut impl History,
    change: &KebabName,
    deltas: &ChangeDeltas,
    needs: &[Need],
    living: &LivingFiles,
) -> Result<Vec<Finding>, HistoryFailure> {
    let scanned: BTreeMap<&LivingFile, Now<'_>> = living
        .iter()
        .filter_map(|(file, found)| found.as_ref().map(|found| (file, found)))
        .map(|(file, found)| {
            let doc = Doc::of(&found.text, file.kind().bounded());
            let boundaries = doc.headings_up_to(3);
            (
                file,
                Now {
                    doc,
                    boundaries,
                    headings: &found.headings,
                },
            )
        })
        .collect();
    let mut findings = Vec::new();
    for need in needs {
        let members = need
            .deltas
            .iter()
            .filter_map(|index| deltas.items.get(*index));
        match history.file_at(&need.commit, &need.file)? {
            AtCommit::Unavailable(_) => {
                findings.extend(members.filter_map(|delta| unreadable(change, delta)));
            }
            AtCommit::Text(old) => {
                let old_doc = Doc::of(&old, need.file.kind().bounded());
                let old_boundaries = old_doc.headings_up_to(3);
                let old_at = old_headings(need.file.kind(), &old_doc);
                let now = scanned.get(&need.file);
                findings.extend(
                    members
                        .filter(|delta| !same_block(delta, now, &old_doc, &old_boundaries, &old_at))
                        .map(|delta| conflict(change, delta)),
                );
            }
        }
    }
    Ok(findings)
}
