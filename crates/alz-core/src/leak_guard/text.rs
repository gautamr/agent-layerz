//! The text of a file as the leak guard reads it (spec §9.2).
//!
//! A file is read lossily, so one that is not UTF-8 is checked like any other. A file that starts
//! with a UTF-16 byte order mark is decoded as UTF-16, and every NUL is removed, so that a token
//! written in UTF-16 (or with NULs between its characters) is found by the same patterns.

/// The text of `bytes`: decoded as UTF-16 after a byte order mark, as UTF-8 otherwise, with the
/// mark and every NUL left out and every undecodable unit replaced by U+FFFD.
pub(crate) fn decode(bytes: &[u8]) -> String {
    let decoded = match utf16_mark(bytes) {
        Some((rest, unit)) => utf16(rest, unit),
        None => String::from_utf8_lossy(bytes).into_owned(),
    };
    decoded.replace('\0', "")
}

/// How to read one UTF-16 unit from two bytes.
type UnitReader = fn([u8; 2]) -> u16;

/// A UTF-16 byte order mark, little- or big-endian: the bytes after it and how to read a unit.
fn utf16_mark(bytes: &[u8]) -> Option<(&[u8], UnitReader)> {
    match bytes {
        [0xFF, 0xFE, rest @ ..] => Some((rest, u16::from_le_bytes)),
        [0xFE, 0xFF, rest @ ..] => Some((rest, u16::from_be_bytes)),
        _ => None,
    }
}

/// Whether `bytes` starts with a UTF-16 byte order mark, so is a UTF-16 file and not UTF-8 text.
pub(crate) fn has_utf16_mark(bytes: &[u8]) -> bool {
    utf16_mark(bytes).is_some()
}

/// A file that starts with a UTF-16 byte order mark but is not well-formed UTF-16: a last odd
/// byte or an unpaired surrogate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MalformedUtf16;

/// The text of a UTF-16 file, the mark left out and the NULs kept; `None` when `bytes` has no
/// UTF-16 byte order mark, and an error when it has one and is not well-formed (nothing is
/// replaced: a caller that rewrites the file must not change its text).
pub(crate) fn strict_utf16(bytes: &[u8]) -> Option<Result<String, MalformedUtf16>> {
    utf16_mark(bytes).map(|(rest, unit)| {
        let (pairs, odd_last_byte) = rest.as_chunks::<2>();
        if odd_last_byte.is_empty() {
            char::decode_utf16(pairs.iter().copied().map(unit))
                .collect::<Result<String, _>>()
                .map_err(|_unpaired| MalformedUtf16)
        } else {
            Err(MalformedUtf16)
        }
    })
}

/// `bytes` as UTF-16 units of the given byte order; a last odd byte is dropped.
fn utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let (pairs, _odd_last_byte) = bytes.as_chunks::<2>();
    let units = pairs.iter().copied().map(unit);
    char::decode_utf16(units)
        .map(|decoded| decoded.unwrap_or(char::REPLACEMENT_CHARACTER))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{MalformedUtf16, decode, has_utf16_mark, strict_utf16};

    fn utf16_le(text: &str) -> Vec<u8> {
        [0xFF, 0xFE]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_le_bytes))
            .collect()
    }

    fn utf16_be(text: &str) -> Vec<u8> {
        [0xFE, 0xFF]
            .into_iter()
            .chain(text.encode_utf16().flat_map(u16::to_be_bytes))
            .collect()
    }

    #[test]
    fn utf8_is_read_as_it_is() {
        assert_eq!(decode("héllo\n".as_bytes()), "héllo\n");
    }

    #[test]
    fn a_utf16_file_with_a_mark_is_decoded_in_either_byte_order() {
        assert_eq!(decode(&utf16_le("key: ä€😀\n")), "key: ä€😀\n");
        assert_eq!(decode(&utf16_be("key: ä€😀\n")), "key: ä€😀\n");
    }

    #[test]
    fn nuls_are_removed_with_or_without_a_mark() {
        assert_eq!(decode(b"a\0b\0c\0"), "abc");
        assert_eq!(decode(&utf16_le("a\0b")), "ab");
    }

    #[test]
    fn a_broken_utf16_file_is_decoded_lossily_and_never_fails() {
        let mut bytes = utf16_le("ok");
        bytes.extend([0x00, 0xD8, 0x41]);
        assert_eq!(decode(&bytes), "ok\u{FFFD}");
        assert_eq!(decode(&[0xFF, 0xFE]), "");
    }

    /// The strict reader keeps the text as it is (NULs included) and refuses what the lossy
    /// reader would repair, so a caller that rewrites a file never changes its text.
    #[test]
    fn the_strict_reader_decodes_well_formed_utf16_and_refuses_the_rest() {
        let le = [0xFF, 0xFE, b'a', 0, 0, 0, b'b', 0];
        assert_eq!(strict_utf16(&le), Some(Ok("a\0b".to_owned())));
        let be = [0xFE, 0xFF, 0, b'a'];
        assert_eq!(strict_utf16(&be), Some(Ok("a".to_owned())));
        assert_eq!(strict_utf16(&[0xFF, 0xFE]), Some(Ok(String::new())));
        assert_eq!(strict_utf16(b"plain"), None);
        let odd = [0xFF, 0xFE, b'a', 0, 0x41];
        assert_eq!(strict_utf16(&odd), Some(Err(MalformedUtf16)));
        let lone_surrogate = [0xFF, 0xFE, 0x00, 0xD8];
        assert_eq!(strict_utf16(&lone_surrogate), Some(Err(MalformedUtf16)));
        assert!(has_utf16_mark(&le) && has_utf16_mark(&be) && !has_utf16_mark(b"x"));
    }
}
