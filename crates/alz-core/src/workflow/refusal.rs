//! The ways a value of the `workflow` section can break its rule (spec §7.15 "The section"). One
//! flat enum: every variant is a rule of the spec, and none holds the value it refused.

use thiserror::Error;

/// A list of the section that has an upper limit on its entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// An `agents`, `checks` or `readers` list, counted as written.
    Agents,
    /// `locked`.
    Locked,
    /// `overrides`.
    Overrides,
}

impl Limit {
    /// The most entries the list may hold.
    #[must_use]
    pub const fn max(self) -> usize {
        match self {
            Self::Agents => 32,
            Self::Locked | Self::Overrides => 64,
        }
    }
}

/// A value of the `workflow` section that breaks the rule of its field. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum WorkflowRefusal {
    /// A coverage threshold outside 0 to 100.
    #[error("a threshold is a percent from 0 to 100")]
    Percent,
    /// An `edits` value that is not `off`, `warn` or `block`.
    #[error("edits is off, warn or block")]
    Edits,
    /// A key path that names no setting.
    #[error("a key path names one setting")]
    KeyPath,
    /// A `locked` entry that names no setting and is the start of none.
    #[error("a locked path names a setting or the start of one")]
    LockedPath,
    /// An override `reason` that is blank, too long or holds a control or format character.
    #[error("a reason is plain text")]
    Reason,
    /// An override key path that an earlier entry of the same layer names.
    #[error("an override names a key path an earlier entry names")]
    OverrideRepeated,
    /// A list with more entries than the spec allows.
    #[error("a workflow list holds too many entries")]
    TooMany(Limit),
    /// The `review` key, whose schema this version of alz does not read yet.
    #[error("review is not read yet")]
    ReviewNotRead,
}

impl WorkflowRefusal {
    /// The rule, as the end of a sentence about the field: `must be …`.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        match self {
            Self::Percent => "must be a whole number from 0 to 100",
            Self::Edits => "must be off, warn or block",
            Self::KeyPath => {
                "must name one setting: gates.<gate>.agents, gates.<gate>.checks, gates.<gate>.owner, gates.<gate>.coverage.<measure> for a measure the gate takes, hidden_scenarios.readers, hidden_scenarios.main_session or edits"
            }
            Self::LockedPath => {
                "must name a setting, or the start of one such as gates.spec or hidden_scenarios (see the key paths of overrides)"
            }
            Self::Reason => {
                "must be text of 1 to 500 characters that is not blank, with no control or format character"
            }
            Self::OverrideRepeated => {
                "must not repeat a key path that an earlier entry of overrides names"
            }
            Self::TooMany(Limit::Agents) => "must hold at most 32 entries",
            Self::TooMany(Limit::Locked | Limit::Overrides) => "must hold at most 64 entries",
            Self::ReviewNotRead => {
                "is not read by this version of alz: the schema of the review key is not built yet"
            }
        }
    }
}
