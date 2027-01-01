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

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::*;
    use crate::spec::archive::file::LivingFile;
    use crate::spec::names::ContextName;

    const HEAD: &str = "# orders spec\n\n## Requirements\n\n";

    fn block(n: u32, body: &str) -> String {
        format!(
            "### REQ-ORD-{n:03} Item {n}\nWhen item {n} is requested, the system shall {body}.\n\nScenario: Item {n} (REQ-ORD-{n:03})\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n"
        )
    }

    fn id(n: u32) -> String {
        format!("REQ-ORD-{n:03}")
    }

    fn planned(n: u32, text: &str) -> Planned {
        Planned {
            id: id(n),
            expect: Expect::Text(text.to_owned()),
        }
    }

    fn line(n: usize) -> NonZeroU32 {
        NonZeroU32::new(u32::try_from(n).unwrap_or(1)).expect("a line number")
    }

    /// A merged spec with `after`, whose lines all come from the merge, so that only the blocks are read
    /// back.
    fn added(before: &str, after: &str, planned: Vec<Planned>) -> Merged {
        Merged {
            file: LivingFile::new(
                ContextName::try_from("orders").expect("a context"),
                LivingKind::Spec,
            ),
            before: Some(before.to_owned()),
            after: after.to_owned(),
            origins: after.lines().map(|_| LineOrigin::Added).collect(),
            planned,
        }
    }

    fn fault(merged: &Merged) -> Option<String> {
        read_back(merged).map(|finding| finding.into_diagnostic().to_string())
    }

    /// SPEC305: a merged file that reads back as planned has no finding.
    #[test]
    fn a_file_that_reads_back_as_planned_has_no_finding() {
        let (one, two) = (block(1, "a"), block(2, "b"));
        let after = format!("{HEAD}{one}\n{two}");
        let merged = added("", &after, vec![planned(1, &one), planned(2, &two)]);
        assert_eq!(fault(&merged), None);
    }

    /// SPEC305, ids: a planned block that the file does not read back is named.
    #[test]
    fn a_planned_block_that_is_missing_from_the_read_back_is_named() {
        let (one, two) = (block(1, "a"), block(2, "b"));
        let merged = added(
            "",
            &format!("{HEAD}{one}"),
            vec![planned(1, &one), planned(2, &two)],
        );
        let text = fault(&merged).expect("a finding");
        assert!(
            text.contains("SPEC305 REQ-ORD-002 does not read back where the merge puts it"),
            "{text}"
        );
    }

    /// SPEC305, order: the same blocks in another order do not read back.
    #[test]
    fn blocks_in_another_order_do_not_read_back() {
        let (one, two) = (block(1, "a"), block(2, "b"));
        let merged = added(
            "",
            &format!("{HEAD}{two}\n{one}"),
            vec![planned(1, &one), planned(2, &two)],
        );
        assert!(fault(&merged).is_some_and(|text| text.contains("REQ-ORD-001")));
    }

    /// SPEC305, content: the same ids with another content for a block are named.
    #[test]
    fn a_block_whose_content_is_not_the_planned_text_is_named() {
        let (one, two) = (block(1, "a"), block(2, "b"));
        let other = block(2, "something else");
        let merged = added(
            "",
            &format!("{HEAD}{one}\n{other}"),
            vec![planned(1, &one), planned(2, &two)],
        );
        let text = fault(&merged).expect("a finding");
        assert!(text.contains("REQ-ORD-002"), "{text}");
    }

    /// SPEC305, content: a block that the merge keeps must read back as the bytes it had.
    #[test]
    fn a_kept_block_whose_bytes_changed_is_named() {
        let (one, two) = (block(1, "a"), block(2, "b"));
        let before = format!("{HEAD}{one}\n{two}");
        let start = HEAD.len();
        let kept = Planned {
            id: id(1),
            expect: Expect::Old(start..start.saturating_add(one.len())),
        };
        let after = format!("{HEAD}{}\n{two}", block(1, "changed"));
        let merged = added(&before, &after, vec![kept, planned(2, &two)]);
        assert!(fault(&merged).is_some_and(|text| text.contains("REQ-ORD-001")));
    }

    /// SPEC305, open fence: a merged block that opens a fence it does not close is named, even when the
    /// file reads back as planned.
    #[test]
    fn a_merged_block_that_leaves_a_fence_open_is_named() {
        let open = format!("{}```text\nnever closed\n", block(1, "a"));
        let merged = added("", &format!("{HEAD}{open}"), vec![planned(1, &open)]);
        assert!(fault(&merged).is_some_and(|text| text.contains("REQ-ORD-001")));
    }

    /// SPEC305, fenced state: a line the merge did not touch that is outside fenced code where it was
    /// inside, though the blocks read back as planned, refuses.
    #[test]
    fn an_untouched_line_whose_fenced_state_changed_refuses() {
        let body = block(1, "a");
        let before = format!("{HEAD}{body}```\nfenced\n");
        let kept = Planned {
            id: id(1),
            expect: Expect::Old(HEAD.len()..before.len()),
        };
        let unchanged = Merged {
            origins: (1..=before.lines().count())
                .map(|n| LineOrigin::Before(line(n)))
                .collect(),
            ..added(&before, &before, vec![kept])
        };
        assert_eq!(fault(&unchanged), None);
        let after = format!("{HEAD}{body}```\nhidden\n```\nfenced\n");
        let origins: Vec<LineOrigin> = (1..=12)
            .map(|n| LineOrigin::Before(line(n)))
            .chain([
                LineOrigin::Added,
                LineOrigin::Added,
                LineOrigin::Before(line(13)),
            ])
            .collect();
        let moved = Merged {
            origins,
            ..added(
                &before,
                &after,
                vec![planned(1, &format!("{body}```\nhidden\n```\nfenced\n"))],
            )
        };
        assert!(fault(&moved).is_some_and(|text| text.contains("SPEC305")));
    }
}
