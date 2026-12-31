//! A living capability spec, `specs/<context>/spec.md` (spec §9.6 "Requirement blocks"): the
//! blocks stand under the level-2 heading `## Requirements`.

use crate::spec::blocks::{BlockKind, Read, read};
use crate::spec::lines::Line;
use crate::spec::markdown::heading;

/// The lines under a `## Requirements` heading, up to the next heading of level 1 or 2.
fn requirements_region<'a>(lines: &[Line<'a>]) -> Vec<Line<'a>> {
    lines
        .iter()
        .scan(false, |inside, line| {
            let found = if line.fenced {
                None
            } else {
                heading(line.text)
            };
            match found {
                Some(found) if found.level <= 2 => {
                    *inside = found.level == 2 && found.text == "Requirements";
                    Some(None)
                }
                Some(_) | None => Some((*inside).then_some(*line)),
            }
        })
        .flatten()
        .collect()
}

/// The requirements of a living spec and what is wrong with them.
pub(super) fn read_spec(lines: &[Line<'_>]) -> Read {
    read(&requirements_region(lines), BlockKind::Living)
}
