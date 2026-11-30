//! What the build says about commit identity (spec §7.12): no rule, one named identity, or the
//! rule that each person commits under their own.
//!
//! Two declarations meet here. The named identity follows the rule of who may declare
//! (`declarers`, shared with `account`); `each-person` has no such rule, since it writes nothing
//! and names nobody, and it wins over every named identity. The decision is pure, so a build that
//! declares `each-person` has no value that could reach a git command.

use crate::identity::CommitIdentity;
use crate::merge::declarers::Declared;
use crate::merge::provenance::Origin;

/// The commit identity rule of a build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitRule<'a> {
    /// No layer declares an identity, or the named declarations conflict (which is a build error
    /// of its own).
    None,
    /// One layer names the identity of the one person who commits.
    Named {
        /// The declaring layer's `layer.yaml`.
        origin: &'a Origin,
        /// The identity.
        identity: &'a CommitIdentity,
    },
    /// Several people commit, each under their own identity.
    EachPerson {
        /// The `layer.yaml` of the most specific layer that declares `each-person`.
        origin: &'a Origin,
    },
}

impl<'a> CommitRule<'a> {
    /// The rule of a build: `each-person`, declared by the layer `each_person` if any, wins over
    /// the named identity that `named` decided.
    #[must_use]
    pub const fn decide(
        named: &'a Declared<CommitIdentity>,
        each_person: Option<&'a Origin>,
    ) -> Self {
        match (each_person, named) {
            (Some(origin), _) => Self::EachPerson { origin },
            (None, Declared::Winner { origin, value }) => Self::Named {
                origin,
                identity: value,
            },
            (None, Declared::None | Declared::Conflict) => Self::None,
        }
    }

    /// The `layer.yaml` the rule was declared in, `None` when there is no rule.
    #[must_use]
    pub const fn origin(&self) -> Option<&'a Origin> {
        match self {
            Self::None => None,
            Self::Named { origin, .. } | Self::EachPerson { origin } => Some(origin),
        }
    }
}

#[cfg(test)]
mod tests;
