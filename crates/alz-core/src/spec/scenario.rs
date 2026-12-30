//! A scenario of a requirement block (spec §9.6 "Scenarios"): a `Scenario:` line and the steps
//! after it up to the first blank line. alz checks its form, never its values.

use std::num::NonZeroU32;

use crate::diagnostic::Message;
use crate::spec::finding::Problem;
use crate::spec::ids::{IdText, read_id};
use crate::spec::lines::Line;
use crate::spec::names::ReqId;
use crate::spec::rule::Rule;

/// The kind a step starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    Given,
    When,
    Then,
}

/// What a step line starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Is(Kind),
    And,
}

fn step_of(text: &str) -> Option<Step> {
    let text = text.trim_start();
    [
        ("Given ", Step::Is(Kind::Given)),
        ("When ", Step::Is(Kind::When)),
        ("Then ", Step::Is(Kind::Then)),
        ("And ", Step::And),
    ]
    .into_iter()
    .find_map(|(word, step)| text.starts_with(word).then_some(step))
}

/// The name of a scenario line and the tag at its end: `(<text starting with REQ->)`.
fn name_and_tag(rest: &str) -> (&str, Option<&str>) {
    let trimmed = rest.trim();
    trimmed
        .strip_suffix(')')
        .and_then(|inside| inside.rsplit_once('('))
        .filter(|(_, tag)| tag.starts_with("REQ-"))
        .map_or((trimmed, None), |(name, tag)| (name.trim(), Some(tag)))
}

fn form(line: NonZeroU32, message: &'static str) -> Problem {
    Problem::at(line, Rule::ScenarioForm, Message::new(message))
}

/// Checks one scenario: `first` is its `Scenario:` line and `steps` the lines after it up to the
/// first blank line. `id` is the id of the block it stands in.
pub(super) fn check(first: &Line<'_>, steps: &[&Line<'_>], id: &ReqId) -> Vec<Problem> {
    let rest = first.text.strip_prefix("Scenario:").unwrap_or_default();
    let (name, tag) = name_and_tag(rest);
    let name_problems = if name.is_empty() {
        vec![form(first.number, "a scenario needs a name")]
    } else {
        Vec::new()
    };
    let tag_problems = tag.map_or_else(Vec::new, |tag| match read_id(tag) {
        IdText::Id(named) if named == *id => Vec::new(),
        IdText::Id(_) => vec![form(first.number, "the tag names another requirement")],
        IdText::Broken | IdText::NotAnId => vec![Problem::at(
            first.number,
            Rule::IdGrammar,
            Message::new("not a requirement id; an id is REQ-<PREFIX>-<number>"),
        )],
    });
    // Each step takes the kind it starts with, or the kind of the step it continues.
    let resolved: Vec<(&Line<'_>, Option<Kind>)> = steps
        .iter()
        .scan(None::<Kind>, |previous, line| {
            let kind = match step_of(line.text) {
                Some(Step::Is(kind)) => Some(kind),
                Some(Step::And) => *previous,
                None => None,
            };
            if step_of(line.text).is_some() {
                *previous = kind;
            }
            Some((*line, kind))
        })
        .collect();
    let step_problems = steps.iter().zip(&resolved).filter_map(|(line, (_, kind))| {
        match (step_of(line.text), kind) {
            (None, _) => Some(form(
                line.number,
                "a step starts with Given, When, Then or And",
            )),
            (Some(Step::And), None) => Some(form(line.number, "And needs a step before it")),
            (Some(Step::And), Some(Kind::When)) => Some(form(
                line.number,
                "And continues a Given or a Then, never the When",
            )),
            (Some(Step::And | Step::Is(_)), _) => None,
        }
    });
    let count = |wanted: Kind| {
        steps
            .iter()
            .filter(|line| step_of(line.text) == Some(Step::Is(wanted)))
            .count()
    };
    let order_problem = resolved
        .iter()
        .scan(None::<Kind>, |highest, (line, kind)| {
            let broken = kind.is_some_and(|kind| highest.is_some_and(|seen| kind < seen));
            *highest = (*highest).max(*kind);
            Some(broken.then(|| {
                form(
                    line.number,
                    "the steps are not in the order Given, When, Then",
                )
            }))
        })
        .flatten()
        .next();
    let count_problems = [
        (count(Kind::Given) == 0).then(|| form(first.number, "a scenario needs a Given")),
        (count(Kind::When) != 1).then(|| form(first.number, "a scenario needs exactly one When")),
        (count(Kind::Then) == 0).then(|| form(first.number, "a scenario needs a Then")),
    ];
    name_problems
        .into_iter()
        .chain(tag_problems)
        .chain(count_problems.into_iter().flatten())
        .chain(order_problem)
        .chain(step_problems)
        .collect()
}
