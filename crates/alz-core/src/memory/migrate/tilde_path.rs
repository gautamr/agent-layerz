//! A path written from `~/` (spec §7.14 "Provenance"): the same text on every machine, and the
//! only form in which a source path is printed or recorded.

use std::fmt;

use thiserror::Error;

use crate::memory::migrate::NoteName;

/// A path that starts with `~/` and holds no control character, so it fits one line of output and
/// one line of a frontmatter.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TildePath(String);

/// Text that is not a path from `~/`. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a path from '~/': it must start with '~/' and hold no control character")]
pub struct TildePathError;

impl TildePath {
    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path of the note `name` in this folder: one `/` between them.
    #[must_use]
    pub fn join(&self, name: &NoteName) -> Self {
        let separator = if self.0.ends_with('/') { "" } else { "/" };
        Self(format!("{}{separator}{name}", self.0))
    }
}

impl TryFrom<&str> for TildePath {
    type Error = TildePathError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        if text.starts_with("~/") && !text.chars().any(char::is_control) {
            Ok(Self(text.to_owned()))
        } else {
            Err(TildePathError)
        }
    }
}

impl fmt::Display for TildePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::TildePath;
    use crate::memory::migrate::NoteName;

    #[test]
    fn a_path_from_home_has_no_control_character_and_joins_a_name_with_one_slash() {
        for bad in ["", "/a", "~", "~x/a", "~/a\nb", "~/a\0"] {
            assert!(TildePath::try_from(bad).is_err(), "{bad:?}");
        }
        let name = NoteName::try_from("a.md").expect("a note name");
        for folder in ["~/x", "~/x/"] {
            let path = TildePath::try_from(folder).expect("a path from home");
            assert_eq!(path.join(&name).as_str(), "~/x/a.md", "{folder}");
        }
    }
}
