//! The merge of the `MEMORY.md` indexes (spec §7.14 "The plan"). Lines are bytes: an index is
//! never required to be UTF-8, and a line is added as it was written.

use std::borrow::Cow;
use std::collections::BTreeSet;

use crate::leak_guard::text::{MalformedUtf16, strict_utf16};
use crate::memory::migrate::NoteName;

/// The result of merging indexes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedIndex {
    bytes: Vec<u8>,
    added: usize,
}

impl MergedIndex {
    /// The merged index.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The number of lines the merge added that are not blank.
    #[must_use]
    pub const fn added(&self) -> usize {
        self.added
    }
}

/// `text` with a backslash before each character of `special`, as `CommonMark` escapes them.
fn escaped(text: &str, special: &[char]) -> String {
    text.chars()
        .flat_map(|character| {
            special
                .contains(&character)
                .then_some('\\')
                .into_iter()
                .chain([character])
        })
        .collect()
}

/// The index line of a note kept under another name:
/// `- [<name> (migrated copy)](<<stem>.alz-<h>.md>)`. The link target is written in `<...>`, so a
/// name with a space or a `)` is still one `CommonMark` link; `\`, `[` and `]` are escaped in the
/// text, `\`, `<` and `>` in the target.
#[must_use]
pub fn keep_both_line(original: &NoteName, kept_as: &NoteName) -> String {
    format!(
        "- [{} (migrated copy)](<{}>)",
        escaped(original.as_str(), &['\\', '[', ']']),
        escaped(kept_as.as_str(), &['\\', '<', '>'])
    )
}

/// An index that starts with a UTF-16 byte order mark but is not well-formed UTF-16.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct UndecodableIndex;

/// The index `bytes` as UTF-8 bytes: unchanged when it is not UTF-16, and the text of a
/// well-formed UTF-16 index (the byte order mark left out) otherwise. A merge works on lines of
/// bytes split at `0x0A`, which are not lines in UTF-16, so a UTF-16 index is converted first.
pub(super) fn utf8_index(bytes: &[u8]) -> Result<Cow<'_, [u8]>, UndecodableIndex> {
    match strict_utf16(bytes) {
        None => Ok(Cow::Borrowed(bytes)),
        Some(Ok(text)) => Ok(Cow::Owned(text.into_bytes())),
        Some(Err(MalformedUtf16)) => Err(UndecodableIndex),
    }
}

fn lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes
        .split_inclusive(|byte| *byte == b'\n')
        .map(|line| line.strip_suffix(b"\n").unwrap_or(line))
}

/// A line without a leading UTF-8 byte order mark, which is part of no line's text.
fn without_bom(line: &[u8]) -> &[u8] {
    line.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(line)
}

/// A line without a byte order mark and its trailing white space: the form in which lines are
/// compared.
fn trimmed(line: &[u8]) -> &[u8] {
    without_bom(line).trim_ascii_end()
}

fn non_blank(bytes: &[u8]) -> usize {
    lines(bytes)
        .filter(|line| !trimmed(line).is_empty())
        .count()
}

/// The merged index so far: the bytes and the set of lines already in them.
struct Merging {
    bytes: Vec<u8>,
    seen: BTreeSet<Vec<u8>>,
}

impl Merging {
    fn start(bytes: Vec<u8>) -> Self {
        let seen = lines(&bytes)
            .map(trimmed)
            .filter(|line| !line.is_empty())
            .map(<[u8]>::to_vec)
            .collect();
        Self { bytes, seen }
    }

    fn ends_with_blank_line(&self) -> bool {
        self.bytes
            .strip_suffix(b"\n")
            .and_then(|body| body.rsplit(|byte| *byte == b'\n').next())
            .is_some_and(|last| trimmed(last).is_empty())
    }

    /// Adds `line` (not blank, not seen), after a blank line when `after_blank` and the result
    /// does not already end with one.
    fn push(mut self, line: &[u8], after_blank: bool) -> Self {
        if !self.bytes.is_empty() && !self.bytes.ends_with(b"\n") {
            self.bytes.push(b'\n');
        }
        if after_blank && !self.bytes.is_empty() && !self.ends_with_blank_line() {
            self.bytes.push(b'\n');
        }
        self.bytes.extend_from_slice(without_bom(line));
        self.bytes.push(b'\n');
        self.seen.insert(trimmed(line).to_vec());
        self
    }

    /// Adds each line of `source` that is not already there, in order. A blank line is kept only
    /// as the separator before a line that is added after it.
    fn add_lines<'a>(self, source: impl Iterator<Item = &'a [u8]>) -> Self {
        source
            .fold((self, false), |(merging, after_blank), line| {
                if trimmed(line).is_empty() {
                    (merging, true)
                } else if merging.seen.contains(trimmed(line)) {
                    (merging, after_blank)
                } else {
                    (merging.push(line, after_blank), false)
                }
            })
            .0
    }
}

/// Merges the `MEMORY.md` indexes (spec §7.14 "The plan"). With no `store` index, the first
/// non-empty one of `sources` is taken byte for byte; then each source in turn, and then each of
/// `extra` (the lines for kept-both notes), adds the lines that are not already there, trailing
/// white space ignored. A blank line is added only as the separator before an added line, and
/// never after a blank one.
///
/// The store's index is a prefix of the result, and merging the result with the same inputs
/// again changes nothing.
#[must_use]
pub fn merge_index(store: Option<&[u8]>, sources: &[&[u8]], extra: &[String]) -> MergedIndex {
    let (base, later): (&[u8], &[&[u8]]) = match store {
        Some(store) => (store, sources),
        None => sources
            .iter()
            .position(|source| !source.is_empty())
            .and_then(|at| sources.get(at..))
            .and_then(<[&[u8]]>::split_first)
            .map_or((&[], sources), |(first, rest)| (first, rest)),
    };
    let merged = later
        .iter()
        .fold(Merging::start(base.to_vec()), |merging, source| {
            merging.add_lines(lines(source))
        })
        .add_lines(extra.iter().map(String::as_bytes));
    MergedIndex {
        added: non_blank(&merged.bytes).saturating_sub(store.map_or(0, non_blank)),
        bytes: merged.bytes,
    }
}
