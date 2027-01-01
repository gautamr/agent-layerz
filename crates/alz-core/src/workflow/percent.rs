//! A coverage threshold: a whole number of percent from 0 to 100 (spec §7.15 "The section").

use crate::workflow::refusal::WorkflowRefusal;

/// A percent from 0 to 100. The field is private and the only fallible constructor refuses the
/// rest, so a threshold above 100 is not a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Percent(u8);

impl Percent {
    /// The default threshold: every requirement.
    pub const FULL: Self = Self(100);

    /// The number, from 0 to 100.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<i128> for Percent {
    type Error = WorkflowRefusal;

    fn try_from(number: i128) -> Result<Self, Self::Error> {
        u8::try_from(number)
            .ok()
            .filter(|percent| *percent <= 100)
            .map(Self)
            .ok_or(WorkflowRefusal::Percent)
    }
}
