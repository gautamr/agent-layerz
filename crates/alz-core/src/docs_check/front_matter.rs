//! DOC107 and DOC108: the front matter of a doc in a doc folder (spec §9.5 "Front matter").
//!
//! A finding names a key the spec or `docs.front_matter` defines and never a value.

use std::num::NonZeroU32;

use crate::diagnostic::{Message, Position};
use crate::stack::docs::FrontMatterKey;
use crate::untrusted_text::Stripped;
use crate::yaml::{Mapping, Node, Value, YamlText, parse};

/// The keys every doc needs, in the order findings name them.
const CREATED: &str = "created";
const LAST_REVIEWED: &str = "last-reviewed";
const OWNER: &str = "owner";
const REF: &str = "ref";

/// What the first lines of a doc hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Block {
    /// The first line is not `---`.
    Absent,
    /// The block opens and no later line is `---` or `...`.
    Unclosed,
    /// The block opens and closes; `lines` counts the lines from the opening to the closing one.
    Closed { lines: usize },
}

/// A line that is `marker`, trailing spaces allowed.
fn is_marker(line: &str, marker: &str) -> bool {
    line.trim_end_matches(' ') == marker
}

/// The front matter block at the start of `lines`.
pub(super) fn block(lines: &[&str]) -> Block {
    match lines.split_first() {
        Some((first, rest)) if is_marker(first, "---") => rest
            .iter()
            .position(|line| is_marker(line, "---") || is_marker(line, "..."))
            .map_or(Block::Unclosed, |closing| Block::Closed {
                lines: closing.saturating_add(2),
            }),
        Some(_) | None => Block::Absent,
    }
}

/// A DOC108 finding: the line and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Problem {
    pub line: NonZeroU32,
    pub message: Message,
}

/// What the front matter of a doc comes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Verdict {
    /// DOC107.
    Absent,
    /// Valid.
    Valid,
    /// DOC108, each problem once, in the order of the spec.
    Invalid(Vec<Problem>),
}

fn problem(line: NonZeroU32, message: Message) -> Problem {
    Problem { line, message }
}

fn first_line() -> NonZeroU32 {
    NonZeroU32::MIN
}

/// Judges the front matter of the doc whose lines are `lines`; `extra` are the keys of
/// `docs.front_matter` besides the three every doc needs.
pub(super) fn judge(lines: &[&str], extra: &[FrontMatterKey]) -> Verdict {
    match block(lines) {
        Block::Absent => Verdict::Absent,
        Block::Unclosed => Verdict::Invalid(vec![problem(
            first_line(),
            Message::new("front matter is not closed"),
        )]),
        Block::Closed { lines: count } => {
            let inside = lines
                .get(1..count.saturating_sub(1))
                .unwrap_or_default()
                .join("\n");
            match YamlText::from_bytes(inside.as_bytes())
                .ok()
                .and_then(|text| parse(&text).ok())
            {
                None => Verdict::Invalid(vec![problem(
                    first_line(),
                    Message::new("front matter is not valid YAML"),
                )]),
                Some(node) => judge_value(&node, extra),
            }
        }
    }
}

fn judge_value(node: &Node, extra: &[FrontMatterKey]) -> Verdict {
    let problems = match node.value() {
        Value::Map(mapping) => keys(mapping, extra),
        Value::Null => keys(&Mapping::default(), extra),
        Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Text(_) | Value::Seq(_) => {
            vec![problem(
                first_line(),
                Message::new("front matter is not a mapping"),
            )]
        }
    };
    if problems.is_empty() {
        Verdict::Valid
    } else {
        Verdict::Invalid(problems)
    }
}

/// A key of the block: where it is and its value, or that it is missing or null.
enum Field<'a> {
    Missing,
    Present { line: NonZeroU32, value: &'a Value },
}

/// The line of the file for a position of the block, which starts on line 2.
fn file_line(at: Position) -> NonZeroU32 {
    NonZeroU32::new(at.line().saturating_add(1)).unwrap_or(NonZeroU32::MIN)
}

fn field<'a>(mapping: &'a Mapping, key: &str) -> Field<'a> {
    mapping
        .entries()
        .find(|(candidate, _)| matches!(candidate.value(), Value::Text(text) if text == key))
        .filter(|(_, value)| !matches!(value.value(), Value::Null))
        .map_or(Field::Missing, |(candidate, value)| Field::Present {
            line: file_line(candidate.at()),
            value: value.value(),
        })
}

fn missing(key: &'static str) -> Problem {
    problem(first_line(), Message::new(key).then(" is missing"))
}

fn missing_extra(key: &FrontMatterKey) -> Problem {
    problem(
        first_line(),
        Message::new(Stripped::from_untrusted(key.as_str())).then(" is missing"),
    )
}

// ---- dates ----

/// A day of the Gregorian calendar, in the order of time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Date {
    year: u16,
    month: u8,
    day: u8,
}

const fn is_leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

const fn days_in(year: u16, month: u8) -> u8 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `YYYY-MM-DD` that names a real day, taken from the text as written.
fn date_of(text: &str) -> Option<Date> {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let year = text.get(0..4)?.parse::<u16>().ok()?;
    let month = text.get(5..7)?.parse::<u8>().ok()?;
    let day = text.get(8..10)?.parse::<u8>().ok()?;
    ((1..=12).contains(&month) && (1..=days_in(year, month)).contains(&day)).then_some(Date {
        year,
        month,
        day,
    })
}

/// A date field: its date and line, or the problem.
fn date_field(mapping: &Mapping, key: &'static str) -> Result<(Date, NonZeroU32), Problem> {
    match field(mapping, key) {
        Field::Missing => Err(missing(key)),
        Field::Present { line, value } => match value {
            Value::Text(text) => date_of(text).map(|date| (date, line)),
            Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Seq(_)
            | Value::Map(_)
            | Value::Null => None,
        }
        .ok_or_else(|| {
            problem(
                line,
                Message::new(key).then(" is not a date written YYYY-MM-DD"),
            )
        }),
    }
}

// ---- owner and ref ----

fn is_role(text: &str) -> bool {
    let mut characters = text.chars();
    text.len() <= 64
        && characters
            .next()
            .is_some_and(|first| first.is_ascii_lowercase())
        && characters.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

fn is_board_handle(text: &str) -> bool {
    text.strip_prefix('@').is_some_and(|name| {
        (1..=39).contains(&name.len())
            && name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    })
}

fn is_id(text: &str) -> bool {
    (1..=64).contains(&text.len())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '#' | '/'))
}

fn owner(mapping: &Mapping) -> Option<Problem> {
    match field(mapping, OWNER) {
        Field::Missing => Some(missing(OWNER)),
        Field::Present { line, value } => match value {
            Value::Text(text) if is_role(text) || is_board_handle(text) => None,
            Value::Text(_)
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Seq(_)
            | Value::Map(_)
            | Value::Null => Some(problem(
                line,
                Message::new("owner is not a role or a board handle"),
            )),
        },
    }
}

fn reference(mapping: &Mapping) -> Option<Problem> {
    match field(mapping, REF) {
        Field::Missing => None,
        Field::Present { line, value } => match value {
            Value::Text(text) if is_id(text) => None,
            Value::Text(_)
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Seq(_)
            | Value::Map(_)
            | Value::Null => Some(problem(line, Message::new("ref is not one id"))),
        },
    }
}

/// A key of `docs.front_matter`: a scalar that is not empty once white space is trimmed.
fn extra_key(mapping: &Mapping, key: &FrontMatterKey) -> Option<Problem> {
    match field(mapping, key.as_str()) {
        Field::Missing => Some(missing_extra(key)),
        Field::Present { line, value } => {
            let valid = match value {
                Value::Text(text) => !text.trim().is_empty(),
                Value::Bool(_) | Value::Int(_) | Value::Float(_) => true,
                Value::Seq(_) | Value::Map(_) | Value::Null => false,
            };
            (!valid).then(|| {
                problem(
                    line,
                    Message::new(Stripped::from_untrusted(key.as_str()))
                        .then(" is not a scalar with a value"),
                )
            })
        }
    }
}

/// Every problem of the keys, in the order `created`, `last-reviewed`, `owner`, `ref`, then
/// `docs.front_matter`.
fn keys(mapping: &Mapping, extra: &[FrontMatterKey]) -> Vec<Problem> {
    let created = date_field(mapping, CREATED);
    let reviewed = date_field(mapping, LAST_REVIEWED);
    let order = match (&created, &reviewed) {
        (Ok((created, _)), Ok((reviewed, line))) if reviewed < created => Some(problem(
            *line,
            Message::new("last-reviewed is before created"),
        )),
        _ => None,
    };
    let dates = [created.err(), reviewed.err()].into_iter().flatten();
    dates
        .chain(order)
        .chain(owner(mapping))
        .chain(reference(mapping))
        .chain(
            extra
                .iter()
                .filter(|key| !matches!(key.as_str(), CREATED | LAST_REVIEWED | OWNER))
                .filter_map(|key| extra_key(mapping, key)),
        )
        .collect()
}

#[cfg(test)]
mod tests;
