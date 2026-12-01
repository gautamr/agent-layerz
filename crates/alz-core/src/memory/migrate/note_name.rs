//! The name of a memory note (spec §7.14 "Migrating existing memory" under "Sources").

use std::fmt;

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

use crate::memory::migrate::NoteDigest;

/// The longest note name, in bytes: the limit of a file name.
pub const MAX_NOTE_NAME_BYTES: usize = 255;

/// The name of the index, which is merged instead of copied.
pub const INDEX_NAME: &str = "MEMORY.md";

const EXTENSION: &str = ".md";

/// A note name as a file system that ignores case and normalisation form sees it: NFC, lower
/// case, NFC again. Two names with one folded form can be one file on macOS (APFS) or Windows
/// (NTFS), so the plan treats them as one name: a case variant of a held name is a clash. The fold
/// is not exhaustive (a file system may fold more); a clash it misses is still refused by the
/// writer's exclusive create, and it never joins names that no file system joins.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct FoldedName(String);

impl FoldedName {
    fn of(text: &str) -> Self {
        let composed: String = text.nfc().collect();
        Self(composed.to_lowercase().nfc().collect())
    }
}

/// A name that a note in a memory folder may have: ends in `.md`, does not start with `.`, has no
/// `/` or control character and is at most [`MAX_NOTE_NAME_BYTES`] bytes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteName(String);

/// Why a name is not a note name. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NoteNameError {
    /// The name does not end in `.md`.
    #[error("a note name ends in '.md'")]
    NotMarkdown,
    /// The name starts with `.`.
    #[error("a note name does not start with '.'")]
    Hidden,
    /// The name holds `/`.
    #[error("a note name holds no '/'")]
    Slash,
    /// The name holds a control character.
    #[error("a note name holds no control character")]
    Control,
    /// The name is over [`MAX_NOTE_NAME_BYTES`] bytes.
    #[error("a note name is at most {MAX_NOTE_NAME_BYTES} bytes")]
    TooLong,
}

impl NoteName {
    /// `MEMORY.md`, the name a new index is written under.
    #[must_use]
    pub fn index() -> Self {
        Self(INDEX_NAME.to_owned())
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name without `.md`.
    #[must_use]
    pub fn stem(&self) -> &str {
        self.0.strip_suffix(EXTENSION).unwrap_or(&self.0)
    }

    /// Whether this is the index: `MEMORY.md`, or a name that folds to it (`memory.md`), which on
    /// a file system that ignores case is the same file.
    #[must_use]
    pub fn is_index(&self) -> bool {
        self.folded() == FoldedName::of(INDEX_NAME)
    }

    /// The name as a file system that ignores case sees it.
    pub(super) fn folded(&self) -> FoldedName {
        FoldedName::of(&self.0)
    }

    /// The name of a note kept next to a different one of the same name: `<stem>.alz-<h>.md`, `<h>`
    /// the first 8 hex digits of the note's SHA-256. A stem that would take the name over
    /// [`MAX_NOTE_NAME_BYTES`] is cut at a character boundary, so the result is always a note
    /// name, the same one for the same input.
    #[must_use]
    pub fn suffixed(&self, digest: &NoteDigest) -> Self {
        let suffix = format!(".alz-{}{EXTENSION}", digest.short());
        let room = MAX_NOTE_NAME_BYTES.saturating_sub(suffix.len());
        let stem: String = self
            .stem()
            .chars()
            .scan(0_usize, |used, character| {
                *used = used.saturating_add(character.len_utf8());
                (*used <= room).then_some(character)
            })
            .collect();
        Self(format!("{stem}{suffix}"))
    }
}

impl TryFrom<&str> for NoteName {
    type Error = NoteNameError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        if text.len() > MAX_NOTE_NAME_BYTES {
            Err(NoteNameError::TooLong)
        } else if !text.ends_with(EXTENSION) {
            Err(NoteNameError::NotMarkdown)
        } else if text.starts_with('.') {
            Err(NoteNameError::Hidden)
        } else if text.contains('/') {
            Err(NoteNameError::Slash)
        } else if text.chars().any(char::is_control) {
            Err(NoteNameError::Control)
        } else {
            Ok(Self(text.to_owned()))
        }
    }
}

impl fmt::Display for NoteName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_NOTE_NAME_BYTES, NoteName, NoteNameError};
    use crate::memory::migrate::NoteDigest;

    fn name(text: &str) -> NoteName {
        NoteName::try_from(text).expect("a note name")
    }

    /// Spec §7.14 "Sources": a note name ends in `.md`, does not start with `.`, has no control
    /// character and is at most 255 bytes.
    #[test]
    fn a_note_name_follows_the_source_rules() {
        let longest = format!("{}.md", "a".repeat(MAX_NOTE_NAME_BYTES - 3));
        for good in [
            "a.md",
            "MEMORY.md",
            "feedback_x y.md",
            "é.md",
            "a.b.md",
            longest.as_str(),
        ] {
            assert_eq!(
                NoteName::try_from(good).map(|n| n.to_string()),
                Ok(good.to_owned())
            );
        }
        let too_long = format!("{longest}x.md");
        let cases = [
            ("a.txt", NoteNameError::NotMarkdown),
            ("a.md ", NoteNameError::NotMarkdown),
            ("", NoteNameError::NotMarkdown),
            (".md", NoteNameError::Hidden),
            (".hidden.md", NoteNameError::Hidden),
            ("a/b.md", NoteNameError::Slash),
            ("a\nb.md", NoteNameError::Control),
            ("a\0.md", NoteNameError::Control),
            ("a\u{9b}.md", NoteNameError::Control),
            (too_long.as_str(), NoteNameError::TooLong),
        ];
        for (text, problem) in cases {
            assert_eq!(NoteName::try_from(text), Err(problem), "{text:?}");
        }
    }

    /// Spec §7.14 "The plan": a keep-both copy is `<stem>.alz-<h>.md`, `<h>` the first 8 hex digits
    /// of its SHA-256.
    #[test]
    fn the_suffixed_name_is_the_stem_the_first_8_hex_digits_and_md() {
        let digest = NoteDigest::of(b"abc");
        assert_eq!(
            name("feedback.md").suffixed(&digest).as_str(),
            "feedback.alz-ba7816bf.md"
        );
        assert_eq!(
            name("a.b.md").suffixed(&digest).as_str(),
            "a.b.alz-ba7816bf.md"
        );
    }

    /// A long stem is cut at a character boundary so the suffixed name is still a note name.
    #[test]
    fn a_suffixed_name_of_a_long_stem_is_cut_to_fit_and_is_still_a_note_name() {
        let digest = NoteDigest::of(b"abc");
        for stem in ["a".repeat(252), "é".repeat(125), "\u{1f600}".repeat(62)] {
            let original = name(&format!("{stem}.md"));
            let suffixed = original.suffixed(&digest);
            assert!(suffixed.as_str().len() <= MAX_NOTE_NAME_BYTES);
            assert!(suffixed.as_str().ends_with(".alz-ba7816bf.md"));
            assert_eq!(NoteName::try_from(suffixed.as_str()), Ok(suffixed.clone()));
            assert_eq!(original.suffixed(&digest), suffixed);
        }
    }

    /// Spec §7.14 "The plan": `MEMORY.md` and every case variant of it is the index.
    #[test]
    fn memory_md_and_its_case_variants_are_the_index() {
        for index in ["MEMORY.md", "memory.md", "Memory.md", "MeMoRy.md"] {
            assert!(name(index).is_index(), "{index}");
        }
        assert!(!name("MEMORY.alz-ba7816bf.md").is_index());
        assert!(!name("MEMORY2.md").is_index());
    }

    /// Spec §7.14 "The plan": names that differ only in case or normalisation form are one name.
    #[test]
    fn names_fold_by_case_and_normalisation_form() {
        assert_eq!(name("Foo.md").folded(), name("foo.md").folded());
        assert_eq!(name("\u{e9}.md").folded(), name("e\u{301}.md").folded());
        assert_eq!(name("\u{c9}.md").folded(), name("e\u{301}.md").folded());
        assert_ne!(name("foo.md").folded(), name("fo.md").folded());
    }
}
