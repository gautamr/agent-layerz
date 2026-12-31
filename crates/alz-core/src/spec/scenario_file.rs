//! A hidden scenario file (spec §9.6 "Hidden scenario files"), read only with `--scenarios`.

use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::finding::Problem;
use crate::spec::ids::{IdText, read_id};
use crate::spec::lines::Line;
use crate::spec::markdown::heading;
use crate::spec::model::IdAt;
use crate::spec::names::KebabName;
use crate::spec::rule::Rule;

/// What a hidden scenario names and what is wrong with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Read {
    /// The ids of its `Covers:` line.
    pub ids: Vec<IdAt>,
    pub problems: Vec<Problem>,
}

fn form(line: NonZeroU32, message: Message) -> Problem {
    Problem::at(line, Rule::HiddenScenarioForm, message)
}

fn missing(what: &'static str) -> Problem {
    Problem::whole(Rule::HiddenScenarioForm, Message::new("no ").then(what))
}

/// The ids of a `Covers:` line.
fn covers(line: NonZeroU32, list: &str) -> (Vec<IdAt>, Vec<Problem>) {
    if list.trim().is_empty() {
        return (
            Vec::new(),
            vec![form(line, Message::new("Covers needs at least one id"))],
        );
    }
    let (ids, problems) = list.split(',').map(str::trim).fold(
        (Vec::new(), Vec::new()),
        |(mut ids, mut problems), item| {
            match read_id(item) {
                IdText::Id(id) => ids.push(IdAt { id, line }),
                IdText::Broken | IdText::NotAnId => problems.push(Problem::at(
                    line,
                    Rule::IdGrammar,
                    Message::new("not a requirement id; an id is REQ-<PREFIX>-<number>"),
                )),
            }
            (ids, problems)
        },
    );
    (ids, problems)
}

/// Reads the hidden scenario `name`.
pub(super) fn read(lines: &[Line<'_>], name: &KebabName) -> Read {
    let unfenced: Vec<&Line<'_>> = lines.iter().filter(|line| !line.fenced).collect();
    let heading_problem = match unfenced.iter().find(|line| !line.is_blank()) {
        Some(first)
            if heading(first.text)
                .is_some_and(|found| found.level == 1 && found.text == name.as_str()) =>
        {
            None
        }
        Some(first) => Some(form(
            first.number,
            Message::new("the first line is not # ").then(MessagePart::printable(name)),
        )),
        None => Some(missing("heading")),
    };
    let covers_line = unfenced.iter().find_map(|line| {
        line.text
            .strip_prefix("Covers:")
            .map(|list| (line.number, list))
    });
    let (ids, covers_problems) = covers_line.map_or_else(
        || (Vec::new(), vec![missing("Covers line")]),
        |(line, list)| covers(line, list),
    );
    let runs_against = unfenced
        .iter()
        .any(|line| line.text.starts_with("Runs against: "));
    let sections = ["Steps", "Expected", "Judge"].into_iter().filter(|wanted| {
        !unfenced.iter().any(|line| {
            heading(line.text).is_some_and(|found| found.level == 2 && found.text == *wanted)
        })
    });
    let problems = heading_problem
        .into_iter()
        .chain(covers_problems)
        .chain((!runs_against).then(|| missing("Runs against line")))
        .chain(sections.map(|section| {
            Problem::whole(
                Rule::HiddenScenarioForm,
                Message::new("no ").then(section).then(" section"),
            )
        }))
        .collect();
    Read { ids, problems }
}
