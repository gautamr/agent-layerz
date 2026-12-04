//! Operating-system strings as bytes.

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};

/// The bytes of `text`: its characters in UTF-8, with a replacement character for what is not
/// text. What alz matches these bytes against is ASCII, which a replacement never equals.
pub(crate) fn os_str_bytes(text: &OsStr) -> Cow<'_, [u8]> {
    match text.to_string_lossy() {
        Cow::Borrowed(text) => Cow::Borrowed(text.as_bytes()),
        Cow::Owned(text) => Cow::Owned(text.into_bytes()),
    }
}

/// The string of the system that the UTF-8 `bytes` are, with a replacement character for what is
/// not UTF-8.
pub(crate) fn os_string_from_bytes(bytes: &[u8]) -> OsString {
    OsString::from(String::from_utf8_lossy(bytes).into_owned())
}
