//! The pure core of `alz memory migrate` (spec §7.14 "Migrating existing memory", decision-51):
//! the project key, note names, the plan from the notes read in the account folders and the files
//! of the store, the provenance written into each copied note, the merge of the `MEMORY.md`
//! indexes and the digest that ties `--apply` to the plan a person saw.
//!
//! Nothing here touches the file system. The capability layer reads the account folders and the
//! store into [`SourceRead`] and [`StoreSnapshot`] values, calls [`plan`], prints the plan and
//! applies its [`NewFile`]s and [`IndexChange`] through the store's one writer.

mod detect;
mod digest;
mod index;
mod key;
mod note_name;
mod plan;
mod plan_digest;
mod provenance;
mod refusal;
mod report;
mod snapshot;
mod source;
mod tilde_path;

#[cfg(test)]
mod tests;

pub use detect::{missing_from_store, warning as unmigrated_warning};
pub use digest::{NoteDigest, NoteDigestError};
pub use index::{MergedIndex, keep_both_line, merge_index};
pub use key::{KeyProblem, MAX_KEY_LENGTH, ProjectKey};
pub use note_name::{INDEX_NAME, MAX_NOTE_NAME_BYTES, NoteName, NoteNameError};
pub use plan::{
    Action, Findings, IndexChange, IndexRefusal, IndexWrite, MigrationPlan, NewFile, PlannedEntry,
    SkipReason, Subject, Target, plan, plan_to,
};
pub use plan_digest::{PlanDigest, PlanDigestError};
pub use provenance::{recorded_hash, unedited_copy_of, with_provenance};
pub use refusal::Refusal;
pub use report::{
    INDEX_LINES_LOADED, Run, backup_folder_name, ledger, line_count, long_index_warning, plan_lines,
};
pub use snapshot::{SnapshotError, StoreFile, StoreSnapshot};
pub use source::{FolderRead, MAX_NOTE_BYTES, SourceEntry, SourceNote, SourceRead, Unread};
pub use tilde_path::{TildePath, TildePathError};
