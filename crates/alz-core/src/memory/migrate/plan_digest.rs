//! The digest of a plan (spec §7.14 "Dry run, then apply"): the first 12 hex digits of its
//! SHA-256, which `alz memory migrate --apply` must be given back.

use std::fmt;

use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::lock::hex;

/// Six bytes of a SHA-256, written as 12 lowercase hexadecimal digits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlanDigest([u8; 6]);

/// Text that is not a plan digest. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("not a plan digest: it must be 12 lowercase hexadecimal characters")]
pub struct PlanDigestError;

impl PlanDigest {
    /// The digest of the plan's canonical text.
    pub(super) fn of(canonical: &[u8]) -> Self {
        let hash = Sha256::digest(canonical);
        Self(
            hash.iter()
                .copied()
                .take(6)
                .collect::<Vec<u8>>()
                .try_into()
                .unwrap_or_default(),
        )
    }
}

impl TryFrom<&str> for PlanDigest {
    type Error = PlanDigestError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        hex::decode::<6>(text).map(Self).ok_or(PlanDigestError)
    }
}

impl fmt::Display for PlanDigest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(&self.0))
    }
}

#[cfg(test)]
mod tests {
    use super::PlanDigest;

    /// Spec §7.14 "Dry run, then apply": the argument of `--apply` is 12 hex digits.
    #[test]
    fn a_plan_digest_is_12_lowercase_hex_digits_and_round_trips() {
        let digest = PlanDigest::of(b"plan");
        let text = digest.to_string();
        assert_eq!(text.len(), 12);
        assert_eq!(PlanDigest::try_from(text.as_str()), Ok(digest));
        for bad in [
            "",
            "abc",
            "ABCDEF012345",
            "0123456789ab0",
            "0123456789a",
            "0123456789ag",
        ] {
            assert!(PlanDigest::try_from(bad).is_err(), "{bad:?}");
        }
    }
}
