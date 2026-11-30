//! The `memory.id` of the stack manifest (spec §5.2, §7.14): a project's memory id.

use std::fmt;

use crate::account::{AccountName, AccountNameError};

/// A project's memory id. It follows the account name rule (§7.13 "Account names"), so no path or
/// secret can enter the store's path: lower-case letters, digits and `-`, starting with a letter or
/// digit, at most 64 characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemoryId(AccountName);

impl MemoryId {
    /// The id as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

impl TryFrom<&str> for MemoryId {
    type Error = AccountNameError;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        AccountName::try_from(text).map(Self)
    }
}

impl fmt::Display for MemoryId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryId;

    /// Spec §7.14 "The store": `<id>` follows the account name rule.
    #[test]
    fn an_id_follows_the_account_name_rule() {
        let long = "a".repeat(64);
        for text in ["billing-api", "a", "2fast", long.as_str()] {
            assert_eq!(
                MemoryId::try_from(text).map(|id| id.as_str().to_owned()),
                Ok(text.to_owned()),
                "{text}"
            );
        }
        let too_long = "a".repeat(65);
        for text in [
            "",
            "Billing",
            "-x",
            "../x",
            "a/b",
            "~",
            "a.b",
            "a_b",
            "AKIAIOSFODNN7EXAMPLE",
            too_long.as_str(),
        ] {
            assert!(MemoryId::try_from(text).is_err(), "{text:?}");
        }
    }
}
