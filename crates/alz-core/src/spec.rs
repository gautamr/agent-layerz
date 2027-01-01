//! The spec store and its rules (spec §9.6): the names and ids of the store, the way its Markdown
//! files are read, and `alz spec lint`. Everything here is pure: the store is reached through the
//! [`SpecSource`] port, which `alz-io` implements over the repository-root capability.
//!
//! The parsed model (`model`) is what `alz spec trace` and `alz spec archive` reuse.

mod architecture_file;
mod archive;
mod blocks;
mod citation;
mod cross;
mod delta_file;
mod design_file;
mod design_rules;
mod ears;
mod element;
mod finding;
mod front_matter;
mod ids;
mod intake;
mod lane;
mod layout;
mod lines;
mod links;
mod lint;
mod markdown;
mod markers;
mod model;
mod names;
mod parts;
mod readme;
mod rule;
mod scenario;
mod scenario_file;
mod source;
mod spec_file;
mod survey;

#[cfg(test)]
mod tests;

pub use archive::{
    ArchiveError, ArchivePlan, AtCommit, ChangeFileName, ChangeFileNameError, FilePlan, FolderMove,
    History, HistoryFailure, LivingFile, LivingKind, Why, archive,
};
pub use finding::{Finding, Problem};
pub use lint::{LintError, LintOptions, Report, Scope, lint};
pub use names::{
    ArchiveName, BoardId, CommitId, ContextName, ElementId, KebabName, NameError, Prefix,
    RegisterId, ReqId, RoleName, SourceId,
};
pub use rule::Rule;
pub use source::{Contents, EntryKind, ListedEntry, Listing, Presence, SourceFailure, SpecSource};
