//! Provenance (spec §7.14 "Provenance"): where a copied note came from, as two frontmatter keys.
//! The frontmatter is never parsed as YAML: it is found and extended line by line, so a hostile
//! note cannot reach a YAML parser and the rest of the note is kept byte for byte.

use crate::leak_guard::text::has_utf16_mark;
use crate::memory::migrate::{NoteDigest, TildePath};

const MIGRATED_FROM: &str = "alz_migrated_from";
const SOURCE_SHA256: &str = "alz_source_sha256";
const FENCE: &[u8] = b"---";

/// The UTF-8 byte order mark, which belongs to the first line of a note.
const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// A frontmatter found at the top of a note: an opening `---` line closed by a later `---` line.
struct Frontmatter<'a> {
    /// The byte offset just after the opening line, where new keys go.
    after_opening: usize,
    /// The line ending of the opening line, which the inserted lines copy.
    line_ending: &'static str,
    /// The lines between the fences, without their line endings.
    inner: Vec<&'a [u8]>,
}

/// A line without its `\n` or `\r\n`.
fn content(line: &[u8]) -> &[u8] {
    let without_feed = line.strip_suffix(b"\n").unwrap_or(line);
    without_feed.strip_suffix(b"\r").unwrap_or(without_feed)
}

/// The UTF-8 byte order mark of `bytes`, when it has one, and the rest.
fn split_bom(bytes: &[u8]) -> (&[u8], &[u8]) {
    if bytes.starts_with(UTF8_BOM) {
        bytes.split_at(UTF8_BOM.len())
    } else {
        bytes.split_at(0)
    }
}

/// The frontmatter of `text` (a note without its byte order mark), when it starts with a `---`
/// line closed by a later `---` line.
fn frontmatter(text: &[u8]) -> Option<Frontmatter<'_>> {
    let mut lines = text.split_inclusive(|byte| *byte == b'\n');
    let opening = lines.next().filter(|line| content(line) == FENCE)?;
    let rest: Vec<&[u8]> = lines.collect();
    let closing = rest.iter().position(|line| content(line) == FENCE)?;
    Some(Frontmatter {
        after_opening: opening.len(),
        line_ending: if opening.ends_with(b"\r\n") {
            "\r\n"
        } else {
            "\n"
        },
        inner: rest
            .iter()
            .take(closing)
            .map(|line| content(line))
            .collect(),
    })
}

impl Frontmatter<'_> {
    /// The value written after `key:` in the first line that has the key.
    fn value_of(&self, key: &str) -> Option<&[u8]> {
        let prefix = [key.as_bytes(), b":"].concat();
        self.inner
            .iter()
            .find_map(|line| line.strip_prefix(prefix.as_slice()))
    }
}

/// `rest`, the note after its opening line, without the lines of `keys` in the frontmatter: each
/// `key:` line and the indented lines that continue its value. Nothing after the closing fence is
/// touched.
fn without_keys(rest: &[u8], keys: &[&str]) -> Vec<u8> {
    let prefixes: Vec<Vec<u8>> = keys
        .iter()
        .map(|key| [key.as_bytes(), b":"].concat())
        .collect();
    rest.split_inclusive(|byte| *byte == b'\n')
        .scan((false, false), |(closed, dropping), line| {
            let text = content(line);
            let indented = text
                .first()
                .is_some_and(|byte| *byte == b' ' || *byte == b'\t');
            let key_line = prefixes.iter().any(|prefix| text.starts_with(prefix));
            let drop = !*closed && (key_line || (*dropping && indented));
            *dropping = drop;
            *closed = *closed || text == FENCE;
            Some((!drop).then_some(line))
        })
        .flatten()
        .flatten()
        .copied()
        .collect()
}

/// The digest that `bytes` records in its frontmatter as `alz_source_sha256`, when the note has
/// the key with 64 lowercase hex digits (optionally quoted). A leading UTF-8 byte order mark is
/// part of the first line and is ignored.
#[must_use]
pub fn recorded_hash(bytes: &[u8]) -> Option<NoteDigest> {
    let (_, text) = split_bom(bytes);
    let fm = frontmatter(text)?;
    let value = fm.value_of(SOURCE_SHA256)?;
    let value = std::str::from_utf8(value).ok()?.trim();
    let unquoted = ['\'', '"']
        .into_iter()
        .find_map(|quote| value.strip_prefix(quote)?.strip_suffix(quote))
        .unwrap_or(value);
    NoteDigest::try_from(unquoted).ok()
}

/// The path that a copy's `alz_migrated_from` line records, when the line is exactly what
/// [`with_provenance`] writes: the path in single quotes, a `'` doubled, from `~/`.
fn recorded_path(line: &[u8]) -> Option<TildePath> {
    let value = std::str::from_utf8(content(line))
        .ok()?
        .strip_prefix(MIGRATED_FROM)?
        .strip_prefix(": '")?
        .strip_suffix('\'')?;
    TildePath::try_from(value.replace("''", "'").as_str()).ok()
}

/// `bytes` without the lines of alz's two provenance keys, with the indented lines that continue
/// them, in its frontmatter; the note unchanged when it has no closed frontmatter or starts with
/// a UTF-16 byte order mark. [`with_provenance`] drops the lines of those keys that the note
/// already had, so a note and its copy have the same stripped bytes whatever the keys said
/// before; this is what the "same" rule compares once the copy's recorded hash names the note
/// (spec §7.14 "Round trips").
#[must_use]
pub(super) fn provenance_stripped(bytes: &[u8]) -> Vec<u8> {
    if has_utf16_mark(bytes) {
        return bytes.to_vec();
    }
    let (bom, text) = split_bom(bytes);
    match frontmatter(text).and_then(|fm| text.split_at_checked(fm.after_opening)) {
        Some((opening, rest)) => [
            bom,
            opening,
            &without_keys(rest, &[MIGRATED_FROM, SOURCE_SHA256]),
        ]
        .concat(),
        None => bytes.to_vec(),
    }
}

/// The digest of the note that `bytes` is an unedited copy of: `Some(h)` only when `bytes` is
/// exactly what [`with_provenance`] writes, for the path that its `alz_migrated_from` line
/// records, for a note whose SHA-256 is `h`: the note plus alz's two provenance keys and nothing
/// else. The two key lines must follow the opening line directly, and removing them (with the
/// frontmatter that `with_provenance` adds to a note that had none) must give a note that
/// provenance turns back into `bytes` byte for byte. So a copy that was edited anywhere, in the
/// body or in another frontmatter line, is not an unedited copy, whatever hash it records; and
/// neither is a note that already recorded a hash of its own, which [`with_provenance`] leaves as
/// it is (spec §7.14 "Provenance", "Round trips"). A note whose original had key lines of its
/// own, which provenance drops, is matched through `provenance_stripped` instead.
#[must_use]
pub fn unedited_copy_of(bytes: &[u8]) -> Option<NoteDigest> {
    if has_utf16_mark(bytes) {
        return None;
    }
    let recorded = recorded_hash(bytes)?;
    let (bom, text) = split_bom(bytes);
    let mut lines = text.split_inclusive(|byte| *byte == b'\n');
    let opening = lines.next().filter(|line| content(line) == FENCE)?;
    let migrated = lines
        .next()
        .filter(|line| content(line).starts_with(format!("{MIGRATED_FROM}:").as_bytes()))?;
    let hashed = lines
        .next()
        .filter(|line| content(line).starts_with(format!("{SOURCE_SHA256}:").as_bytes()))?;
    let from = recorded_path(migrated)?;
    let (_, rest) = text.split_at_checked(opening.len() + migrated.len() + hashed.len())?;
    // The frontmatter was the note's own, or `with_provenance` added one: drop its closing fence
    // and the opening line as well.
    let with_own_frontmatter = [bom, opening, rest].concat();
    let without_frontmatter = rest
        .split_inclusive(|byte| *byte == b'\n')
        .next()
        .filter(|line| content(line) == FENCE)
        .and_then(|fence| rest.split_at_checked(fence.len()))
        .map(|(_, after)| [bom, after].concat());
    [Some(with_own_frontmatter), without_frontmatter]
        .into_iter()
        .flatten()
        .any(|original| {
            NoteDigest::of(&original) == recorded && with_provenance(&original, &from) == bytes
        })
        .then_some(recorded)
}

/// The note `bytes` as it is copied into the store, recording that it came from `from`: the keys
/// `alz_migrated_from` (the path in single quotes, a `'` doubled) and `alz_source_sha256` (the
/// SHA-256 of `bytes`) go after the opening line of its frontmatter, or before the note as a
/// frontmatter of their own when it has none. The rest is kept byte for byte, and the inserted
/// lines use the line ending of the opening line (`\n` for a new frontmatter). A leading UTF-8
/// byte order mark belongs to the opening line: the keys go after it, and a new frontmatter goes
/// after it too, so the mark stays first. A line of either key that the frontmatter already has
/// is dropped first, with the indented lines that continue it, so no key is doubled. A note that
/// already records a valid `alz_source_sha256` ([`recorded_hash`]), and a note that starts with
/// a UTF-16 byte order mark (it cannot take UTF-8 lines), is returned unchanged.
#[must_use]
pub fn with_provenance(bytes: &[u8], from: &TildePath) -> Vec<u8> {
    if has_utf16_mark(bytes) || recorded_hash(bytes).is_some() {
        return bytes.to_vec();
    }
    let digest = NoteDigest::of(bytes);
    let lines = |ending: &str| {
        format!(
            "{MIGRATED_FROM}: '{}'{ending}{SOURCE_SHA256}: {digest}{ending}",
            from.as_str().replace('\'', "''")
        )
        .into_bytes()
    };
    let (bom, text) = split_bom(bytes);
    match frontmatter(text) {
        Some(fm) => {
            let (opening, rest) = text
                .split_at_checked(fm.after_opening)
                .unwrap_or((text, &[]));
            [
                bom,
                opening,
                &lines(fm.line_ending),
                &without_keys(rest, &[MIGRATED_FROM, SOURCE_SHA256]),
            ]
            .concat()
        }
        None => [bom, b"---\n".as_slice(), &lines("\n"), b"---\n", text].concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::{provenance_stripped, recorded_hash, unedited_copy_of, with_provenance};
    use crate::memory::migrate::{NoteDigest, TildePath};

    fn from() -> TildePath {
        TildePath::try_from("~/.claude/projects/-x/memory/a.md").expect("a path from home")
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8(bytes.to_vec()).expect("utf-8")
    }

    fn header(source: &[u8], ending: &str) -> String {
        format!(
            "alz_migrated_from: '~/.claude/projects/-x/memory/a.md'{ending}alz_source_sha256: {}{ending}",
            NoteDigest::of(source)
        )
    }

    /// Spec §7.14 "Provenance": the two keys go after the opening line of an existing frontmatter.
    #[test]
    fn the_keys_go_after_the_opening_line_of_an_existing_frontmatter() {
        let note = b"---\nname: x\n---\nbody\n";
        let expected = format!("---\n{}name: x\n---\nbody\n", header(note, "\n"));
        assert_eq!(text(&with_provenance(note, &from())), expected);
    }

    /// Spec §7.14 "Provenance": a note without frontmatter gets one of its own, before the note.
    #[test]
    fn a_note_without_frontmatter_gets_a_frontmatter_of_its_own() {
        for note in [
            &b"body\n"[..],
            b"",
            b"--- not a fence\nx\n",
            b"---\nunclosed\n",
        ] {
            let expected = format!("---\n{}---\n{}", header(note, "\n"), text(note));
            assert_eq!(text(&with_provenance(note, &from())), expected, "{note:?}");
        }
    }

    /// The inserted lines use the line ending of the opening line, so a CRLF note stays CRLF.
    #[test]
    fn the_inserted_lines_use_the_line_ending_of_the_opening_line() {
        let note = b"---\r\nname: x\r\n---\r\nbody\r\n";
        let expected = format!("---\r\n{}name: x\r\n---\r\nbody\r\n", header(note, "\r\n"));
        assert_eq!(text(&with_provenance(note, &from())), expected);
    }

    /// Spec §7.14 "Provenance": a leading UTF-8 byte order mark belongs to the opening line: the
    /// keys go after it, and a note without frontmatter keeps the mark first.
    #[test]
    fn a_utf8_byte_order_mark_stays_first_and_the_frontmatter_is_found_after_it() {
        let with_fm = "\u{feff}---\nname: x\n---\nbody\n";
        let expected = format!(
            "\u{feff}---\n{}name: x\n---\nbody\n",
            header(with_fm.as_bytes(), "\n")
        );
        assert_eq!(
            text(&with_provenance(with_fm.as_bytes(), &from())),
            expected
        );
        let without = "\u{feff}body\n";
        let expected = format!(
            "\u{feff}---\n{}---\nbody\n",
            header(without.as_bytes(), "\n")
        );
        assert_eq!(
            text(&with_provenance(without.as_bytes(), &from())),
            expected
        );
        let recorded = NoteDigest::of(b"origin");
        let keyed = format!("\u{feff}---\nalz_source_sha256: {recorded}\n---\n");
        assert_eq!(recorded_hash(keyed.as_bytes()), Some(recorded));
        assert_eq!(with_provenance(keyed.as_bytes(), &from()), keyed.as_bytes());
    }

    /// A note that starts with a UTF-16 byte order mark cannot take UTF-8 lines: it is copied
    /// unchanged.
    #[test]
    fn a_utf16_note_is_copied_unchanged() {
        for note in [&[0xFF, 0xFE, b'a', 0][..], &[0xFE, 0xFF, 0, b'a']] {
            assert_eq!(with_provenance(note, &from()), note);
        }
    }

    /// Spec §7.14 "Provenance": a note that already records a valid `alz_source_sha256` is copied
    /// unchanged.
    #[test]
    fn a_note_that_already_records_a_valid_source_hash_is_copied_unchanged() {
        let recorded = NoteDigest::of(b"origin");
        for value in [
            recorded.to_hex(),
            format!("'{recorded}'"),
            format!("\"{recorded}\""),
        ] {
            let note = format!("---\nalz_source_sha256: {value}\n---\nbody\n");
            assert_eq!(
                with_provenance(note.as_bytes(), &from()),
                note.as_bytes(),
                "{value}"
            );
        }
        let note = format!("---\nalz_source_sha256: '{recorded}'\n---\n");
        assert_eq!(recorded_hash(note.as_bytes()), Some(recorded));
        assert_eq!(recorded_hash(b"---\nalz_source_sha256: nope\n---\n"), None);
        assert_eq!(recorded_hash(b"alz_source_sha256: nothing\n"), None);
    }

    /// Spec §7.14 "Provenance": an `alz_source_sha256` line that does not hold a hash is replaced
    /// like `alz_migrated_from`, so no key is doubled.
    #[test]
    fn an_invalid_source_hash_line_is_replaced_not_doubled() {
        for value in ["not a hash", "", "ABCDEF", ">-"] {
            let note = format!("---\nalz_source_sha256: {value}\n  more\nname: x\n---\nbody\n");
            let expected = format!("---\n{}name: x\n---\nbody\n", header(note.as_bytes(), "\n"));
            let out = text(&with_provenance(note.as_bytes(), &from()));
            assert_eq!(out, expected, "{value}");
            assert_eq!(out.matches("alz_source_sha256").count(), 1);
        }
    }

    /// Spec §7.14 "Provenance": an `alz_migrated_from` line the note already has is replaced, never
    /// doubled; its continuation lines go with it, and the body is not touched.
    #[test]
    fn an_existing_migrated_from_line_is_replaced_not_doubled() {
        let note = b"---\nname: x\nalz_migrated_from: old\nalz_migrated_from_not: keep\nk: >-\n  v\n---\nalz_migrated_from: body\n";
        let expected = format!(
            "---\n{}name: x\nalz_migrated_from_not: keep\nk: >-\n  v\n---\nalz_migrated_from: body\n",
            header(note, "\n")
        );
        assert_eq!(text(&with_provenance(note, &from())), expected);
        let folded = b"---\nalz_migrated_from: >-\n  old\n  more\nname: x\n---\n";
        let expected = format!("---\n{}name: x\n---\n", header(folded, "\n"));
        assert_eq!(text(&with_provenance(folded, &from())), expected);
    }

    /// Spec §7.14 "Provenance", "Round trips": what `with_provenance` writes is an unedited copy
    /// of the note it was given, whatever the note's shape.
    #[test]
    fn a_note_with_only_alzs_keys_added_is_an_unedited_copy_of_the_original() {
        for note in [
            &b"---\nname: x\n---\nbody\n"[..],
            b"body\n",
            b"",
            b"---\r\nname: x\r\n---\r\nbody\r\n",
            "\u{feff}---\nname: x\n---\nbody\n".as_bytes(),
            "\u{feff}body\n".as_bytes(),
            b"---\nunclosed\n",
            b"---\n---\n",
        ] {
            let copy = with_provenance(note, &from());
            assert_eq!(
                unedited_copy_of(&copy),
                Some(NoteDigest::of(note)),
                "{note:?}"
            );
        }
    }

    /// A copy that was edited since, anywhere, is not an unedited copy: it must never count as
    /// the same note as its original, or the edit would be lost.
    #[test]
    fn an_edited_copy_a_plain_note_and_a_note_with_its_own_hash_are_no_unedited_copy() {
        let copy = with_provenance(b"---\nname: x\n---\nbody\n", &from());
        let edit = |from: &str, to: &str| text(&copy).replacen(from, to, 1).into_bytes();
        for edited in [
            edit("body", "body, edited"),
            edit("name: x", "name: y"),
            [copy.as_slice(), b"more\n"].concat(),
            edit("alz_migrated_from", "alz_migrated_form"),
        ] {
            assert_eq!(unedited_copy_of(&edited), None, "{}", text(&edited));
        }
        assert_eq!(unedited_copy_of(b"body\n"), None);
        assert_eq!(unedited_copy_of(b"---\nname: x\n---\nbody\n"), None);
        let own = format!(
            "---\nalz_source_sha256: {}\n---\nbody\n",
            NoteDigest::of(b"origin")
        );
        assert_eq!(unedited_copy_of(own.as_bytes()), None);
        let utf16 = [0xFF, 0xFE, b'a', 0];
        assert_eq!(unedited_copy_of(&with_provenance(&utf16, &from())), None);
    }

    /// Spec §7.14 "Round trips": an unedited copy records a path from `~/` in the form provenance
    /// writes, and rebuilding the copy from it gives the same bytes; any other `alz_migrated_from`
    /// value, or one with a quote that is not doubled, is no unedited copy.
    #[test]
    fn a_copy_must_be_rebuilt_exactly_from_the_path_it_records() {
        let note = b"---\nname: x\n---\nbody\n";
        let quoted = with_provenance(note, &TildePath::try_from("~/it's/a.md").expect("a path"));
        assert_eq!(unedited_copy_of(&quoted), Some(NoteDigest::of(note)));
        let copy = text(&with_provenance(note, &from()));
        for forged in [
            "alz_migrated_from: '/abs/a.md'",
            "alz_migrated_from: \"~/a.md\"",
            "alz_migrated_from: '~/it's/a.md'",
            "alz_migrated_from: ''",
            "alz_migrated_from:   '~/a.md'",
        ] {
            let line = "alz_migrated_from: '~/.claude/projects/-x/memory/a.md'";
            let bytes = copy.replacen(line, forged, 1).into_bytes();
            assert_eq!(unedited_copy_of(&bytes), None, "{forged}");
        }
    }

    /// The stripped bytes of a note leave out alz's two key lines and their continuation lines,
    /// and nothing after the closing fence; a note with no closed frontmatter is as it was.
    #[test]
    fn stripping_provenance_drops_only_the_key_lines_of_the_frontmatter() {
        let note = b"---\nalz_migrated_from: >-\n  old\nname: x\nalz_source_sha256: nope\n---\nalz_migrated_from: body\n";
        assert_eq!(
            text(&provenance_stripped(note)),
            "---\nname: x\n---\nalz_migrated_from: body\n"
        );
        for plain in [
            &b"alz_migrated_from: x\n"[..],
            b"---\nalz_migrated_from: x\n",
            &[0xFF, 0xFE, b'a', 0],
        ] {
            assert_eq!(provenance_stripped(plain), plain);
        }
        let copy = with_provenance(note, &from());
        assert_eq!(provenance_stripped(&copy), provenance_stripped(note));
    }

    /// The path is written as a YAML single-quoted string, a `'` doubled (§10.2).
    #[test]
    fn a_quote_in_the_path_is_doubled() {
        let path = TildePath::try_from("~/it's/a.md").expect("a path from home");
        let out = text(&with_provenance(b"x", &path));
        assert!(out.contains("alz_migrated_from: '~/it''s/a.md'\n"), "{out}");
    }
}
