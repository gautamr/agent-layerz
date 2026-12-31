//! A file cut into the parts that headings of level 1 and 2 start (spec §9.6 "Markdown as alz reads
//! it"). A part borrows its lines from the file, so cutting copies nothing.

use crate::spec::lines::Line;
use crate::spec::markdown::{Heading, heading};

/// A heading of level 1 or 2 with the lines up to the next one; the part before the first heading
/// has none. Every line stays in its part, the fenced ones too, so a rule can look at them.
#[derive(Debug, Clone, Copy)]
pub(super) struct Part<'l, 'a> {
    pub heading: Option<(&'l Line<'a>, Heading<'a>)>,
    pub lines: &'l [Line<'a>],
}

/// The heading of level 1 or 2 that an unfenced line is.
fn part_heading<'l, 'a>(line: &'l Line<'a>) -> Option<(&'l Line<'a>, Heading<'a>)> {
    if line.fenced {
        None
    } else {
        heading(line.text)
            .filter(|found| found.level <= 2)
            .map(|found| (line, found))
    }
}

/// Cuts `lines` at each heading of level 1 or 2 outside fenced code.
pub(super) fn parts<'l, 'a>(lines: &'l [Line<'a>]) -> Vec<Part<'l, 'a>> {
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(_, line)| part_heading(line).is_some())
        .map(|(at, _)| at)
        .collect();
    let first_end = starts.first().copied().unwrap_or(lines.len());
    let before = Part {
        heading: None,
        lines: lines.get(..first_end).unwrap_or_default(),
    };
    std::iter::once(before)
        .chain(starts.iter().enumerate().filter_map(|(nth, at)| {
            let end = starts
                .get(nth.saturating_add(1))
                .copied()
                .unwrap_or(lines.len());
            Some(Part {
                heading: part_heading(lines.get(*at)?),
                lines: lines.get(at.saturating_add(1)..end)?,
            })
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::parts;
    use crate::spec::lines::lines;

    #[test]
    fn a_file_is_cut_at_headings_of_level_one_and_two_outside_fenced_code() {
        let text = "intro\n# a\nx\n```\n## hidden\n```\n### three\n## b\ny\n";
        let found = lines(text);
        let cut = parts(&found);
        let shape: Vec<(Option<u8>, usize)> = cut
            .iter()
            .map(|part| (part.heading.map(|(_, found)| found.level), part.lines.len()))
            .collect();
        assert_eq!(shape, [(None, 1), (Some(1), 5), (Some(2), 1)]);
    }

    #[test]
    fn a_file_that_starts_with_a_heading_has_an_empty_part_before_it() {
        let found = lines("# a\n");
        let cut = parts(&found);
        assert_eq!(cut.len(), 2);
        assert!(cut.first().is_some_and(|part| part.lines.is_empty()));
    }
}
