//! A change's `design.md` (spec §9.6 "Design"): prose sections and the architecture sections whose
//! element blocks archive merges into the living architectures.
//!
//! The file is cut once at its headings of level 1 and 2; each line is looked at a fixed number of
//! times, and only fixed texts are compared, so the work is linear in the size of the file.

use std::collections::BTreeSet;
use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::citation::{self, addresses};
use crate::spec::element::{ElementKind, read_elements};
use crate::spec::finding::Problem;
use crate::spec::lines::{Line, Scanned};
use crate::spec::markdown::heading;
use crate::spec::model::{Citation, Design, Section};
use crate::spec::names::KebabName;
use crate::spec::parts::{Part, parts};
use crate::spec::rule::Rule;

/// What a `design.md` holds and what is wrong with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ReadDesign {
    pub design: Design,
    pub problems: Vec<Problem>,
}

fn grammar(line: NonZeroU32, message: &'static str) -> Problem {
    Problem::at(line, Rule::DesignGrammar, Message::new(message))
}

/// The section that a heading of level 2 names: `## Architecture ADDED`, `MODIFIED` or `REMOVED`.
fn section_of(text: &str) -> Option<Section> {
    [Section::Added, Section::Modified, Section::Removed]
        .into_iter()
        .find(|section| {
            text.strip_prefix("Architecture ")
                .is_some_and(|rest| rest == section.heading())
        })
}

/// Whether a heading's text starts with `Architecture`, compared without regard to ASCII case.
fn starts_with_architecture(text: &str) -> bool {
    text.get(.."Architecture".len())
        .is_some_and(|start| start.eq_ignore_ascii_case("Architecture"))
}

fn element_kind(section: Section) -> ElementKind {
    match section {
        Section::Added => ElementKind::Added,
        Section::Modified => ElementKind::Modified,
        Section::Removed => ElementKind::Removed,
    }
}

/// The lines of a part before its first heading of level 3: what lies outside any element block.
fn before_blocks<'l, 'a>(lines: &'l [Line<'a>]) -> &'l [Line<'a>] {
    let end = lines
        .iter()
        .position(|line| !line.fenced && heading(line.text).is_some_and(|found| found.level == 3))
        .unwrap_or(lines.len());
    lines.get(..end).unwrap_or_default()
}

/// The prose citations of lines that lie outside the element blocks, and the problems of their
/// `Addresses:` lines (SPEC110, and SPEC171 for an empty one).
fn prose_citations(lines: &[Line<'_>]) -> (Vec<Citation>, Vec<Problem>) {
    let (citations, problems): (Vec<_>, Vec<_>) = lines
        .iter()
        .filter_map(|line| addresses(line).map(|text| (line.number, text)))
        .map(|(number, text)| {
            citation::read(number, text, || {
                grammar(number, "an Addresses line needs at least one id")
            })
        })
        .unzip();
    (
        citations.into_iter().flatten().collect(),
        problems.into_iter().flatten().collect(),
    )
}

/// The first heading of level 3 outside fenced code whose text starts with `ARC-`.
fn stray_element_heading(lines: &[Line<'_>]) -> Option<NonZeroU32> {
    lines
        .iter()
        .filter(|line| !line.fenced)
        .find(|line| {
            heading(line.text)
                .is_some_and(|found| found.level == 3 && found.text.starts_with("ARC-"))
        })
        .map(|line| line.number)
}

/// The first line that is not blank before the first element block of an architecture section.
fn text_outside_blocks(lines: &[Line<'_>]) -> Option<NonZeroU32> {
    before_blocks(lines)
        .iter()
        .find(|line| !line.is_blank())
        .map(|line| line.number)
}

/// What one part of the file adds.
#[derive(Default)]
struct Found {
    design: Design,
    problems: Vec<Problem>,
}

const OUT_OF_ORDER: &str =
    "an architecture section other than ADDED, MODIFIED and REMOVED, or out of order";

/// An architecture section: its prose lines before the first block, the text that does not belong
/// there, and its element blocks.
fn architecture_part(
    part: &Part<'_, '_>,
    line: NonZeroU32,
    section: Section,
    last: Option<Section>,
) -> Found {
    let out_of_order = last
        .filter(|last| *last >= section)
        .map(|_| grammar(line, OUT_OF_ORDER));
    let (prose, prose_problems) = prose_citations(before_blocks(part.lines));
    let text = text_outside_blocks(part.lines).map(|text| {
        grammar(
            text,
            "text outside an element block; an architecture section holds only element blocks",
        )
    });
    let read = read_elements(part.lines, element_kind(section));
    Found {
        design: Design {
            elements: read
                .elements
                .into_iter()
                .map(|element| (section, element))
                .collect(),
            prose,
        },
        problems: out_of_order
            .into_iter()
            .chain(prose_problems)
            .chain(text)
            .chain(read.problems)
            .collect(),
    }
}

/// A part of prose: a section that is not an architecture section, the title included.
fn prose_part(part: &Part<'_, '_>) -> Found {
    let misspelt = part
        .heading
        .as_ref()
        .filter(|(_, heading)| heading.level == 2 && starts_with_architecture(heading.text))
        .map(|(line, _)| grammar(line.number, OUT_OF_ORDER));
    let (prose, problems) = prose_citations(part.lines);
    let stray = stray_element_heading(part.lines).map(|line| {
        grammar(
            line,
            "a level-3 heading outside an architecture section starts with ARC-",
        )
    });
    Found {
        design: Design {
            elements: Vec::new(),
            prose,
        },
        problems: misspelt.into_iter().chain(problems).chain(stray).collect(),
    }
}

/// One part, given the last architecture section seen before it.
fn read_part(part: &Part<'_, '_>, last: Option<Section>) -> (Found, Option<Section>) {
    let named = part
        .heading
        .as_ref()
        .filter(|(_, found)| found.level == 2)
        .and_then(|(line, heading)| section_of(heading.text).map(|section| (line.number, section)));
    if let Some((line, section)) = named {
        (
            architecture_part(part, line, section, last),
            last.max(Some(section)),
        )
    } else {
        (prose_part(part), last)
    }
}

/// SPEC185: an element id that appears twice in one change, reported at its second heading; an id
/// is reported once.
fn twice(design: &Design) -> Vec<Problem> {
    let mut seen = BTreeSet::new();
    let mut reported = BTreeSet::new();
    design
        .elements
        .iter()
        .filter_map(|(_, element)| {
            if seen.insert(&element.id) || !reported.insert(&element.id) {
                None
            } else {
                Some(Problem::at(
                    element.line,
                    Rule::ElementTwiceInChange,
                    Message::new(MessagePart::printable(&element.id))
                        .then(" appears twice in this change"),
                ))
            }
        })
        .collect()
}

/// Reads the `design.md` of the change `change`.
pub(super) fn read_design(scanned: &Scanned<'_>, change: &KebabName) -> ReadDesign {
    let lines = &scanned.lines;
    let title = format!("{change} design");
    let first_heading = lines
        .iter()
        .filter(|line| !line.fenced)
        .find_map(|line| heading(line.text).map(|found| (line.number, found)));
    let title_problem = match first_heading {
        Some((_, found)) if found.level == 1 && found.text == title => None,
        Some((line, _)) => Some(grammar_with(
            line,
            "the first heading is not # ",
            change,
            " design",
        )),
        None => Some(Problem::whole(
            Rule::DesignGrammar,
            Message::new("no heading # <change-id> design"),
        )),
    };
    let (read, _) =
        parts(lines)
            .iter()
            .fold((ReadDesign::default(), None), |(mut read, last), part| {
                let (found, last) = read_part(part, last);
                read.design.prose.extend(found.design.prose);
                read.design.elements.extend(found.design.elements);
                read.problems.extend(found.problems);
                (read, last)
            });
    let unclosed = scanned.unclosed.iter().map(|open| {
        if open.in_element_place {
            Problem::at(
                open.line,
                Rule::ElementForm,
                Message::new("a fenced code block of an element does not close inside its block"),
            )
        } else {
            grammar(open.line, "a fenced code block is not closed")
        }
    });
    let twice = twice(&read.design);
    ReadDesign {
        design: read.design,
        problems: title_problem
            .into_iter()
            .chain(read.problems)
            .chain(unclosed)
            .chain(twice)
            .collect(),
    }
}

fn grammar_with(
    line: NonZeroU32,
    before: &'static str,
    change: &KebabName,
    after: &'static str,
) -> Problem {
    Problem::at(
        line,
        Rule::DesignGrammar,
        Message::new(before)
            .then(MessagePart::printable(change))
            .then(after),
    )
}
