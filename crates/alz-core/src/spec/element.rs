//! Element blocks (spec §9.6 "Elements"): a level-3 heading `### <element id> <title>` and the lines
//! after it up to the next heading of level 1 to 3. The same blocks stand in the architecture
//! sections of a `design.md` and in the `## Elements` section of a living `architecture.md`.
//!
//! Every function reads a line once and looks only for fixed texts: no pattern is built from the
//! file, so the work is linear in its size.

use std::num::NonZeroU32;

use crate::diagnostic::Message;
use crate::spec::citation::{self, addresses};
use crate::spec::finding::Problem;
use crate::spec::ids::{IdText, read_element_id};
use crate::spec::lines::Line;
use crate::spec::markdown::heading;
use crate::spec::model::{Citation, Element};
use crate::spec::names::{CommitId, ElementId};
use crate::spec::rule::Rule;

/// Where a block stands, which says what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ElementKind {
    /// In the `## Elements` section of a living `architecture.md`.
    Living,
    /// Under `## Architecture ADDED`.
    Added,
    /// Under `## Architecture MODIFIED`.
    Modified,
    /// Under `## Architecture REMOVED`.
    Removed,
}

impl ElementKind {
    /// Whether a block of this kind holds text and `Addresses:` lines.
    const fn has_text(self) -> bool {
        !matches!(self, Self::Removed)
    }

    /// Whether a block of this kind starts with a `Based on:` line.
    const fn has_based_on(self) -> bool {
        matches!(self, Self::Modified | Self::Removed)
    }
}

/// The element blocks of a region and what is wrong with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ReadElements {
    pub elements: Vec<Element>,
    pub problems: Vec<Problem>,
}

/// What a line of an element block is, outside fenced code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Content<'a> {
    BasedOn(&'a str),
    Was(&'a str),
    Reason(&'a str),
    Addresses(&'a str),
    Text,
}

fn classify<'a>(line: &Line<'a>) -> Content<'a> {
    let after = |label: &str| line.text.strip_prefix(label);
    if let Some(text) = addresses(line) {
        Content::Addresses(text)
    } else if let Some(text) = after("Based on:") {
        Content::BasedOn(text.trim())
    } else if let Some(text) = after("Was:") {
        Content::Was(text.trim())
    } else if let Some(text) = after("Reason:") {
        Content::Reason(text.trim())
    } else {
        Content::Text
    }
}

fn form(line: NonZeroU32, message: &'static str) -> Problem {
    Problem::at(line, Rule::ElementForm, Message::new(message))
}

/// The element id of a heading's text: an id and a title that is not empty.
fn id_of_heading(text: &str) -> Option<ElementId> {
    let (token, title) = text.split_once(' ').unwrap_or((text, ""));
    match read_element_id(token) {
        IdText::Id(id) if !title.trim().is_empty() => Some(id),
        IdText::Id(_) | IdText::Broken | IdText::NotAnId => None,
    }
}

/// The first line of `contents` that satisfies `test`.
fn first_where(
    contents: &[(NonZeroU32, Content<'_>)],
    test: impl Fn(&Content<'_>) -> bool,
) -> Option<NonZeroU32> {
    contents
        .iter()
        .find(|(_, content)| test(content))
        .map(|(line, _)| *line)
}

/// A line that is neither blank nor fenced, with what it is.
fn contents<'a>(body: &[Line<'a>]) -> Vec<(NonZeroU32, Content<'a>)> {
    body.iter()
        .filter(|line| !line.fenced && !line.is_blank())
        .map(|line| (line.number, classify(line)))
        .collect()
}

/// The lines of a block that carry a label, with the text after it.
fn labelled_lines<'a>(
    contents: &[(NonZeroU32, Content<'a>)],
    pick: impl Fn(&Content<'a>) -> Option<&'a str>,
) -> Vec<(NonZeroU32, &'a str)> {
    contents
        .iter()
        .filter_map(|(line, content)| pick(content).map(|text| (*line, text)))
        .collect()
}

/// The problems of the label (`Was:` or `Reason:`) of a block: one line with text where the block
/// needs it, and none where it does not.
fn label_problems(
    found: &[(NonZeroU32, &str)],
    needed: bool,
    heading: NonZeroU32,
    messages: [&'static str; 4],
) -> Vec<Problem> {
    let [missing, empty, repeated, misplaced] = messages;
    match (needed, found) {
        (true, []) => vec![form(heading, missing)],
        (true, [(line, text), rest @ ..]) => {
            let empty_text = text.is_empty().then(|| form(*line, empty));
            let second = rest.first().map(|(line, _)| form(*line, repeated));
            empty_text.into_iter().chain(second).collect()
        }
        (false, [(line, _), ..]) => vec![form(*line, misplaced)],
        (false, []) => Vec::new(),
    }
}

/// The problem with the text of a block: an element needs text; a removed element holds nothing
/// but its Based on and Reason lines and blank lines, so any other line and any fence is one.
fn body_problem(
    kind: ElementKind,
    heading: NonZeroU32,
    body: &[Line<'_>],
    contents: &[(NonZeroU32, Content<'_>)],
) -> Option<Problem> {
    if kind.has_text() {
        first_where(contents, |content| matches!(content, Content::Text))
            .is_none()
            .then(|| form(heading, "an element needs text"))
    } else {
        let fenced = body.iter().find(|line| line.fenced).map(|line| line.number);
        first_where(contents, |content| {
            matches!(content, Content::Text | Content::Addresses(_))
        })
        .into_iter()
        .chain(fenced)
        .min()
        .map(|line| {
            form(
                line,
                "a removed element holds only Based on and Reason lines",
            )
        })
    }
}

/// The problems and the citations of one block's lines.
fn check(
    kind: ElementKind,
    heading: NonZeroU32,
    body: &[Line<'_>],
) -> (Vec<Problem>, Vec<Citation>) {
    let contents = contents(body);
    let first = contents.first();
    let based_on_problem = kind.has_based_on().then(|| match first {
        Some((line, Content::BasedOn(text))) => CommitId::try_from(*text)
            .is_err()
            .then(|| form(*line, "Based on needs a full commit id as the first line")),
        Some((line, _)) => Some(form(
            *line,
            "Based on needs a full commit id as the first line",
        )),
        None => Some(form(
            heading,
            "Based on needs a full commit id as the first line",
        )),
    });
    let based_on_first = kind.has_based_on() && matches!(first, Some((_, Content::BasedOn(_))));
    let extra_based_on = first_where(
        contents
            .get(usize::from(based_on_first)..)
            .unwrap_or_default(),
        |content| matches!(content, Content::BasedOn(_)),
    )
    .map(|line| {
        form(
            line,
            "a Based on line belongs only first in a modified or removed element",
        )
    });
    let was = labelled_lines(&contents, |content| match content {
        Content::Was(text) => Some(*text),
        Content::BasedOn(_) | Content::Reason(_) | Content::Addresses(_) | Content::Text => None,
    });
    let reason = labelled_lines(&contents, |content| match content {
        Content::Reason(text) => Some(*text),
        Content::BasedOn(_) | Content::Was(_) | Content::Addresses(_) | Content::Text => None,
    });
    let was_problems = label_problems(
        &was,
        kind == ElementKind::Modified,
        heading,
        [
            "a modified element needs a Was line",
            "a Was line needs text",
            "a modified element has one Was line",
            "a Was line belongs only in a modified element",
        ],
    );
    let reason_problems = label_problems(
        &reason,
        kind == ElementKind::Removed,
        heading,
        [
            "a removed element needs a Reason line",
            "a Reason line needs text",
            "a removed element has one Reason line",
            "a Reason line belongs only in a removed element",
        ],
    );
    let body_problem = body_problem(kind, heading, body, &contents);
    let (citations, citation_problems): (Vec<_>, Vec<_>) = if kind.has_text() {
        contents
            .iter()
            .filter_map(|(line, content)| match content {
                Content::Addresses(text) => Some((line, text)),
                Content::BasedOn(_) | Content::Was(_) | Content::Reason(_) | Content::Text => None,
            })
            .map(|(number, text)| {
                citation::read(*number, text, || {
                    form(*number, "an Addresses line needs at least one id")
                })
            })
            .unzip()
    } else {
        (Vec::new(), Vec::new())
    };
    let problems = based_on_problem
        .flatten()
        .into_iter()
        .chain(extra_based_on)
        .chain(was_problems)
        .chain(reason_problems)
        .chain(body_problem)
        .chain(citation_problems.into_iter().flatten())
        .collect();
    (problems, citations.into_iter().flatten().collect())
}

/// Reads the element blocks of `region`, whose level-3 headings start the blocks. The region ends
/// at the next heading of level 1 or 2, so no level-1 or level-2 heading stands in it.
pub(super) fn read_elements(region: &[Line<'_>], kind: ElementKind) -> ReadElements {
    let starts: Vec<usize> = region
        .iter()
        .enumerate()
        .filter(|(_, line)| {
            !line.fenced && heading(line.text).is_some_and(|found| found.level == 3)
        })
        .map(|(at, _)| at)
        .collect();
    starts
        .iter()
        .enumerate()
        .filter_map(|(nth, at)| {
            let end = starts
                .get(nth.saturating_add(1))
                .copied()
                .unwrap_or(region.len());
            let line = region.get(*at)?;
            let text = heading(line.text)?.text;
            Some((line, text, region.get(at.saturating_add(1)..end)?))
        })
        .fold(ReadElements::default(), |mut read, (line, text, body)| {
            match id_of_heading(text) {
                None => read.problems.push(form(
                    line.number,
                    "an element heading needs an id and a title; an id is ARC-<PREFIX>-<number>",
                )),
                Some(id) => {
                    let (problems, citations) = check(kind, line.number, body);
                    read.problems.extend(problems);
                    read.elements.push(Element {
                        id,
                        line: line.number,
                        citations,
                    });
                }
            }
            read
        })
}
