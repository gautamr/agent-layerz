//! `specs/README.md` (spec §9.6 "The contexts"): the one table that names the contexts, their
//! prefixes, their specs and their owner roles.

use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::finding::Problem;
use crate::spec::lines::Line;
use crate::spec::markdown::tables;
use crate::spec::names::{ContextName, Prefix, RoleName};
use crate::spec::rule::Rule;

/// The header of the table.
const HEADER: [&str; 4] = ["Context", "Prefix", "Spec", "Owner role"];

/// One row of the table that passed every rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ContextRow {
    pub context: ContextName,
    pub prefix: Prefix,
    pub line: NonZeroU32,
}

/// What the README says about the contexts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Contexts {
    /// There is no usable table, so every rule that needs the contexts is undecided.
    Unknown,
    /// The rows that passed.
    Known(Vec<ContextRow>),
}

impl Contexts {
    /// The prefix of a context, when the table gives one.
    pub fn prefix_of(&self, context: &ContextName) -> Option<&Prefix> {
        match self {
            Self::Unknown => None,
            Self::Known(rows) => rows
                .iter()
                .find(|row| row.context == *context)
                .map(|row| &row.prefix),
        }
    }

    /// The context a prefix belongs to, when the table gives one.
    pub fn context_of(&self, prefix: &Prefix) -> Option<&ContextName> {
        match self {
            Self::Unknown => None,
            Self::Known(rows) => rows
                .iter()
                .find(|row| row.prefix == *prefix)
                .map(|row| &row.context),
        }
    }
}

fn row_problem(line: NonZeroU32, message: Message) -> Problem {
    Problem::at(line, Rule::ContextTable, message)
}

/// Why a row is not one: the first rule it breaks.
fn check_row(cells: &[&str], line: NonZeroU32, seen: &[ContextRow]) -> Result<ContextRow, Problem> {
    let [context, prefix, spec, role] = cells else {
        return Err(row_problem(line, Message::new("a row needs four cells")));
    };
    let context = ContextName::try_from(*context).map_err(|_invalid| {
        row_problem(line, Message::new("the Context cell is not a context name"))
    })?;
    let prefix = Prefix::try_from(*prefix)
        .map_err(|_invalid| row_problem(line, Message::new("the Prefix cell is not a prefix")))?;
    if *spec != format!("{context}/spec.md") {
        return Err(row_problem(
            line,
            Message::new("the Spec cell is not <context>/spec.md"),
        ));
    }
    RoleName::try_from(*role)
        .map_err(|_invalid| row_problem(line, Message::new("the Owner role cell is not a role")))?;
    if seen.iter().any(|row| row.context == context) {
        return Err(row_problem(
            line,
            Message::new("the context ")
                .then(MessagePart::printable(&context))
                .then(" is in two rows"),
        ));
    }
    if seen.iter().any(|row| row.prefix == prefix) {
        return Err(row_problem(
            line,
            Message::new("the prefix ")
                .then(MessagePart::printable(&prefix))
                .then(" is in two rows"),
        ));
    }
    Ok(ContextRow {
        context,
        prefix,
        line,
    })
}

/// Reads the README: the contexts it names and the problems of its table.
pub(super) fn read(lines: &[Line<'_>]) -> (Contexts, Vec<Problem>) {
    let table = tables(lines)
        .into_iter()
        .find(|table| table.header == HEADER);
    match table {
        None => (
            Contexts::Unknown,
            vec![Problem::whole(
                Rule::ContextTable,
                Message::new("no table with the header | Context | Prefix | Spec | Owner role |"),
            )],
        ),
        Some(table) => {
            let (rows, problems) = table.rows.iter().fold(
                (Vec::new(), Vec::new()),
                |(mut rows, mut problems), (line, cells)| {
                    match check_row(cells, *line, &rows) {
                        Ok(row) => rows.push(row),
                        Err(problem) => problems.push(problem),
                    }
                    (rows, problems)
                },
            );
            (Contexts::Known(rows), problems)
        }
    }
}
