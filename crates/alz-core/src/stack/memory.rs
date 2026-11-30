//! The `memory` section of the stack manifest (spec §5.2, §7.14): the opt-in that names a
//! project's memory store.

use crate::memory::MemoryId;
use crate::schema::{Checked, require, unknown_fields, zip};
use crate::yaml::Node;
use crate::yaml::fields::{KeyPath, Section};

/// The `memory` mapping: only an `id`, which is required when the mapping is there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemorySetting {
    id: MemoryId,
}

impl MemorySetting {
    /// Reads the `memory` mapping at `node`.
    ///
    /// # Errors
    ///
    /// Every problem of the mapping: an unknown field, an `id` that is missing, not text or not an
    /// account name (the error names `memory.id` and never holds the value).
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        let section = Section::new(node, path)?;
        zip(
            unknown_fields(&section, &["id"]),
            require::<MemoryId>(&section, "id"),
        )
        .map(|((), id)| Self { id })
    }

    /// The project's memory id.
    #[must_use]
    pub const fn id(&self) -> &MemoryId {
        &self.id
    }
}
