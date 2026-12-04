//! An absolute path as the account files and the environment write it (spec §7.13 "User config",
//! "Allow state"; §6 "The layer cache on Windows"): on Unix one string that starts with `/`, on
//! Windows a drive with a root or a UNC path. Whether it is its own real path is a file-system
//! question that belongs to the capability layer, so the type holds only what the text itself
//! shows.
//!
//! The platform is a value, [`PathStyle`], so the Windows rules run in tests on every platform.
//! This crate never asks which platform it runs on: the edge (`alz-io`) picks the style.

use std::fmt;

use thiserror::Error;

mod windows;

/// The rules by which text is read as an absolute path: the platform's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PathStyle {
    /// A path starts with `/`, and `/` is the only separator.
    Unix,
    /// A path is a drive with a root (`C:\x`) or a UNC path (`\\server\share\x`), after a `\\?\`
    /// prefix is removed. `\` and `/` separate names, and names compare without case.
    Windows,
}

impl PathStyle {
    /// Whether `character` separates two names of a path in this style.
    #[must_use]
    pub fn is_separator(self, character: char) -> bool {
        match self {
            Self::Unix => character == '/',
            Self::Windows => windows::is_separator(character),
        }
    }
}

/// An absolute path in one [`PathStyle`]. On Unix it starts with `/` and holds no NUL. On Windows
/// it is a drive with a root or a UNC path, with no `\\?\` prefix. It is not normalised:
/// `/a/../b` is absolute and stays as written, so a `root` that is not its own real path can
/// still be told apart later.
///
/// `Ord` is `str`'s on the text, which is the code point order of the spec's name order (§6);
/// the style only breaks a tie, and one machine holds one style.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AbsolutePath {
    text: String,
    style: PathStyle,
}

/// Text that is not an absolute path. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not an absolute path: it must start with '/'")]
pub struct AbsolutePathError;

impl AbsolutePathError {
    /// The rule, as the end of a sentence about a value.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        "must be an absolute path"
    }
}

impl AbsolutePath {
    /// The Unix root, `/`.
    #[must_use]
    pub fn root() -> Self {
        Self::from_checked("/".to_owned())
    }

    /// `text` read as an absolute path in `style`. On Windows a `\\?\` prefix is removed
    /// (`\\?\UNC\server\share` becomes `\\server\share`), so reading the text of a path again
    /// gives the same path.
    ///
    /// # Errors
    ///
    /// [`AbsolutePathError`] when the text is not absolute in that style: empty, relative, NUL,
    /// and on Windows also a drive-relative path (`C:x`), a root-relative one (`\x`) and a device
    /// path.
    pub fn parse(text: &str, style: PathStyle) -> Result<Self, AbsolutePathError> {
        match style {
            PathStyle::Unix => (text.starts_with('/') && !text.contains('\0'))
                .then(|| text.to_owned())
                .ok_or(AbsolutePathError),
            PathStyle::Windows => windows::normalised(text).ok_or(AbsolutePathError),
        }
        .map(|text| Self { text, style })
    }

    /// The style the path was read in.
    #[must_use]
    pub const fn style(&self) -> PathStyle {
        self.style
    }

    /// The path as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The volume of a Windows path, `C:` or `\\server\share`, as written; `None` on Unix, which
    /// has one root.
    #[must_use]
    pub fn volume(&self) -> Option<&str> {
        self.split_volume().0
    }

    /// The names of the path after its volume, as written: empty names (from a doubled separator
    /// or a trailing one) are left out, and `.` and `..` are returned as they are.
    pub fn components(&self) -> impl Iterator<Item = &str> + '_ {
        let style = self.style;
        self.split_volume()
            .1
            .split(move |character| style.is_separator(character))
            .filter(|part| !part.is_empty())
    }

    fn split_volume(&self) -> (Option<&str>, &str) {
        match self.style {
            PathStyle::Unix => (None, &self.text),
            PathStyle::Windows => {
                let (volume, rest) = windows::split_volume(&self.text);
                (Some(volume), rest)
            }
        }
    }

    /// A Unix path from text that the caller has already shown to start with `/` and to hold no
    /// NUL.
    pub(super) const fn from_checked(text: String) -> Self {
        Self {
            text,
            style: PathStyle::Unix,
        }
    }
}

impl TryFrom<&str> for AbsolutePath {
    type Error = AbsolutePathError;

    /// Reads `text` as a Unix path. A caller that reads the text of the platform it runs on
    /// uses [`AbsolutePath::parse`] with the style that its edge chose.
    fn try_from(text: &str) -> Result<Self, Self::Error> {
        Self::parse(text, PathStyle::Unix)
    }
}

impl fmt::Display for AbsolutePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

#[cfg(test)]
mod tests;
