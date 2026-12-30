//! Intake files (spec §9.6 "Intake files"): one per screen and one per document or discussion,
//! each a front matter block and fixed tables whose items cite their source and map to a
//! requirement.

use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::finding::Problem;
use crate::spec::front_matter::{FrontMatter, split};
use crate::spec::ids::{IdText, read_id};
use crate::spec::lines::Line;
use crate::spec::markdown::{Table, first_table, heading};
use crate::spec::markers::is_marker_cell;
use crate::spec::model::IdAt;
use crate::spec::names::{KebabName, SourceId};
use crate::spec::rule::Rule;
use crate::yaml::{Mapping, Node, Value};

/// Which intake file it is.
#[derive(Debug, Clone, Copy)]
pub(super) enum Kind<'k> {
    /// `<context>/screens/<screen>.md`.
    Screen(&'k KebabName),
    /// `<context>/sources/<source-id>.md`.
    Source(&'k SourceId),
}

/// A state image a States row names, for this screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ImageUse {
    pub line: NonZeroU32,
    pub name: String,
}

/// What an intake file holds and what is wrong with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Read {
    /// The ids the front matter and the Requirement cells name.
    pub ids: Vec<IdAt>,
    /// The lines of the `needs requirement` cells.
    pub needs_requirement: Vec<NonZeroU32>,
    /// The images the States table names.
    pub images: Vec<ImageUse>,
    pub problems: Vec<Problem>,
}

impl Read {
    fn push(&mut self, problem: Problem) {
        self.problems.push(problem);
    }
}

/// Which columns of a table carry which check.
#[derive(Debug, Clone, Copy, Default)]
struct Columns {
    source: Option<usize>,
    cited: Option<usize>,
    status: Option<usize>,
    image: Option<usize>,
    requirement: Option<usize>,
}

struct TableSpec {
    heading: &'static str,
    header: &'static [&'static str],
    columns: Columns,
}

const SCREEN_TABLES: [TableSpec; 4] = [
    TableSpec {
        heading: "Fields",
        header: &[
            "Field (as shown)",
            "Meaning",
            "Type",
            "Unit / format",
            "Empty allowed",
            "Source",
            "Requirement",
        ],
        columns: Columns {
            source: Some(5),
            cited: None,
            status: None,
            image: None,
            requirement: Some(6),
        },
    },
    TableSpec {
        heading: "States",
        header: &["State", "Shown when", "Image", "Requirement"],
        columns: Columns {
            source: None,
            cited: None,
            status: None,
            image: Some(2),
            requirement: Some(3),
        },
    },
    TableSpec {
        heading: "Actions and navigation",
        header: &["Action", "Result", "Requirement"],
        columns: Columns {
            source: None,
            cited: None,
            status: None,
            image: None,
            requirement: Some(2),
        },
    },
    TableSpec {
        heading: "Text keys",
        header: &["Key", "Text shown", "Notes (plural, variables, max length)"],
        columns: Columns {
            source: None,
            cited: None,
            status: None,
            image: None,
            requirement: None,
        },
    },
];

const SOURCE_TABLES: [TableSpec; 3] = [
    TableSpec {
        heading: "Candidate requirements",
        header: &[
            "#",
            "As the source states it",
            "Cited at",
            "Status",
            "Requirement",
        ],
        columns: Columns {
            source: None,
            cited: Some(2),
            status: Some(3),
            image: None,
            requirement: Some(4),
        },
    },
    TableSpec {
        heading: "Rules",
        header: &["Rule", "Cited at", "Status", "Requirement"],
        columns: Columns {
            source: None,
            cited: Some(1),
            status: Some(2),
            image: None,
            requirement: Some(3),
        },
    },
    TableSpec {
        heading: "Terms",
        header: &["Term", "Meaning as the source uses it", "Cited at"],
        columns: Columns {
            source: None,
            cited: Some(2),
            status: None,
            image: None,
            requirement: None,
        },
    },
];

fn front_problem(line: NonZeroU32, message: Message) -> Problem {
    Problem::at(line, Rule::IntakeFrontMatter, message)
}

fn not_an_id(line: NonZeroU32) -> Problem {
    Problem::at(
        line,
        Rule::IdGrammar,
        Message::new("not a requirement id; an id is REQ-<PREFIX>-<number>"),
    )
}

/// The line of a node of the front matter block, which starts on line 2 of the file.
fn file_line(node: &Node) -> NonZeroU32 {
    NonZeroU32::new(node.at().line().saturating_add(1)).unwrap_or(NonZeroU32::MIN)
}

/// The value of a key, with the line of the key; a null value counts as absent.
fn field<'a>(mapping: &'a Mapping, key: &str) -> Option<(NonZeroU32, &'a Node)> {
    mapping
        .entries()
        .find(|(name, _)| matches!(name.value(), Value::Text(text) if text == key))
        .filter(|(_, value)| !matches!(value.value(), Value::Null))
        .map(|(name, value)| (file_line(name), value))
}

/// What a text key must be.
enum Need<'k> {
    Text,
    OneOf(&'static [&'static str], &'static str),
    SourceId(&'k SourceId),
}

fn check_text_key(mapping: &Mapping, key: &'static str, need: &Need<'_>) -> Option<Problem> {
    let first = NonZeroU32::MIN;
    match field(mapping, key) {
        None => Some(front_problem(first, Message::new(key).then(" is missing"))),
        Some((line, node)) => match (node.value(), need) {
            (Value::Text(text), _) if text.trim().is_empty() => {
                Some(front_problem(line, Message::new(key).then(" is empty")))
            }
            (Value::Text(text), Need::OneOf(allowed, said)) => (!allowed.contains(&text.as_str()))
                .then(|| front_problem(line, Message::new(key).then(" is not ").then(*said))),
            (Value::Text(text), Need::SourceId(id)) => (text != id.as_str())
                .then(|| front_problem(line, Message::new(key).then(" is not the id of the file"))),
            (Value::Text(_), Need::Text) => None,
            (
                Value::Null
                | Value::Bool(_)
                | Value::Int(_)
                | Value::Float(_)
                | Value::Seq(_)
                | Value::Map(_),
                _,
            ) => Some(front_problem(line, Message::new(key).then(" is not text"))),
        },
    }
}

/// The ids of `requirements` and what is wrong with the key.
fn check_requirements(mapping: &Mapping) -> (Vec<IdAt>, Vec<Problem>) {
    match field(mapping, "requirements") {
        None => (
            Vec::new(),
            vec![front_problem(
                NonZeroU32::MIN,
                Message::new("requirements is missing"),
            )],
        ),
        Some((line, node)) => match node.value() {
            Value::Seq(items) => {
                items
                    .iter()
                    .fold((Vec::new(), Vec::new()), |(mut ids, mut problems), item| {
                        let at = file_line(item);
                        match item.value() {
                            Value::Text(text) => match read_id(text) {
                                IdText::Id(id) => ids.push(IdAt { id, line: at }),
                                IdText::Broken | IdText::NotAnId => problems.push(not_an_id(at)),
                            },
                            Value::Null
                            | Value::Bool(_)
                            | Value::Int(_)
                            | Value::Float(_)
                            | Value::Seq(_)
                            | Value::Map(_) => problems.push(not_an_id(at)),
                        }
                        (ids, problems)
                    })
            }
            Value::Null
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Text(_)
            | Value::Map(_) => (
                Vec::new(),
                vec![front_problem(
                    line,
                    Message::new("requirements is not a list"),
                )],
            ),
        },
    }
}

fn check_front_matter(front: &FrontMatter, kind: Kind<'_>) -> (Vec<IdAt>, Vec<Problem>) {
    let first = NonZeroU32::MIN;
    match front {
        FrontMatter::Absent => (
            Vec::new(),
            vec![front_problem(
                first,
                Message::new("front matter is missing"),
            )],
        ),
        FrontMatter::Unclosed => (
            Vec::new(),
            vec![front_problem(
                first,
                Message::new("front matter is not closed"),
            )],
        ),
        FrontMatter::Invalid => (
            Vec::new(),
            vec![front_problem(
                first,
                Message::new("front matter is not a YAML mapping"),
            )],
        ),
        FrontMatter::Valid(mapping) => {
            let keys: Vec<(&'static str, Need<'_>)> = match kind {
                Kind::Screen(_) => vec![
                    ("screen", Need::Text),
                    (
                        "kind",
                        Need::OneOf(&["design", "product"], "design or product"),
                    ),
                    ("source", Need::Text),
                    ("purpose", Need::Text),
                ],
                Kind::Source(id) => vec![
                    ("source", Need::SourceId(id)),
                    (
                        "kind",
                        Need::OneOf(&["document", "discussion"], "document or discussion"),
                    ),
                    ("title", Need::Text),
                    ("covers", Need::Text),
                ],
            };
            let (ids, requirement_problems) = check_requirements(mapping);
            let problems = keys
                .iter()
                .filter_map(|(key, need)| check_text_key(mapping, key, need))
                .chain(requirement_problems)
                .collect();
            (ids, problems)
        }
    }
}

/// The lines of the level-2 section `name` and the line of its heading.
fn section<'a>(body: &[Line<'a>], name: &str) -> Option<(NonZeroU32, Vec<Line<'a>>)> {
    let at = body.iter().position(|line| {
        !line.fenced
            && heading(line.text).is_some_and(|found| found.level == 2 && found.text == name)
    })?;
    let line = body.get(at)?.number;
    let lines = body
        .iter()
        .skip(at.saturating_add(1))
        .take_while(|line| line.fenced || heading(line.text).is_none_or(|found| found.level > 2))
        .copied()
        .collect();
    Some((line, lines))
}

fn table_problem(line: NonZeroU32, message: Message) -> Problem {
    Problem::at(line, Rule::IntakeTable, message)
}

const SOURCES: [&str; 4] = ["API", "computed by API", "app", "static"];

/// The status of an item: `proposed`, `asked`, `assumed` or `decided (who, where)`.
fn status_problem(cell: &str, line: NonZeroU32) -> Option<Problem> {
    match cell {
        "proposed" | "asked" | "assumed" => None,
        other => match other.strip_prefix("decided") {
            Some(rest) => {
                let who = rest
                    .strip_prefix(" (")
                    .and_then(|inside| inside.strip_suffix(')'))
                    .filter(|inside| !inside.trim().is_empty());
                who.is_none().then(|| {
                    Problem::at(
                        line,
                        Rule::ItemStatus,
                        Message::new("decided needs who decided and where"),
                    )
                })
            }
            None => Some(Problem::at(
                line,
                Rule::ItemStatus,
                Message::new("the Status cell is not proposed, asked, assumed or decided"),
            )),
        },
    }
}

fn check_row(read: &mut Read, kind: Kind<'_>, columns: Columns, line: NonZeroU32, cells: &[&str]) {
    let cell = |column: Option<usize>| column.and_then(|at| cells.get(at).copied());
    if let Some(source) = cell(columns.source)
        && !SOURCES.contains(&source)
    {
        read.push(Problem::at(
            line,
            Rule::ItemSource,
            Message::new("the Source cell is not API, computed by API, app or static"),
        ));
    }
    if let Some(cited) = cell(columns.cited)
        && cited.is_empty()
    {
        read.push(Problem::at(
            line,
            Rule::ItemSource,
            Message::new("the Cited at cell is empty"),
        ));
    }
    if let Some(status) = cell(columns.status) {
        read.problems.extend(status_problem(status, line));
    }
    if let (Some(image), Kind::Screen(screen)) = (cell(columns.image), kind)
        && let Some(stem) = image.strip_suffix(".png")
    {
        let named = stem
            .strip_prefix(screen.as_str())
            .and_then(|rest| rest.strip_prefix("--"))
            .is_some_and(|state| KebabName::try_from(state).is_ok());
        if named {
            read.images.push(ImageUse {
                line,
                name: image.to_owned(),
            });
        } else {
            read.push(Problem::at(
                line,
                Rule::StateImage,
                Message::new("the image is not named ")
                    .then(MessagePart::printable(screen))
                    .then("--<state>.png for this screen"),
            ));
        }
    }
    if let Some(requirement) = cell(columns.requirement) {
        match read_id(requirement) {
            IdText::Id(id) => read.ids.push(IdAt { id, line }),
            IdText::Broken => read.push(not_an_id(line)),
            IdText::NotAnId if requirement == "needs requirement" => {
                read.needs_requirement.push(line);
            }
            IdText::NotAnId if is_marker_cell(requirement) => {}
            IdText::NotAnId => read.push(Problem::at(
                line,
                Rule::ItemMapping,
                Message::new(
                    "the item is not mapped to a requirement, needs requirement or a marker",
                ),
            )),
        }
    }
}

fn check_table(read: &mut Read, kind: Kind<'_>, spec: &TableSpec, body: &[Line<'_>]) {
    let Some((heading_line, lines)) = section(body, spec.heading) else {
        read.push(Problem::whole(
            Rule::IntakeTable,
            Message::new("the ")
                .then(spec.heading)
                .then(" section is missing"),
        ));
        return;
    };
    let Some(table) = first_table(&lines) else {
        read.push(table_problem(
            heading_line,
            Message::new("the ")
                .then(spec.heading)
                .then(" table is missing"),
        ));
        return;
    };
    if !has_header(&table, spec.header) {
        read.push(table_problem(
            table.header_line,
            Message::new("the ")
                .then(spec.heading)
                .then(" table does not have the header of the format"),
        ));
        return;
    }
    for (line, cells) in &table.rows {
        if cells.len() == spec.header.len() {
            check_row(read, kind, spec.columns, *line, cells);
        } else {
            read.push(table_problem(
                *line,
                Message::new("a row of the ")
                    .then(spec.heading)
                    .then(" table does not have ")
                    .then(spec.header.len())
                    .then(" cells"),
            ));
        }
    }
}

fn has_header(table: &Table<'_>, header: &[&str]) -> bool {
    table.header.iter().eq(header.iter())
}

/// Reads an intake file.
pub(super) fn read(lines: &[Line<'_>], kind: Kind<'_>) -> Read {
    let (front, body) = split(lines);
    let (ids, problems) = check_front_matter(&front, kind);
    let mut read = Read {
        ids,
        problems,
        ..Read::default()
    };
    let specs: &[TableSpec] = match kind {
        Kind::Screen(_) => &SCREEN_TABLES,
        Kind::Source(_) => &SOURCE_TABLES,
    };
    for spec in specs {
        check_table(&mut read, kind, spec, body);
    }
    read
}
