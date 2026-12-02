//! The two memory keys of one Claude settings file, read from untrusted bytes (spec §7.14
//! "Memory mode", "Reading the settings files"): `autoMemoryDirectory` and `autoMemoryEnabled`.
//!
//! The file is repository content, so it is parsed strictly, once, here. What Claude does with a
//! file that does not fit its schema was observed on Claude Code 2.1.326 (target-facts §19.1,
//! SMOKE 2026-12-02): it ignores the whole file and the lower scopes apply. A file that is not
//! JSON, a top level that is not an object, and a value of the wrong type for either key (a
//! number, an object, an array, and `null`) are all that case, so each is [`Ignored`] here and
//! yields no values. alz checks only these two keys, so a file that is valid for alz and that
//! Claude ignores for another key's type is not seen; `alz ls --live` shows what Claude reports.

use std::fmt;

use serde_json::Value;

use crate::memory::{DirectoryValue, ScopeSetting};
use crate::render::write_plan::Observed;

const DIRECTORY_KEY: &str = "autoMemoryDirectory";
const ENABLED_KEY: &str = "autoMemoryEnabled";

/// The two memory keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKey {
    /// `autoMemoryDirectory`.
    Directory,
    /// `autoMemoryEnabled`.
    Enabled,
}

impl MemoryKey {
    /// The key as written in a settings file.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Directory => DIRECTORY_KEY,
            Self::Enabled => ENABLED_KEY,
        }
    }
}

/// Why Claude ignores a whole settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ignored {
    /// The bytes are not one JSON document (comments and a trailing comma count), or not UTF-8.
    NotJson,
    /// The document is not an object.
    NotAnObject,
    /// The key is present with a value of the wrong type: for `autoMemoryDirectory` anything but a
    /// string, for `autoMemoryEnabled` anything but a boolean. `null` is the wrong type too.
    WrongType(MemoryKey),
}

impl fmt::Display for Ignored {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotJson => formatter.write_str("is not valid JSON"),
            Self::NotAnObject => formatter.write_str("is not a JSON object"),
            Self::WrongType(MemoryKey::Directory) => {
                formatter.write_str("sets autoMemoryDirectory to something other than a string")
            }
            Self::WrongType(MemoryKey::Enabled) => {
                formatter.write_str("sets autoMemoryEnabled to something other than true or false")
            }
        }
    }
}

/// What one settings file says about auto memory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileSettings {
    /// A file Claude uses: the two keys it sets.
    Used(ScopeSetting),
    /// A file Claude ignores whole: it contributes nothing.
    Ignored(Ignored),
}

impl FileSettings {
    /// The values the file contributes: none when it is ignored.
    #[must_use]
    pub fn setting(&self) -> ScopeSetting {
        match self {
            Self::Used(setting) => setting.clone(),
            Self::Ignored(_) => ScopeSetting::default(),
        }
    }

    /// Whether the file, as Claude uses it, sets either key.
    #[must_use]
    pub const fn sets_a_memory_key(&self) -> bool {
        match self {
            Self::Used(setting) => setting.directory.is_some() || setting.enabled.is_some(),
            Self::Ignored(_) => false,
        }
    }

    /// Reads the keys from the bytes of a settings file. A leading UTF-8 byte order mark is
    /// dropped: Claude reads such a file (SMOKE). Of a key repeated in the object the last
    /// counts, as Claude does (SMOKE). Total: every byte string is one case or the other.
    #[must_use]
    pub fn parse(bytes: &[u8]) -> Self {
        let json = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
        match serde_json::from_slice::<Value>(json) {
            Err(_malformed) => Self::Ignored(Ignored::NotJson),
            Ok(Value::Object(object)) => {
                let directory = match object.get(DIRECTORY_KEY) {
                    None => Ok(None),
                    Some(Value::String(text)) => Ok(Some(DirectoryValue::parse(text))),
                    Some(_other) => Err(Ignored::WrongType(MemoryKey::Directory)),
                };
                let enabled = match object.get(ENABLED_KEY) {
                    None => Ok(None),
                    Some(Value::Bool(on)) => Ok(Some(*on)),
                    Some(_other) => Err(Ignored::WrongType(MemoryKey::Enabled)),
                };
                match (directory, enabled) {
                    (Ok(directory), Ok(enabled)) => Self::Used(ScopeSetting { directory, enabled }),
                    (Err(why), _) | (Ok(_), Err(why)) => Self::Ignored(why),
                }
            }
            Ok(_not_an_object) => Self::Ignored(Ignored::NotAnObject),
        }
    }
}

/// Why a settings file's content was not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unreadable {
    /// The path is a link, which alz never follows.
    Link,
    /// The path, or a folder above it, is not a regular file or a folder.
    NotRegular,
    /// The file is longer than 1 MiB.
    TooLarge,
    /// The operating system failed to open or read it.
    Failed,
    /// The repository is a linked worktree: Claude reads `settings.local.json` at the main
    /// checkout's root (target-facts §19.1), which alz does not open from here.
    LinkedWorktree,
}

impl fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Link => "is a link, which alz does not follow",
            Self::NotRegular => "is not a regular file",
            Self::TooLarge => "is larger than 1 MiB",
            Self::Failed => "cannot be read",
            Self::LinkedWorktree => {
                "is read by Claude at the main checkout's root, not in this worktree"
            }
        })
    }
}

/// One settings file of the repository as `alz-io` found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScopeFile {
    /// There is no such file.
    Absent,
    /// A regular file, read.
    Read(FileSettings),
    /// A file whose content was not read.
    Unreadable(Unreadable),
}

impl ScopeFile {
    /// What the repository-root capability observed at the file's path.
    #[must_use]
    pub fn from_observed(observed: &Observed) -> Self {
        match observed {
            Observed::Absent => Self::Absent,
            Observed::Regular { bytes, .. } => Self::Read(FileSettings::parse(bytes)),
            Observed::Link => Self::Unreadable(Unreadable::Link),
            Observed::NotRegular => Self::Unreadable(Unreadable::NotRegular),
            Observed::TooLarge => Self::Unreadable(Unreadable::TooLarge),
        }
    }

    /// The values the file contributes: none when it is absent, ignored or unread.
    #[must_use]
    pub fn setting(&self) -> ScopeSetting {
        match self {
            Self::Read(settings) => settings.setting(),
            Self::Absent | Self::Unreadable(_) => ScopeSetting::default(),
        }
    }

    /// Whether the file is read and, as Claude uses it, sets either memory key.
    #[must_use]
    pub const fn sets_a_memory_key(&self) -> bool {
        match self {
            Self::Read(settings) => settings.sets_a_memory_key(),
            Self::Absent | Self::Unreadable(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FileSettings, Ignored, MemoryKey, ScopeFile, Unreadable};
    use crate::memory::{DirectoryValue, ScopeSetting};
    use crate::render::write_plan::Observed;

    fn used(directory: Option<&str>, enabled: Option<bool>) -> FileSettings {
        FileSettings::Used(ScopeSetting {
            directory: directory.map(DirectoryValue::parse),
            enabled,
        })
    }

    /// Spec §7.14 "Reading the settings files": the two keys are read from the top-level object;
    /// a key that is absent is not set, whatever else the file holds.
    #[test]
    fn the_two_keys_are_read_from_the_top_level_object() {
        assert_eq!(
            FileSettings::parse(br#"{"autoMemoryDirectory": "", "autoMemoryEnabled": true}"#),
            used(Some(""), Some(true))
        );
        assert_eq!(
            FileSettings::parse(br#"{"permissions": {"allow": []}, "autoMemoryEnabled": false}"#),
            used(None, Some(false))
        );
        assert_eq!(FileSettings::parse(b"{}"), used(None, None));
        // Only the top level counts.
        assert_eq!(
            FileSettings::parse(br#"{"env": {"autoMemoryDirectory": ""}}"#),
            used(None, None)
        );
    }

    /// Target-facts §19.1 (SMOKE 2026-12-02): Claude reads a file that starts with a byte order
    /// mark, and the last of a repeated key counts.
    #[test]
    fn a_byte_order_mark_is_dropped_and_the_last_repeated_key_counts() {
        assert_eq!(
            FileSettings::parse(b"\xEF\xBB\xBF{\"autoMemoryDirectory\": \"\"}"),
            used(Some(""), None)
        );
        assert_eq!(
            FileSettings::parse(br#"{"autoMemoryDirectory": "", "autoMemoryDirectory": "~/x/"}"#),
            used(Some("~/x/"), None)
        );
    }

    /// Spec §7.14 "Reading the settings files": a file that is not strict JSON, or whose top level
    /// is not an object, is ignored whole, as Claude ignores it (SMOKE 2026-12-02).
    #[test]
    fn a_file_that_is_not_a_json_object_is_ignored_whole() {
        for bytes in [
            &b"{\"autoMemoryDirectory\":"[..],
            b"{\"autoMemoryDirectory\": \"\",}",
            b"{\"autoMemoryDirectory\": \"\", // comment\n}",
            b"",
            b"\xFF\xFE",
            b"{} {}",
        ] {
            assert_eq!(
                FileSettings::parse(bytes),
                FileSettings::Ignored(Ignored::NotJson),
                "{bytes:?}"
            );
        }
        for bytes in [&b"[]"[..], b"null", b"\"\"", b"5", b"true"] {
            assert_eq!(
                FileSettings::parse(bytes),
                FileSettings::Ignored(Ignored::NotAnObject),
                "{bytes:?}"
            );
        }
    }

    /// Spec §7.14 "Reading the settings files": a key present with a value of the wrong type
    /// (including `null`) makes Claude ignore the whole file, so its other key counts for nothing
    /// either (SMOKE 2026-12-02).
    #[test]
    fn a_value_of_the_wrong_type_ignores_the_whole_file() {
        for text in [
            r#"{"autoMemoryDirectory": 5}"#,
            r#"{"autoMemoryDirectory": null, "autoMemoryEnabled": false}"#,
            r#"{"autoMemoryDirectory": {"a": 1}}"#,
            r#"{"autoMemoryDirectory": ["x"]}"#,
            r#"{"autoMemoryDirectory": true}"#,
        ] {
            let parsed = FileSettings::parse(text.as_bytes());
            assert_eq!(
                parsed,
                FileSettings::Ignored(Ignored::WrongType(MemoryKey::Directory)),
                "{text}"
            );
            assert_eq!(parsed.setting(), ScopeSetting::default(), "{text}");
            assert!(!parsed.sets_a_memory_key(), "{text}");
        }
        for text in [
            r#"{"autoMemoryEnabled": "false"}"#,
            r#"{"autoMemoryEnabled": 0}"#,
            r#"{"autoMemoryEnabled": null, "autoMemoryDirectory": ""}"#,
        ] {
            assert_eq!(
                FileSettings::parse(text.as_bytes()),
                FileSettings::Ignored(Ignored::WrongType(MemoryKey::Enabled)),
                "{text}"
            );
        }
    }

    /// Spec §7.14 "Reading the settings files": what the repository-root capability observed
    /// becomes a file state, and only a read file can set a key.
    #[test]
    fn an_observed_path_becomes_a_file_state() {
        let regular = |text: &str| Observed::Regular {
            bytes: text.as_bytes().to_vec(),
            executable: false,
        };
        assert_eq!(
            ScopeFile::from_observed(&Observed::Absent),
            ScopeFile::Absent
        );
        assert_eq!(
            ScopeFile::from_observed(&Observed::Link),
            ScopeFile::Unreadable(Unreadable::Link)
        );
        assert_eq!(
            ScopeFile::from_observed(&Observed::NotRegular),
            ScopeFile::Unreadable(Unreadable::NotRegular)
        );
        assert_eq!(
            ScopeFile::from_observed(&Observed::TooLarge),
            ScopeFile::Unreadable(Unreadable::TooLarge)
        );
        let read = ScopeFile::from_observed(&regular(r#"{"autoMemoryDirectory": ""}"#));
        assert!(read.sets_a_memory_key());
        assert!(!ScopeFile::from_observed(&regular("{}")).sets_a_memory_key());
        assert!(!ScopeFile::Unreadable(Unreadable::Link).sets_a_memory_key());
    }

    proptest::proptest! {
        /// Totality: no byte string panics the parser, and an ignored file contributes nothing.
        #[test]
        fn any_bytes_parse_and_an_ignored_file_contributes_nothing(
            bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..200)
        ) {
            let parsed = FileSettings::parse(&bytes);
            if matches!(parsed, FileSettings::Ignored(_)) {
                proptest::prop_assert_eq!(parsed.setting(), ScopeSetting::default());
            }
        }
    }
}
