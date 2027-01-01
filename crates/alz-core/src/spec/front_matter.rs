//! The front matter block of an intake file (spec §9.6 "Markdown as alz reads it", §9.5
//! "Front matter"): a first line `---`, after an optional byte order mark, up to the next line that
//! is `---` or `...`, read as YAML with the limits of §7.13.

use crate::spec::lines::Line;
use crate::yaml::{Mapping, Value, YamlText, parse};

/// What the first lines of a file hold.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum FrontMatter {
    /// The first line is not `---`.
    Absent,
    /// The block opens and no later line closes it.
    Unclosed,
    /// The block does not parse, or is not a mapping.
    Invalid,
    /// The block is a mapping (an empty block is an empty mapping).
    Valid(Mapping),
}

fn is_marker(text: &str, marker: &str) -> bool {
    text.trim_end_matches(' ') == marker
}

/// The front matter of `lines` and the lines after the block (all of them when there is no closed
/// block).
pub(super) fn split<'l, 'a>(lines: &'l [Line<'a>]) -> (FrontMatter, &'l [Line<'a>]) {
    let opens = lines
        .first()
        .is_some_and(|first| is_marker(first.text.trim_start_matches('\u{feff}'), "---"));
    if !opens {
        return (FrontMatter::Absent, lines);
    }
    let rest = lines.get(1..).unwrap_or_default();
    match rest
        .iter()
        .position(|line| is_marker(line.text, "---") || is_marker(line.text, "..."))
    {
        None => (FrontMatter::Unclosed, lines),
        Some(closing) => {
            let inside = rest
                .get(..closing)
                .unwrap_or_default()
                .iter()
                .map(|line| line.text)
                .collect::<Vec<_>>()
                .join("\n");
            let after = rest.get(closing.saturating_add(1)..).unwrap_or_default();
            let parsed = YamlText::from_bytes(inside.as_bytes())
                .ok()
                .and_then(|text| parse(&text).ok());
            let front = match parsed.map(crate::yaml::Node::into_parts) {
                Some((Value::Map(mapping), _)) => FrontMatter::Valid(mapping),
                Some((Value::Null, _)) => FrontMatter::Valid(Mapping::default()),
                Some(_) | None => FrontMatter::Invalid,
            };
            (front, after)
        }
    }
}
