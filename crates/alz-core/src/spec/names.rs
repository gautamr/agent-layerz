//! The names and ids of the spec store (spec §9.6 "The spec store", "Requirement ids"). Each
//! grammar is one type with one fallible constructor, so a value is proof that its text passed.

use std::fmt;

use thiserror::Error;

use crate::calendar::UtcDay;
use crate::diagnostic::{Printable, sealed::Sealed};

/// Text that is not the name it was read as. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a valid name")]
pub struct NameError;

const fn lower_or_digit(byte: u8) -> bool {
    byte.is_ascii_lowercase() || byte.is_ascii_digit()
}

/// A kebab-case name: 1 to 64 characters, lower-case ASCII letters and digits in groups joined by
/// a single `-`, starting with a letter (`^[a-z][a-z0-9]*(-[a-z0-9]+)*$`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KebabName(String);

impl KebabName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for KebabName {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (1..=64).contains(&bytes.len())
            && bytes.first().is_some_and(u8::is_ascii_lowercase)
            && bytes
                .iter()
                .all(|byte| lower_or_digit(*byte) || *byte == b'-')
            && !text.contains("--")
            && !text.ends_with('-');
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl fmt::Display for KebabName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Sealed for KebabName {}

impl Printable for KebabName {
    fn printable(&self) -> &str {
        &self.0
    }
}

/// A context's name: a kebab-case name other than `scenarios`, `changes` and `archive`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContextName(KebabName);

impl ContextName {
    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<&str> for ContextName {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        match text {
            "scenarios" | "changes" | "archive" => Err(NameError),
            other => KebabName::try_from(other).map(Self),
        }
    }
}

impl fmt::Display for ContextName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl Sealed for ContextName {}

impl Printable for ContextName {
    fn printable(&self) -> &str {
        self.0.as_str()
    }
}

/// A source id of the hub's sources manifest: 1 to 64 characters, each an ASCII letter, digit,
/// `-`, `_` or `.`, the first a letter or a digit.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceId(String);

impl SourceId {
    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for SourceId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (1..=64).contains(&bytes.len())
            && bytes.first().is_some_and(u8::is_ascii_alphanumeric)
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'));
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl Sealed for SourceId {}

impl Printable for SourceId {
    fn printable(&self) -> &str {
        &self.0
    }
}

/// The name of an archived change's folder: `<yyyy-mm-dd>-<change-id>`, the day a real day of the
/// Gregorian calendar.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ArchiveName {
    text: String,
    change: KebabName,
}

impl ArchiveName {
    /// The folder of the change `change` archived on `day`: `<yyyy-mm-dd>-<change-id>`. A
    /// real day and a kebab name make a name that passes `TryFrom<&str>`.
    #[must_use]
    pub fn new(day: UtcDay, change: &KebabName) -> Self {
        Self {
            text: format!("{day}-{change}"),
            change: change.clone(),
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The change the folder holds.
    #[must_use]
    pub const fn change(&self) -> &KebabName {
        &self.change
    }
}

const fn is_leap(year: u32) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

const fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// `YYYY-MM-DD` that names a real day (years 0001 to 9999).
fn real_day(text: &str) -> bool {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 10
        && bytes.iter().enumerate().all(|(at, byte)| match at {
            4 | 7 => *byte == b'-',
            _ => byte.is_ascii_digit(),
        });
    let number = |from: usize, to: usize| {
        text.get(from..to)
            .and_then(|digits| digits.parse::<u32>().ok())
    };
    shaped
        && matches!(
            (number(0, 4), number(5, 7), number(8, 10)),
            (Some(year), Some(month), Some(day))
                if year >= 1 && (1..=12).contains(&month) && (1..=days_in(year, month)).contains(&day)
        )
}

impl TryFrom<&str> for ArchiveName {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let (day, rest) = text.split_at_checked(10).ok_or(NameError)?;
        let change = rest.strip_prefix('-').ok_or(NameError)?;
        if real_day(day) {
            Ok(Self {
                text: text.to_owned(),
                change: KebabName::try_from(change)?,
            })
        } else {
            Err(NameError)
        }
    }
}

impl Sealed for ArchiveName {}

impl Printable for ArchiveName {
    fn printable(&self) -> &str {
        &self.text
    }
}

/// A context's prefix: 2 to 10 characters, an upper-case ASCII letter and then upper-case ASCII
/// letters or digits.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Prefix(String);

impl Prefix {}

impl TryFrom<&str> for Prefix {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (2..=10).contains(&bytes.len())
            && bytes.first().is_some_and(u8::is_ascii_uppercase)
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl Sealed for Prefix {}

impl Printable for Prefix {
    fn printable(&self) -> &str {
        &self.0
    }
}

/// A requirement id, `REQ-<PREFIX>-<number>`: the number is three digits for 1 to 999 and four to
/// nine digits without a leading `0` from 1000, so each number has one spelling.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReqId {
    prefix: Prefix,
    number: u32,
    text: String,
}

impl ReqId {
    /// The prefix, which names a context.
    #[must_use]
    pub const fn prefix(&self) -> &Prefix {
        &self.prefix
    }
}

/// The number part of an id: its one spelling.
fn number_of(digits: &str) -> Option<u32> {
    let bytes = digits.as_bytes();
    let spelled = bytes.iter().all(u8::is_ascii_digit)
        && match bytes.len() {
            3 => digits != "000",
            4..=9 => bytes.first() != Some(&b'0'),
            _ => false,
        };
    if spelled { digits.parse().ok() } else { None }
}

/// The prefix and the number of an id whose text starts with `tag`: the one grammar that
/// requirement ids and element ids share (spec §9.6 "Requirement ids", "Elements").
fn tagged(text: &str, tag: &str) -> Result<(Prefix, u32), NameError> {
    let rest = text.strip_prefix(tag).ok_or(NameError)?;
    let (prefix, digits) = rest.split_once('-').ok_or(NameError)?;
    Ok((
        Prefix::try_from(prefix)?,
        number_of(digits).ok_or(NameError)?,
    ))
}

impl TryFrom<&str> for ReqId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let (prefix, number) = tagged(text, "REQ-")?;
        Ok(Self {
            prefix,
            number,
            text: text.to_owned(),
        })
    }
}

impl fmt::Display for ReqId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl Sealed for ReqId {}

impl Printable for ReqId {
    fn printable(&self) -> &str {
        &self.text
    }
}

/// An element id, `ARC-<PREFIX>-<number>`: the prefix and the number are those of a requirement id,
/// and the prefix decides the element's context (spec §9.6 "Elements").
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId {
    prefix: Prefix,
    number: u32,
    text: String,
}

impl ElementId {
    /// The prefix, which names a context.
    #[must_use]
    pub const fn prefix(&self) -> &Prefix {
        &self.prefix
    }
}

impl TryFrom<&str> for ElementId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let (prefix, number) = tagged(text, "ARC-")?;
        Ok(Self {
            prefix,
            number,
            text: text.to_owned(),
        })
    }
}

impl fmt::Display for ElementId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
    }
}

impl Sealed for ElementId {}

impl Printable for ElementId {
    fn printable(&self) -> &str {
        &self.text
    }
}

impl ReqId {}

/// An owner role of `specs/README.md`: `^[a-z][a-z0-9-]{0,63}$`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleName(String);

impl TryFrom<&str> for RoleName {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (1..=64).contains(&bytes.len())
            && bytes.first().is_some_and(u8::is_ascii_lowercase)
            && bytes
                .iter()
                .all(|byte| lower_or_digit(*byte) || *byte == b'-');
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl RoleName {}

/// A full git object name: 40 or 64 lower-case hexadecimal digits (spec §9.6 "Requirement
/// blocks").
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CommitId(String);

impl CommitId {
    /// The commit as text: 40 or 64 lower-case hexadecimal digits.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for CommitId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let hex = |byte: &u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte);
        if matches!(text.len(), 40 | 64) && text.as_bytes().iter().all(hex) {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

/// The id of a register entry in a clarification marker: 1 to 64 characters, each an ASCII
/// letter, digit, `-`, `_`, `.`, `#` or `/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterId(String);

impl TryFrom<&str> for RegisterId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (1..=64).contains(&bytes.len())
            && bytes.iter().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'#' | b'/')
            });
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl RegisterId {}

/// The id of a change's parent task on the board: 1 to 64 characters, each an ASCII letter, digit,
/// `-` or `.`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardId(String);

impl TryFrom<&str> for BoardId {
    type Error = NameError;

    fn try_from(text: &str) -> Result<Self, NameError> {
        let bytes = text.as_bytes();
        let shaped = (1..=64).contains(&bytes.len())
            && bytes
                .iter()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.'));
        if shaped {
            Ok(Self(text.to_owned()))
        } else {
            Err(NameError)
        }
    }
}

impl BoardId {}
