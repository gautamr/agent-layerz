//! The text values of the `docs` section: front matter keys, ignore globs and allow reasons (spec
//! §5.2 "The docs section").

use crate::stack::docs::refusal::DocsRefusal;
use crate::untrusted_text::has_control_or_format;

/// A key name of the front matter of a doc: `^[a-z][a-z0-9_-]{0,63}$`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FrontMatterKey(String);

impl FrontMatterKey {
    /// The key as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A key that is known to be valid, for the keys every doc needs.
    pub(super) fn literal(text: &'static str) -> Self {
        Self(text.to_owned())
    }
}

impl TryFrom<&str> for FrontMatterKey {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let mut characters = text.chars();
        let starts_right = characters
            .next()
            .is_some_and(|first| first.is_ascii_lowercase());
        if starts_right
            && text.len() <= 64
            && characters.all(|character| {
                character.is_ascii_lowercase()
                    || character.is_ascii_digit()
                    || matches!(character, '_' | '-')
            })
        {
            Ok(Self(text.to_owned()))
        } else {
            Err(DocsRefusal::FrontMatterKey)
        }
    }
}

/// An entry of `ignore`: a glob in the syntax of `protected_paths` (§4.5), kept as written. Every
/// text is a glob in that syntax, so only a blank one (empty or only white space), one of more than
/// 512 characters and one with a control or format character are refused.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IgnoreGlob(String);

impl IgnoreGlob {
    /// The glob as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for IgnoreGlob {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        if text.trim().is_empty() || text.chars().count() > 512 || has_control_or_format(text) {
            Err(DocsRefusal::Glob)
        } else {
            Ok(Self(text.to_owned()))
        }
    }
}

/// The reason of an `allow` entry: for the people who review the manifest, never printed. It is not
/// empty once white space is trimmed, has at most 500 characters and no control or format
/// character.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reason(String);

impl Reason {
    /// The reason as written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for Reason {
    type Error = DocsRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        if text.trim().is_empty() || text.chars().count() > 500 || has_control_or_format(text) {
            Err(DocsRefusal::Reason)
        } else {
            Ok(Self(text.to_owned()))
        }
    }
}
