//! SPEC305 (spec §9.6 "Archive" 6): a merged file is read back with the lint's parser and must hold
//! exactly the planned blocks in their order; the content of each block must be its planned text;
//! each line outside the spans the merge touched must be inside fenced code exactly when it was
//! before; and every fenced code block that a merged block opens must close inside that block.

use crate::diagnostic::Message;
use crate::spec::architecture_file::read_architecture;
use crate::spec::archive::file::LivingKind;
use crate::spec::archive::merge::{Expect, Merged, Planned};
use crate::spec::archive::origin::LineOrigin;
use crate::spec::archive::text::{Doc, Span};
use crate::spec::finding::{Finding, Problem};
use crate::spec::lines::scan;
use crate::spec::rule::Rule;
use crate::spec::spec_file::read_spec;
use crate::untrusted_text::Stripped;

/// The id and the heading line index of each block that the lint's parser reads in the merged text.
fn read_blocks(kind: LivingKind, doc: &Doc<'_>) -> Vec<(String, usize)> {
    let index = |line: std::num::NonZeroU32| {
        usize::try_from(line.get().saturating_sub(1)).unwrap_or(usize::MAX)
    };
    match kind {
        LivingKind::Spec => read_spec(doc.lines())
            .blocks
            .into_iter()
            .map(|block| (block.id.to_string(), index(block.line)))
            .collect(),
        LivingKind::Architecture => read_architecture(doc.scanned())
            .architecture
            .elements
            .into_iter()
            .map(|element| (element.id.to_string(), index(element.line)))
            .collect(),
    }
}

/// Two contents are the same bytes, but for the line feed that a last line at the end of a file may
/// or may not have.
fn same_bytes(left: &str, right: &str) -> bool {
    left.strip_suffix('\n').unwrap_or(left) == right.strip_suffix('\n').unwrap_or(right)
}

/// The text a planned block must have.
fn expected<'m>(merged: &'m Merged, planned: &'m Planned) -> Option<&'m str> {
    match &planned.expect {
        Expect::Text(text) => Some(text),
        Expect::Old(range) => merged
            .before
            .as_deref()
            .and_then(|before| before.get(range.clone())),
    }
}

/// What does not read back: a block, or the file as a whole.
enum Fault {
    Block(String),
    File,
}

impl Fault {
    fn of(id: Option<String>) -> Self {
        id.map_or(Self::File, Self::Block)
    }
}

/// The first fault of the merged file: the planned block that it does not hold where the plan puts
/// it, or none when the file reads back as planned.
fn first_fault(merged: &Merged, doc: &Doc<'_>) -> Option<Fault> {
    let kind = merged.file.kind();
    let read = read_blocks(kind, doc);
    let same_ids = read.len() == merged.planned.len()
        && read
            .iter()
            .zip(&merged.planned)
            .all(|((id, _), planned)| *id == planned.id);
    if !same_ids {
        let at = read
            .iter()
            .zip(&merged.planned)
            .position(|((id, _), planned)| *id != planned.id)
            .unwrap_or(read.len().min(merged.planned.len()));
        return Some(Fault::of(
            merged
                .planned
                .get(at)
                .map(|planned| planned.id.clone())
                .or_else(|| read.get(at).map(|(id, _)| id.clone())),
        ));
    }
    let boundaries = doc.headings_up_to(3);
    let content_fault = read
        .iter()
        .zip(&merged.planned)
        .find(|((_, heading), planned)| {
            let span = Span::of(doc, &boundaries, *heading);
            !expected(merged, planned)
                .is_some_and(|text| same_bytes(doc.bytes(span.content()), text))
        })
        .map(|(_, planned)| planned.id.clone());
    if content_fault.is_some() {
        return Some(Fault::of(content_fault));
    }
    let open = merged
        .planned
        .iter()
        .find(|planned| match &planned.expect {
            Expect::Text(text) => !scan(text, None).unclosed.is_empty(),
            Expect::Old(_) => false,
        })
        .map(|planned| planned.id.clone());
    if open.is_some() {
        return Some(Fault::of(open));
    }
    let before = merged
        .before
        .as_deref()
        .map(|text| Doc::of(text, kind.bounded()));
    let changed = merged
        .origins
        .iter()
        .enumerate()
        .find(|(index, origin)| match (origin, &before) {
            (LineOrigin::Before(number), Some(old)) => {
                let then = usize::try_from(number.get().saturating_sub(1))
                    .ok()
                    .and_then(|at| old.line(at));
                then.zip(doc.line(*index))
                    .is_some_and(|(then, now)| then.fenced != now.fenced)
            }
            _ => false,
        })
        .map(|(index, _)| index);
    changed.map(|index| {
        Fault::of(
            read.iter()
                .zip(&merged.planned)
                .take_while(|((_, heading), _)| *heading <= index)
                .filter(|(_, planned)| matches!(planned.expect, Expect::Text(_)))
                .last()
                .or_else(|| read.iter().zip(&merged.planned).next())
                .map(|(_, planned)| planned.id.clone()),
        )
    })
}

/// SPEC305 for one merged file, or none when it reads back as planned.
pub(super) fn read_back(merged: &Merged) -> Option<Finding> {
    let doc = Doc::of(&merged.after, merged.file.kind().bounded());
    first_fault(merged, &doc).map(|fault| {
        let what = match fault {
            Fault::File => Message::new("the merged file"),
            Fault::Block(id) => Message::new(Stripped::from_untrusted(&id)),
        };
        Finding::new(
            &merged.file.path_text(),
            Problem::whole(
                Rule::MergeReadBack,
                what.then(
                    " does not read back where the merge puts it; a fenced code block may be left open",
                ),
            ),
        )
    })
}
