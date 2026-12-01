//! The project key (spec §7.14 "Migrating existing memory", target-facts §19.1): the name of the
//! folder under `<account>/projects/` that holds a repository's auto memory.

use std::fmt;

use thiserror::Error;

use crate::path::AbsolutePath;
use crate::untrusted_text::has_control_or_format;

/// The longest key alz computes, in characters (UTF-16 units). Claude cuts a longer key to 200 and
/// adds `-<hash>`; alz does not reproduce the hash, so it refuses (target-facts §19.1).
pub const MAX_KEY_LENGTH: usize = 200;

/// The key of a repository: ASCII letters, digits and `-`, one path component.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProjectKey(String);

/// Why alz cannot name the key folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum KeyProblem {
    /// The key is longer than [`MAX_KEY_LENGTH`], so Claude added a hash that alz does not compute.
    #[error("the key is {length} characters, over the {MAX_KEY_LENGTH} that alz can name")]
    TooLong {
        /// The length the key would have, in characters.
        length: usize,
    },
    /// The root has a `.` or `..` component, so it is not the path that Claude keys.
    #[error("the root path has a '.' or '..' component")]
    NotNormal,
    /// `CLAUDE_CODE_PROJECT_DIR_NAME` is not one path component.
    #[error("the project folder name is not one path component")]
    NotOneComponent,
}

impl ProjectKey {
    /// The key of the main worktree's root path, taken as its components joined with `/` (empty
    /// components and a trailing `/` are dropped, so `/x/repo/` and `/x//repo` are `/x/repo`):
    /// every character other than an ASCII letter or digit becomes `-`, one per UTF-16 unit, and
    /// case is kept. So the key is not one-to-one: `/x/my.repo` and `/x/my-repo` share one.
    ///
    /// # Errors
    ///
    /// [`KeyProblem::NotNormal`] when a component is `.` or `..`; [`KeyProblem::TooLong`] when the
    /// key would be over [`MAX_KEY_LENGTH`] characters.
    pub fn of_root(root: &AbsolutePath) -> Result<Self, KeyProblem> {
        if root.components().any(|part| part == "." || part == "..") {
            return Err(KeyProblem::NotNormal);
        }
        let normal = format!("/{}", root.components().collect::<Vec<_>>().join("/"));
        let key: String = normal
            .encode_utf16()
            .map(|unit| {
                u8::try_from(unit)
                    .ok()
                    .filter(u8::is_ascii_alphanumeric)
                    .map_or('-', char::from)
            })
            .collect();
        // Every character of `key` is ASCII, so its byte length is the UTF-16 length of the root.
        let length = key.len();
        if length > MAX_KEY_LENGTH {
            Err(KeyProblem::TooLong { length })
        } else {
            Ok(Self(key))
        }
    }

    /// The key from `CLAUDE_CODE_PROJECT_DIR_NAME`, which renames the folder: used as written.
    ///
    /// # Errors
    ///
    /// [`KeyProblem::NotOneComponent`] when `name` is empty, is `.` or `..`, holds `/`, `\` or a
    /// control or format character (Unicode category Cf: a zero-width or bidirectional mark that
    /// would make a key look like another).
    pub fn from_override(name: &str) -> Result<Self, KeyProblem> {
        let one_component = !name.is_empty()
            && name != "."
            && name != ".."
            && !name.chars().any(|c| c == '/' || c == '\\')
            && !has_control_or_format(name);
        if one_component {
            Ok(Self(name.to_owned()))
        } else {
            Err(KeyProblem::NotOneComponent)
        }
    }

    /// The key as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ProjectKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyProblem, MAX_KEY_LENGTH, ProjectKey};
    use crate::path::AbsolutePath;

    fn absolute(root: &str) -> AbsolutePath {
        AbsolutePath::try_from(root).expect("an absolute path")
    }

    fn key(root: &str) -> Result<String, KeyProblem> {
        ProjectKey::of_root(&absolute(root)).map(|key| key.as_str().to_owned())
    }

    /// Spec §7.14: every character other than an ASCII letter or digit becomes `-`, case is kept
    /// (target-facts §19.1: `/`, `.`, `_`, space and `é` were seen).
    #[test]
    fn every_character_other_than_a_letter_or_digit_becomes_a_dash_and_case_is_kept() {
        assert_eq!(
            key("/Users/me/src/my.repo"),
            Ok("-Users-me-src-my-repo".to_owned())
        );
        assert_eq!(key("/a_b c/é9"), Ok("-a-b-c--9".to_owned()));
        assert_eq!(key("/"), Ok("-".to_owned()));
    }

    /// Spec §7.14: the key is not one-to-one, so two repositories can share one.
    #[test]
    fn a_root_is_taken_by_its_components_so_a_trailing_slash_and_empty_parts_do_not_count() {
        for same in ["/x/repo/", "/x//repo", "//x/repo//", "/x/repo"] {
            assert_eq!(key(same), Ok("-x-repo".to_owned()), "{same}");
        }
        assert_eq!(key("//"), Ok("-".to_owned()));
    }

    /// A `.` or `..` component is not the path Claude keys, so the key is refused.
    #[test]
    fn a_dot_or_dot_dot_component_is_refused() {
        for bad in ["/x/./repo", "/x/../repo", "/.", "/..", "/x/repo/."] {
            assert_eq!(key(bad), Err(KeyProblem::NotNormal), "{bad}");
        }
        assert_eq!(key("/x/.hidden/..repo"), Ok("-x--hidden---repo".to_owned()));
    }

    #[test]
    fn different_roots_can_share_a_key() {
        assert_eq!(key("/x/my.repo"), key("/x/my-repo"));
        assert_eq!(key("/x/my.repo"), key("/x/my/repo"));
    }

    /// Spec §7.14: a key over 200 characters is refused, 200 is allowed.
    #[test]
    fn a_key_of_200_characters_is_named_and_one_of_201_is_refused() {
        let at_limit = format!("/{}", "a".repeat(MAX_KEY_LENGTH - 1));
        assert_eq!(key(&at_limit).map(|key| key.len()), Ok(MAX_KEY_LENGTH));
        let over = format!("/{}", "a".repeat(MAX_KEY_LENGTH));
        assert_eq!(key(&over), Err(KeyProblem::TooLong { length: 201 }));
    }

    /// Plan law 7: a character outside the Basic Multilingual Plane is two UTF-16 units, so two
    /// dashes (target-facts §19.1 did not try it; the count follows how Claude measures length).
    #[test]
    fn a_character_outside_the_basic_multilingual_plane_counts_as_two_units() {
        assert_eq!(key("/\u{1f600}"), Ok("---".to_owned()));
    }

    /// Spec §7.14: `CLAUDE_CODE_PROJECT_DIR_NAME` must be a single path component.
    #[test]
    fn an_override_must_be_one_path_component() {
        assert_eq!(
            ProjectKey::from_override("my-key").map(|key| key.to_string()),
            Ok("my-key".to_owned())
        );
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            "a\nb",
            "a\0",
            "a\u{200b}b",
            "a\u{202e}b",
            "a\u{feff}",
        ] {
            assert_eq!(
                ProjectKey::from_override(bad),
                Err(KeyProblem::NotOneComponent),
                "{bad:?}"
            );
        }
    }
}
