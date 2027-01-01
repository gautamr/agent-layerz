//! What a code edit under a change that has not passed the design gate does (spec §7.15 "The
//! section", "Hooks").

use crate::workflow::refusal::WorkflowRefusal;

/// The `edits` setting, ordered by strictness: `off` < `warn` < `block`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Edits {
    /// No hook and no check.
    Off,
    /// A warning that names the gate.
    Warn,
    /// A refusal.
    Block,
}

impl Edits {
    /// The value as written in `layer.yaml`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Warn => "warn",
            Self::Block => "block",
        }
    }
}

impl TryFrom<&str> for Edits {
    type Error = WorkflowRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        [Self::Off, Self::Warn, Self::Block]
            .into_iter()
            .find(|edits| edits.id() == text)
            .ok_or(WorkflowRefusal::Edits)
    }
}
