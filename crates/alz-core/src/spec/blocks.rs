//! Requirement blocks (spec §9.6 "Requirement blocks"): a level-3 heading `### <id> <title>` and
//! the lines after it up to the next heading of level 1 to 3.

use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::ears;
use crate::spec::finding::Problem;
use crate::spec::ids::{IdText, read_id};
use crate::spec::lines::Line;
use crate::spec::markdown::heading;
use crate::spec::model::Block;
use crate::spec::names::{CommitId, ReqId};
use crate::spec::rule::Rule;
use crate::spec::scenario;

/// Where a block stands, which says what it needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BlockKind {
    /// In the `## Requirements` section of a living spec.
    Living,
    /// Under `## ADDED`.
    Added,
    /// Under `## MODIFIED`.
    Modified,
    /// Under `## REMOVED`.
    Removed,
}

/// The blocks of a region and what is wrong with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Read {
    pub blocks: Vec<Block>,
    pub problems: Vec<Problem>,
}

/// A heading of level 3, or the end of a block, and the lines that follow it.
struct Group<'a> {
    heading: Option<(Line<'a>, &'a str)>,
    body: Vec<Line<'a>>,
}

fn groups<'a>(region: &[Line<'a>]) -> Vec<Group<'a>> {
    region.iter().filter(|line| !line.fenced).fold(
        Vec::new(),
        |mut groups: Vec<Group<'a>>, line| {
            match heading(line.text) {
                Some(found) if found.level == 3 => groups.push(Group {
                    heading: Some((*line, found.text)),
                    body: Vec::new(),
                }),
                Some(found) if found.level < 3 => groups.push(Group {
                    heading: None,
                    body: Vec::new(),
                }),
                Some(_) | None => {
                    if let Some(open) = groups.last_mut() {
                        open.body.push(*line);
                    }
                }
            }
            groups
        },
    )
}

fn not_an_id(line: NonZeroU32) -> Problem {
    Problem::at(
        line,
        Rule::IdGrammar,
        Message::new("not a requirement id; an id is REQ-<PREFIX>-<number>"),
    )
}

/// The id of a heading's text, or why it is none.
fn id_of_heading(line: NonZeroU32, text: &str) -> Result<ReqId, Problem> {
    let (token, title) = text.split_once(' ').unwrap_or((text, ""));
    match read_id(token) {
        IdText::Id(id) if !title.trim().is_empty() => Ok(id),
        IdText::Id(_) => Err(Problem::at(
            line,
            Rule::IdGrammar,
            Message::new("a requirement heading needs an id and a title"),
        )),
        IdText::Broken | IdText::NotAnId => Err(not_an_id(line)),
    }
}

/// Reads the blocks of `region`, whose level-3 headings are the blocks' headings.
pub(super) fn read(region: &[Line<'_>], kind: BlockKind) -> Read {
    groups(region)
        .into_iter()
        .filter_map(|group| group.heading.map(|(line, text)| (line, text, group.body)))
        .fold(Read::default(), |mut read, (line, text, body)| {
            match id_of_heading(line.number, text) {
                Err(problem) => read.problems.push(problem),
                Ok(id) => {
                    let (based_on, problems) = check(&id, kind, line.number, &body);
                    read.problems.extend(problems);
                    read.blocks.push(Block {
                        id,
                        line: line.number,
                        based_on,
                    });
                }
            }
            read
        })
}

fn about(id: &ReqId, rest: &'static str) -> Message {
    Message::new(MessagePart::printable(id)).then(rest)
}

/// The text after a label at the start of a line, trimmed.
fn labelled<'a>(line: &Line<'a>, label: &str) -> Option<&'a str> {
    line.text.strip_prefix(label).map(str::trim)
}

fn based_on_problem(line: NonZeroU32) -> Problem {
    Problem::at(
        line,
        Rule::BasedOn,
        Message::new("Based on needs a full commit id"),
    )
}

/// The `Based on:` line of a MODIFIED or REMOVED block: the commit, the index of the first line
/// the rest of the block starts at, and the problem.
fn based_on(heading: NonZeroU32, body: &[Line<'_>]) -> (Option<CommitId>, usize, Option<Problem>) {
    match body.iter().position(|line| !line.is_blank()) {
        None => (None, body.len(), Some(based_on_problem(heading))),
        Some(at) => {
            let first = body.get(at);
            match first.and_then(|line| labelled(line, "Based on:").map(|text| (line, text))) {
                Some((line, text)) => match CommitId::try_from(text) {
                    Ok(commit) => (Some(commit), at.saturating_add(1), None),
                    Err(_) => (
                        None,
                        at.saturating_add(1),
                        Some(based_on_problem(line.number)),
                    ),
                },
                None => (
                    None,
                    at,
                    Some(based_on_problem(first.map_or(heading, |line| line.number))),
                ),
            }
        }
    }
}

/// The sentence of a block: its first line that is not blank and the lines after it up to a blank
/// line or a line that starts with `- ` or `Scenario:`, and the line it starts on.
fn sentence(body: &[Line<'_>]) -> Option<(NonZeroU32, String)> {
    let at = body.iter().position(|line| !line.is_blank())?;
    let lines: Vec<&Line<'_>> = body
        .iter()
        .skip(at)
        .take_while(|line| {
            !line.is_blank() && !line.text.starts_with("- ") && !line.text.starts_with("Scenario:")
        })
        .collect();
    let first = lines.first()?;
    Some((
        first.number,
        lines
            .iter()
            .map(|line| line.text)
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

/// The scenarios of a block: each `Scenario:` line with the lines after it up to a blank line or
/// the next `Scenario:` line. Each line belongs to at most one scenario, so the work is linear in
/// the length of the block.
fn scenarios<'a, 'l>(body: &'l [Line<'a>]) -> Vec<(&'l Line<'a>, Vec<&'l Line<'a>>)> {
    let starts: Vec<usize> = body
        .iter()
        .enumerate()
        .filter(|(_, line)| line.text.starts_with("Scenario:"))
        .map(|(at, _)| at)
        .collect();
    starts
        .iter()
        .enumerate()
        .filter_map(|(nth, at)| {
            let first = body.get(*at)?;
            let end = starts
                .get(nth.saturating_add(1))
                .copied()
                .unwrap_or(body.len());
            let steps = body
                .get(at.saturating_add(1)..end)
                .unwrap_or_default()
                .iter()
                .take_while(|step| !step.is_blank())
                .collect();
            Some((first, steps))
        })
        .collect()
}

/// Checks one block against its kind.
fn check(
    id: &ReqId,
    kind: BlockKind,
    heading: NonZeroU32,
    body: &[Line<'_>],
) -> (Option<CommitId>, Vec<Problem>) {
    let (commit, start, based_on_problem) = match kind {
        BlockKind::Modified | BlockKind::Removed => based_on(heading, body),
        BlockKind::Living | BlockKind::Added => (None, 0, None),
    };
    let rest: Vec<Line<'_>> = body.iter().skip(start).copied().collect();
    let sentence_problems = match kind {
        BlockKind::Removed => Vec::new(),
        BlockKind::Living | BlockKind::Added | BlockKind::Modified => match sentence(&rest) {
            None => vec![Problem::at(
                heading,
                Rule::EarsShape,
                about(id, " is not in an EARS shape"),
            )],
            Some((line, text)) => [
                (!ears::is_ears(&text)).then(|| {
                    Problem::at(line, Rule::EarsShape, about(id, " is not in an EARS shape"))
                }),
                ears::unmeasurable_word(&text).map(|word| {
                    Problem::at(
                        line,
                        Rule::UnmeasurableWord,
                        about(id, " uses the unmeasurable word ").then(word),
                    )
                }),
            ]
            .into_iter()
            .flatten()
            .collect(),
        },
    };
    let found = scenarios(&rest);
    let scenario_problems = found
        .iter()
        .flat_map(|(first, steps)| scenario::check(first, steps, id));
    let none = found.is_empty() && kind != BlockKind::Removed;
    let label = match kind {
        BlockKind::Modified => Some(("Was:", " is modified without a Was line")),
        BlockKind::Removed => Some(("Reason:", " is removed without a reason")),
        BlockKind::Living | BlockKind::Added => None,
    };
    let label_problem = label.and_then(|(label, message)| {
        match rest
            .iter()
            .find_map(|line| labelled(line, label).map(|text| (line, text)))
        {
            Some((line, "")) => Some(Problem::at(
                line.number,
                Rule::WasOrReason,
                about(id, message),
            )),
            Some(_) => None,
            None => Some(Problem::at(heading, Rule::WasOrReason, about(id, message))),
        }
    });
    let problems = based_on_problem
        .into_iter()
        .chain(sentence_problems)
        .chain(none.then(|| Problem::at(heading, Rule::NoScenario, about(id, " has no scenario"))))
        .chain(scenario_problems)
        .chain(label_problem)
        .collect();
    (commit, problems)
}
