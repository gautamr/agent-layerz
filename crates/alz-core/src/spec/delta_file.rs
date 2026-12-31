//! A change's `deltas.md` (spec §9.6 "Deltas") and `proposal.md`.

use std::collections::BTreeMap;
use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::blocks::{BlockKind, read};
use crate::spec::finding::Problem;
use crate::spec::lines::Line;
use crate::spec::markdown::heading;
use crate::spec::model::{Deltas, Section};
use crate::spec::names::{BoardId, KebabName, ReqId};
use crate::spec::rule::Rule;

/// What a `deltas.md` holds and what is wrong with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ReadDeltas {
    pub deltas: Deltas,
    pub problems: Vec<Problem>,
}

/// A heading of level 1 or 2 with the lines up to the next one; `None` before the first.
struct Part<'a> {
    heading: Option<(NonZeroU32, u8, &'a str)>,
    lines: Vec<Line<'a>>,
}

fn parts<'a>(lines: &[Line<'a>]) -> Vec<Part<'a>> {
    lines
        .iter()
        .filter(|line| !line.fenced)
        .fold(Vec::new(), |mut parts: Vec<Part<'a>>, line| {
            if let Some(found) = heading(line.text).filter(|found| found.level <= 2) {
                parts.push(Part {
                    heading: Some((line.number, found.level, found.text)),
                    lines: Vec::new(),
                });
            } else {
                if parts.is_empty() {
                    parts.push(Part {
                        heading: None,
                        lines: Vec::new(),
                    });
                }
                if let Some(open) = parts.last_mut() {
                    open.lines.push(*line);
                }
            }
            parts
        })
}

fn grammar(line: NonZeroU32, message: &'static str) -> Problem {
    Problem::at(line, Rule::DeltaGrammar, Message::new(message))
}

fn section_of(text: &str) -> Option<Section> {
    [Section::Added, Section::Modified, Section::Removed]
        .into_iter()
        .find(|section| section.heading() == text)
}

/// The first line of `lines` that is not blank before a level-3 heading, which no section may hold.
fn stray_text(lines: &[Line<'_>]) -> Option<NonZeroU32> {
    lines
        .iter()
        .take_while(|line| heading(line.text).is_none_or(|found| found.level != 3))
        .find(|line| !line.is_blank())
        .map(|line| line.number)
}

/// The id of the parent task in the text after `Board: `: the text up to the first `. ` or the end
/// of the line, without a final `.` (spec §9.6 "Deltas").
pub(super) fn board_id(text: &str) -> Option<BoardId> {
    let id = text.split_once(". ").map_or(text, |(id, _)| id);
    BoardId::try_from(id.strip_suffix('.').unwrap_or(id)).ok()
}

const BOARD: &str = "Board: ";

/// What stands between the first heading and the first section: blank lines and, in a change
/// without `proposal.md`, at most one `Board:` line (SPEC130 for anything else). One problem is
/// reported for each kind of mistake, so a file of repeated lines is one finding.
fn before_first_section(lines: &[Line<'_>], has_proposal: bool) -> (Option<BoardId>, Vec<Problem>) {
    let present: Vec<&Line<'_>> = lines.iter().filter(|line| !line.is_blank()).collect();
    let boards: Vec<(NonZeroU32, &str)> = present
        .iter()
        .filter_map(|line| {
            line.text
                .strip_prefix(BOARD)
                .map(|text| (line.number, text))
        })
        .collect();
    let other = present
        .iter()
        .find(|line| !line.text.starts_with(BOARD))
        .map(|line| {
            grammar(
                line.number,
                "text outside a section; a section holds only requirement blocks",
            )
        });
    let (board, board_problems) = match (has_proposal, boards.as_slice()) {
        (_, []) => (None, Vec::new()),
        (true, [(line, _), ..]) => (
            None,
            vec![grammar(
                *line,
                "a Board line belongs in proposal.md; a change names its task in one place",
            )],
        ),
        (false, [(line, text), rest @ ..]) => {
            let id = board_id(text);
            let invalid = id
                .is_none()
                .then(|| grammar(*line, "Board needs the id of the parent task"));
            let second = rest
                .first()
                .map(|(line, _)| grammar(*line, "a change holds at most one Board line"));
            (id, invalid.into_iter().chain(second).collect())
        }
    };
    (board, other.into_iter().chain(board_problems).collect())
}

/// Reads a `deltas.md` of the change `change`; `has_proposal` is whether its folder holds a
/// `proposal.md`.
pub(super) fn read_deltas(
    lines: &[Line<'_>],
    change: &KebabName,
    has_proposal: bool,
) -> ReadDeltas {
    let title = format!("{change} deltas");
    let first_heading = lines
        .iter()
        .filter(|line| !line.fenced)
        .find_map(|line| heading(line.text).map(|found| (line.number, found)));
    let title_problem = match first_heading {
        Some((_, found)) if found.level == 1 && found.text == title => None,
        Some((line, _)) => Some(Problem::at(
            line,
            Rule::DeltaGrammar,
            Message::new("the first heading is not # ")
                .then(MessagePart::printable(change))
                .then(" deltas"),
        )),
        None => Some(Problem::whole(
            Rule::DeltaGrammar,
            Message::new("no heading # <change-id> deltas"),
        )),
    };
    let all = parts(lines);
    let title_at = all.iter().position(|part| part.heading.is_some());
    let mut state = ReadDeltas::default();
    let mut last: Option<Section> = None;
    for (at, part) in all.into_iter().enumerate() {
        let outside = || {
            part.lines.iter().find(|line| !line.is_blank()).map(|line| {
                grammar(
                    line.number,
                    "text outside a section; a section holds only requirement blocks",
                )
            })
        };
        match part.heading {
            None => state.problems.extend(outside()),
            Some((_, 1, text)) if Some(at) == title_at && text == title => {
                let (board, problems) = before_first_section(&part.lines, has_proposal);
                state.deltas.board = board;
                state.problems.extend(problems);
            }
            Some((line, level, text)) => match section_of(text).filter(|_| level == 2) {
                Some(section) if last < Some(section) => {
                    last = Some(section);
                    state.problems.extend(stray_text(&part.lines).map(|line| {
                        grammar(
                            line,
                            "text outside a requirement block; a section holds only requirement blocks",
                        )
                    }));
                    let kind = match section {
                        Section::Added => BlockKind::Added,
                        Section::Modified => BlockKind::Modified,
                        Section::Removed => BlockKind::Removed,
                    };
                    let found = read(&part.lines, kind);
                    state.problems.extend(found.problems);
                    state
                        .deltas
                        .blocks
                        .extend(found.blocks.into_iter().map(|block| (section, block)));
                }
                Some(_) | None => state.problems.push(grammar(
                    line,
                    "a section other than ADDED, MODIFIED and REMOVED, or out of order",
                )),
            },
        }
    }
    state.problems.extend(title_problem);
    if state.deltas.blocks.is_empty() {
        state.problems.push(Problem::whole(
            Rule::DeltaGrammar,
            Message::new("no requirement block"),
        ));
    }
    state.problems.extend(twice(&state.deltas));
    state
}

/// SPEC134: an id that appears twice in one change, reported at each later heading.
fn twice(deltas: &Deltas) -> Vec<Problem> {
    let mut first: BTreeMap<&ReqId, NonZeroU32> = BTreeMap::new();
    deltas
        .blocks
        .iter()
        .filter_map(|(_, block)| {
            if first.contains_key(&block.id) {
                Some(Problem::at(
                    block.line,
                    Rule::IdTwiceInChange,
                    Message::new(MessagePart::printable(&block.id))
                        .then(" appears twice in this change"),
                ))
            } else {
                first.insert(&block.id, block.line);
                None
            }
        })
        .collect()
}

/// Reads a change's `proposal.md`: its heading and its `Board:` line (SPEC135).
pub(super) fn read_proposal(lines: &[Line<'_>], change: &KebabName) -> Vec<Problem> {
    let first = lines.iter().find(|line| !line.fenced && !line.is_blank());
    let heading_problem = match first {
        None => Some(Problem::whole(
            Rule::ChangeFiles,
            Message::new("no heading # <change-id> <title>"),
        )),
        Some(line) => {
            let titled = heading(line.text).is_some_and(|found| {
                found.level == 1
                    && found
                        .text
                        .strip_prefix(change.as_str())
                        .and_then(|rest| rest.strip_prefix(' '))
                        .is_some_and(|title| !title.trim().is_empty())
            });
            (!titled).then(|| {
                Problem::at(
                    line.number,
                    Rule::ChangeFiles,
                    Message::new("the first line is not # ")
                        .then(MessagePart::printable(change))
                        .then(" <title>"),
                )
            })
        }
    };
    let board = lines.iter().filter(|line| !line.fenced).find_map(|line| {
        line.text
            .strip_prefix(BOARD)
            .map(|text| (line.number, text))
    });
    let board_problem = match board {
        None => Some(Problem::whole(
            Rule::ChangeFiles,
            Message::new("no Board line naming the parent task"),
        )),
        Some((line, text)) => board_id(text).is_none().then(|| {
            Problem::at(
                line,
                Rule::ChangeFiles,
                Message::new("Board needs the id of the parent task"),
            )
        }),
    };
    heading_problem.into_iter().chain(board_problem).collect()
}
