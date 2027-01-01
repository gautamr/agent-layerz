//! The merge of one living file, byte for byte (spec §9.6 "Archive" 4). Each file is edited in two
//! passes, so no edit lands inside another: first the MODIFIED and REMOVED blocks, on the file as
//! it was read; then the ADDED blocks, on the text the first pass leaves. Every byte outside the
//! touched spans stays.
//!
//! Each pass copies the lines it keeps and writes the lines it changes once, so the work is linear
//! in the size of the file and of the deltas. The origin of every line of the result is kept.

use std::collections::BTreeMap;
use std::num::NonZeroU32;
use std::ops::Range;

use crate::spec::archive::delta::{Delta, DeltaFile};
use crate::spec::archive::file::LivingFile;
use crate::spec::archive::living::Living;
use crate::spec::archive::origin::LineOrigin;
use crate::spec::archive::text::{Doc, Section, Span};

/// What the content of a block must be in the merged file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Expect {
    /// The bytes of the content as the file held it: the range in the text before the merge.
    Old(Range<usize>),
    /// The text of a MODIFIED or ADDED delta.
    Text(String),
}

/// One block of the merged file, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Planned {
    pub id: String,
    pub expect: Expect,
}

/// A merged living file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Merged {
    pub file: LivingFile,
    /// The bytes before the merge; none for a file the merge creates.
    pub before: Option<String>,
    pub after: String,
    /// The origin of each line of `after`.
    pub origins: Vec<LineOrigin>,
    /// The blocks the file must hold, in order.
    pub planned: Vec<Planned>,
}

/// A text under construction with the origin of each of its lines.
#[derive(Debug, Default)]
struct Built {
    text: String,
    origins: Vec<LineOrigin>,
}

impl Built {
    /// The lines `range` of `doc`, untouched.
    fn keep(&mut self, doc: &Doc<'_>, range: Range<usize>) {
        self.text.push_str(doc.bytes(range.clone()));
        self.origins.extend(
            range.filter_map(|index| doc.line(index).map(|line| LineOrigin::Before(line.number))),
        );
    }

    /// The lines of a delta's text.
    fn put(&mut self, text: &str, sources: &[NonZeroU32], file: DeltaFile) {
        self.text.push_str(text);
        self.origins.extend(
            sources
                .iter()
                .map(|line| LineOrigin::Delta { file, line: *line }),
        );
    }

    /// Lines that no file holds.
    fn add(&mut self, text: &str) {
        self.text.push_str(text);
        self.origins
            .extend(text.split_inclusive('\n').map(|_| LineOrigin::Added));
    }
}

/// Whether a replacement would change nothing: the text is the old content, or the old content
/// without the line feed that only the text ends with.
fn same_content(old: &str, text: &str) -> bool {
    old == text || (!old.ends_with('\n') && text.strip_suffix('\n') == Some(old))
}

/// One edit of the first pass.
struct Edit<'d> {
    /// The first line edited.
    start: usize,
    /// The index after the last line edited.
    end: usize,
    /// The lines that take their place; none for a REMOVED block.
    with: Option<&'d Delta>,
}

/// The first pass: MODIFIED and REMOVED blocks, on the file as read. The blocks the file must hold
/// are planned on the way, in the file's order.
fn first_pass(doc: &Doc<'_>, living: &Living, deltas: &[&Delta]) -> (Built, Vec<Planned>) {
    let boundaries = doc.headings_up_to(3);
    let mut edits: Vec<Edit<'_>> = deltas
        .iter()
        .filter(|delta| !matches!(delta, Delta::Added { .. }))
        .filter_map(|delta| {
            let start = *living.headings.get(delta.id().as_str())?;
            let span = Span::of(doc, &boundaries, start);
            Some(match delta {
                Delta::Removed { .. } => Edit {
                    start,
                    end: span.end,
                    with: None,
                },
                Delta::Modified { .. } | Delta::Added { .. } => Edit {
                    start,
                    end: span.content_end,
                    with: Some(*delta),
                },
            })
        })
        .collect();
    edits.sort_by_key(|edit| edit.start);
    let mut built = Built::default();
    let mut cursor = 0_usize;
    for edit in &edits {
        built.keep(doc, cursor..edit.start);
        if let Some(delta) = edit.with
            && let Some(text) = delta.text()
        {
            let old = doc.bytes(edit.start..edit.end);
            // A replacement that changes nothing writes the old bytes, so the file stays as it was.
            let bytes = if same_content(old, &text.text) {
                old
            } else {
                &text.text
            };
            built.put(bytes, &text.sources, delta.source());
        }
        cursor = edit.end;
    }
    built.keep(doc, cursor..doc.len());
    let mut blocks: Vec<(usize, &String)> =
        living.headings.iter().map(|(id, at)| (*at, id)).collect();
    blocks.sort_by_key(|(at, _)| *at);
    let by_start: BTreeMap<usize, &Edit<'_>> =
        edits.iter().map(|edit| (edit.start, edit)).collect();
    let planned = blocks
        .into_iter()
        .filter_map(|(at, id)| match by_start.get(&at).copied() {
            Some(Edit { with: None, .. }) => None,
            Some(Edit {
                with: Some(delta), ..
            }) => delta.text().map(|text| Planned {
                id: id.clone(),
                expect: Expect::Text(text.text.clone()),
            }),
            None => {
                let span = Span::of(doc, &boundaries, at);
                let start = doc.byte_range(span.heading..span.heading).start;
                let end = doc.byte_range(span.content_end..span.content_end).start;
                Some(Planned {
                    id: id.clone(),
                    expect: Expect::Old(start..end),
                })
            }
        })
        .collect();
    (built, planned)
}

/// The second pass: the ADDED blocks, each as a blank line and its text, after the last line that
/// is not blank of the last section, or after its heading; a file without the section gets a blank
/// line, the heading and the blocks at its end.
fn second_pass(file: &LivingFile, first: &Built, added: &[&Delta]) -> Built {
    let doc = Doc::of(&first.text, file.kind().bounded());
    let section = Section::all(&doc, file.kind().section()).last().copied();
    let at = section.map_or(doc.len(), |section| section.insertion_point(&doc));
    let mut built = Built {
        text: doc.bytes(0..at).to_owned(),
        origins: first.origins.iter().take(at).copied().collect(),
    };
    if at == doc.len() && !built.text.is_empty() && !built.text.ends_with('\n') {
        built.text.push('\n');
    }
    if section.is_none() {
        built.add("\n");
        built.add(&format!("## {}\n", file.kind().section()));
    }
    for delta in added {
        if let Some(text) = delta.text() {
            built.add("\n");
            built.put(&text.text, &text.sources, delta.source());
        }
    }
    built.text.push_str(doc.bytes(at..doc.len()));
    built.origins.extend(first.origins.iter().skip(at).copied());
    built
}

/// Merges the deltas of one living file into it. `living` is the file as it is, or none for a file
/// that the merge creates.
pub(super) fn merge_file(file: &LivingFile, living: Option<&Living>, deltas: &[&Delta]) -> Merged {
    let added: Vec<&Delta> = deltas
        .iter()
        .copied()
        .filter(|delta| matches!(delta, Delta::Added { .. }))
        .collect();
    let (first, mut planned, before) = if let Some(living) = living {
        let doc = Doc::of(&living.text, file.kind().bounded());
        let (built, planned) = first_pass(&doc, living, deltas);
        (built, planned, Some(living.text.clone()))
    } else {
        let mut title = Built::default();
        title.add(&format!(
            "# {} {}\n",
            file.context(),
            file.kind().title_word()
        ));
        (title, Vec::new(), None)
    };
    let merged = if added.is_empty() {
        first
    } else {
        second_pass(file, &first, &added)
    };
    planned.extend(added.iter().filter_map(|delta| {
        delta.text().map(|text| Planned {
            id: delta.id().as_str().to_owned(),
            expect: Expect::Text(text.text.clone()),
        })
    }));
    Merged {
        file: file.clone(),
        before,
        after: merged.text,
        origins: merged.origins,
        planned,
    }
}
