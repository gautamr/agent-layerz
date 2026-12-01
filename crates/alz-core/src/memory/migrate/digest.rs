//! The SHA-256 of a note's bytes, as the provenance records it and as the keep-both name uses it.

use std::fmt;

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::lock::hex;

/// The SHA-256 of the bytes of one note.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteDigest([u8; 32]);

/// Text that is not 64 lowercase hexadecimal characters. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a sha256 digest: it must be 64 lowercase hexadecimal characters")]
pub struct NoteDigestError;

impl NoteDigest {
    /// The digest of `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }

    /// The digest as 64 lowercase hexadecimal characters.
    #[must_use]
    pub fn to_hex(&self) -> String {
        hex::encode(&self.0)
    }

    /// The first 8 hexadecimal digits, which name a keep-both copy (`<stem>.alz-<h>.md`).
    #[must_use]
    pub fn short(&self) -> String {
        self.to_hex().chars().take(8).collect()
    }
}

impl TryFrom<&str> for NoteDigest {
    type Error = NoteDigestError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        hex::decode::<32>(text).map(Self).ok_or(NoteDigestError)
    }
}

impl fmt::Display for NoteDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.to_hex())
    }
}

#[cfg(test)]
mod tests {
    use super::NoteDigest;

    /// Spec §7.14 "Provenance": `alz_source_sha256` is 64 lowercase hexadecimal digits.
    #[test]
    fn a_digest_is_64_lowercase_hex_digits_and_round_trips() {
        let digest = NoteDigest::of(b"abc");
        assert_eq!(
            digest.to_hex(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(digest.short(), "ba7816bf");
        assert_eq!(NoteDigest::try_from(digest.to_hex().as_str()), Ok(digest));
        let upper = digest.to_hex().to_uppercase();
        let long = "a".repeat(65);
        for bad in ["", "ba78", upper.as_str(), "g", long.as_str()] {
            assert!(NoteDigest::try_from(bad).is_err(), "{bad:?}");
        }
    }
}
