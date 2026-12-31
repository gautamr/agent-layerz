//! The workflow section of `layer.yaml` (spec §7.15): the seven gates of a change, the agents of
//! each phase, which gates the owner approves, the coverage thresholds, who may read hidden
//! scenarios and what a code edit without an approved change does.
//!
//! A layer's section is read into a [`WorkflowDeclaration`], the layers are folded in stack order
//! into an [`EffectiveWorkflow`] (tightening is free, a looser value needs an override, a lock
//! allows only tightening), and the effective value renders into `AGENTS.md` and `alz doctor`.
//! Nothing here reads a file. The `review` key is a key of the section whose schema TASK-56.1
//! specifies; this version refuses it by key path.

mod declaration;
mod edits;
mod effective;
mod gate;
mod percent;
mod refusal;
mod report;
mod section;
mod setting;
mod strength;
#[cfg(test)]
mod tests;

use crate::diagnostic::Diagnostics;
use crate::merge::Origin;
use crate::stack::ResolvedStack;

pub use declaration::{
    AgentEdit, GateDeclaration, HiddenDeclaration, OverrideEntry, WorkflowDeclaration,
};
pub use edits::Edits;
pub use effective::{Cell, EffectiveWorkflow, GateCells};
pub use gate::{Gate, Measure};
pub use percent::Percent;
pub use refusal::{Limit, WorkflowRefusal};
pub use setting::{LockedPath, Setting};
pub use strength::Direction;

/// The workflow of a resolved stack, and what merging it found: the errors and warnings of §7.15
/// "Merging". `alz lint` and `alz build` both run it.
#[must_use]
pub fn of_stack(stack: &ResolvedStack) -> (EffectiveWorkflow, Diagnostics) {
    stack
        .layers()
        .iter()
        .filter_map(|layer| {
            layer
                .meta()
                .workflow()
                .map(|declaration| (Origin::layer_yaml(layer), declaration))
        })
        .fold(
            (EffectiveWorkflow::default(), Diagnostics::new()),
            |(state, found), (origin, declaration)| {
                let (state, more) = state.absorb(&origin, declaration);
                (state, found.merge(more))
            },
        )
}
