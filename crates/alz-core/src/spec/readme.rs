//! `specs/README.md` (spec §9.6 "The contexts"): the one table that names the contexts, their
//! prefixes, their specs and their owner roles.

use std::collections::BTreeMap;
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

/// The rows that passed, with an index by context and by prefix, so a lookup does not scan the
/// table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Rows {
    ordered: Vec<ContextRow>,
    by_context: BTreeMap<ContextName, usize>,
    by_prefix: BTreeMap<Prefix, usize>,
}

impl Rows {
    /// The rows in the order of the table.
    pub fn iter(&self) -> impl Iterator<Item = &ContextRow> + '_ {
        self.ordered.iter()
    }

    /// Whether a row names `context`.
    pub fn has_context(&self, context: &ContextName) -> bool {
        self.by_context.contains_key(context)
    }

    fn has_prefix(&self, prefix: &Prefix) -> bool {
        self.by_prefix.contains_key(prefix)
    }

    fn with(mut self, row: ContextRow) -> Self {
        let at = self.ordered.len();
        self.by_context.insert(row.context.clone(), at);
        self.by_prefix.insert(row.prefix.clone(), at);
        self.ordered.push(row);
        self
    }

    fn row(&self, at: Option<&usize>) -> Option<&ContextRow> {
        at.and_then(|at| self.ordered.get(*at))
    }
}

/// What the README says about the contexts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Contexts {
    /// There is no usable table, so every rule that needs the contexts is undecided.
    Unknown,
    /// The rows that passed.
    Known(Rows),
}

impl Contexts {
    /// The prefix of a context, when the table gives one.
    pub fn prefix_of(&self, context: &ContextName) -> Option<&Prefix> {
        match self {
            Self::Unknown => None,
            Self::Known(rows) => rows
                .row(rows.by_context.get(context))
                .map(|row| &row.prefix),
        }
    }

    /// The context a prefix belongs to, when the table gives one.
    pub fn context_of(&self, prefix: &Prefix) -> Option<&ContextName> {
        match self {
            Self::Unknown => None,
            Self::Known(rows) => rows.row(rows.by_prefix.get(prefix)).map(|row| &row.context),
        }
    }
}

fn row_problem(line: NonZeroU32, message: Message) -> Problem {
    Problem::at(line, Rule::ContextTable, message)
}

/// Why a row is not one: the first rule it breaks.
fn check_row(cells: &[&str], line: NonZeroU32, seen: &Rows) -> Result<ContextRow, Problem> {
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
    if seen.has_context(&context) {
        return Err(row_problem(
            line,
            Message::new("the context ")
                .then(MessagePart::printable(&context))
                .then(" is in two rows"),
        ));
    }
    if seen.has_prefix(&prefix) {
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
                (Rows::default(), Vec::new()),
                |(rows, mut problems), (line, cells)| match check_row(cells, *line, &rows) {
                    Ok(row) => (rows.with(row), problems),
                    Err(problem) => {
                        problems.push(problem);
                        (rows, problems)
                    }
                },
            );
            (Contexts::Known(rows), problems)
        }
    }
}
