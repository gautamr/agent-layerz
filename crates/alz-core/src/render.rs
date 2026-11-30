//! Writing files alz generates: the file tree with its generated header, path globs and protected
//! paths, the lock of a build, the YAML emitter (decision-28) and the stable JSON emitter
//! (decision-33).

pub mod action_word;
pub(crate) mod adapter_output;
pub mod diff;
pub mod gitattributes;
pub mod gitignore;
pub mod glob;
pub mod header;
pub mod instructions;
pub mod json;
pub(crate) mod line_ends;
pub mod lock_check;
pub mod lock_of;
pub mod managed_block;
pub(crate) mod passthrough;
pub mod protected;
pub mod rendered;
pub(crate) mod sources;
pub mod territory;
pub mod tree;
pub mod write_plan;
pub mod yaml;
