//! File-system access behind capability types (decision-27).

mod cache_dir;
mod cache_error;
mod cache_view;
mod dir;
mod memory_folder;
mod read_below;
mod read_error;
mod read_only_dir;
mod real_dir;
mod repo_root;
mod scan;
pub(crate) mod walk;
mod walk_error;
mod write_below;

pub use cache_dir::{CacheDir, Published, RepositoryPaths, TempEntry};
pub use cache_error::{CacheError, IndexError};
pub use cache_view::{CacheTrust, CacheView};
pub use dir::Dir;
pub(crate) use memory_folder::read_entries;
pub use read_below::ReadFile;
pub use read_error::ReadError;
pub use read_only_dir::ReadOnlyDir;
pub(crate) use real_dir::open_real_dir;
pub use repo_root::{
    AdoptionBasis, Applied, ArchiveError, CHANGED_SINCE_WRITTEN, Changed, GitConfigSeal, Left,
    LockedSpecs, Prepared, RepoError, RepoRoot, SpecReader, SpecsFolder, Undone, Unremoved,
    WriteFailure, WriteFaults, WriteStep,
};
pub use walk_error::WalkError;
