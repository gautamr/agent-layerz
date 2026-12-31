//! A living architecture, `specs/<context>/architecture.md` (spec §9.6 "The living architecture"):
//! the element blocks stand under the level-2 heading `## Elements`; the rest of the file is prose
//! for people, which lint checks only for markers and links.

use crate::diagnostic::Message;
use crate::spec::element::{ElementKind, read_elements};
use crate::spec::finding::Problem;
use crate::spec::lines::Scanned;
use crate::spec::model::Architecture;
use crate::spec::parts::parts;
use crate::spec::rule::Rule;

/// The elements of a living architecture and what is wrong with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct ReadArchitecture {
    pub architecture: Architecture,
    pub problems: Vec<Problem>,
}

/// Reads an `architecture.md`.
pub(super) fn read_architecture(scanned: &Scanned<'_>) -> ReadArchitecture {
    let sections = parts(&scanned.lines).into_iter().filter(|part| {
        part.heading
            .as_ref()
            .is_some_and(|(_, found)| found.level == 2 && found.text == "Elements")
    });
    let mut read = ReadArchitecture::default();
    for (nth, part) in sections.enumerate() {
        if let Some((line, _)) = part.heading.as_ref()
            && nth > 0
        {
            read.problems.push(Problem::at(
                line.number,
                Rule::ElementForm,
                Message::new("the file holds one ## Elements heading"),
            ));
        }
        let found = read_elements(part.lines, ElementKind::Living);
        read.problems.extend(found.problems);
        read.architecture.elements.extend(found.elements);
    }
    read.problems.extend(scanned.unclosed.iter().map(|open| {
        Problem::at(
            open.line,
            Rule::ElementForm,
            Message::new("a fenced code block does not close"),
        )
    }));
    read
}
