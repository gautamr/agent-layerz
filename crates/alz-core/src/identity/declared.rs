//! The identity a layer declares and the layer that declared it, as a report names them
//! (spec §9.4): `layer 'client' (path:../client)`.

use crate::identity::CommitIdentity;
use crate::layer::LayerName;
use crate::merge::CommitRule;
use crate::stack::Source;
use crate::untrusted_text::Stripped;

/// The layer that declared the commit identity: its name and the source the stack gives for it,
/// stripped of control and format characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredBy {
    pub(super) layer: LayerName,
    pub(super) source: Stripped,
}

impl DeclaredBy {
    /// The layer `layer`, listed in the stack as `source`.
    #[must_use]
    pub fn new(layer: &LayerName, source: &Source) -> Self {
        Self {
            layer: layer.clone(),
            source: Stripped::from_untrusted(&source.to_string()),
        }
    }
}

/// The winning declaration of `commit_identity` and who made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredIdentity {
    pub(super) by: DeclaredBy,
    pub(super) identity: CommitIdentity,
}

impl DeclaredIdentity {
    /// A declaration.
    #[must_use]
    pub const fn new(by: DeclaredBy, identity: CommitIdentity) -> Self {
        Self { by, identity }
    }

    /// The named identity of the build's rule, or `None` when no layer declares one, the
    /// declarations conflict, or the rule is `each-person` (§7.12), which has no identity to set
    /// or check: with it no value of this type exists, so no git command can be built for it.
    /// `source_of` gives the stack source of the declaring layer.
    #[must_use]
    pub fn from_rule<'a>(
        rule: &CommitRule<'_>,
        source_of: impl FnOnce(&LayerName) -> Option<&'a Source>,
    ) -> Option<Self> {
        match rule {
            CommitRule::Named { origin, identity } => {
                let source = source_of(origin.layer())?;
                Some(Self::new(
                    DeclaredBy::new(origin.layer(), source),
                    (*identity).clone(),
                ))
            }
            CommitRule::None | CommitRule::EachPerson { .. } => None,
        }
    }

    /// The declared identity.
    #[must_use]
    pub const fn identity(&self) -> &CommitIdentity {
        &self.identity
    }

    /// The declaring layer.
    #[must_use]
    pub const fn by(&self) -> &DeclaredBy {
        &self.by
    }
}
