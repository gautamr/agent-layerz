//! Every effect of agent-layerz: file system, processes and environment, each reached through
//! a capability type (decision-23). Only the Unix half of the platform seam (`sys`) calls `rustix`
//! (decision-27, decision-46).

// On Windows no handle exists yet (decision-46, TASK-175), so what follows an open is unreachable
// and what only the Unix module constructs is unused there. The Unix build triggers none of these.
#![cfg_attr(
    windows,
    expect(
        unreachable_code,
        unused_variables,
        unused_mut,
        dead_code,
        reason = "no handle can exist on Windows yet, so the code that takes one never runs"
    )
)]

mod account;
mod account_names;
mod env;
mod fs;
mod git;
mod memory_key;
mod memory_mode;
mod memory_names;
mod memory_sources;
mod memory_store;
mod memory_store_dir;
mod native_path;
mod resolve;
mod surroundings;
mod sys;
mod terminal;
mod tool;

pub use account::{
    AccountFiles, AccountFolderNames, AllowChange, CachedDeclarationReader, CachedLayers,
    FileStatus, Home, IgnoreReason, Loaded, ManifestState, NoRoot, OnDisk, Place, PlaceLookup,
    Repository, ResolvedAllowState, ResolvedFolder, ResolvedUserConfig, Root, RootSearch, Stage,
    StateDir, StateError, Updated, allow_file_problem, find_root,
};
pub use account_names::{blocked_folders, claude_account_folders};
pub use env::{EnvSnapshot, WorkingDirectory};
pub use fs::{
    AdoptionBasis, Applied, ArchiveError, CHANGED_SINCE_WRITTEN, CacheDir, CacheError, CacheTrust,
    CacheView, Changed, Dir, GitConfigSeal, IndexError, Left, LockedSpecs, Prepared, Published,
    ReadError, ReadFile, ReadOnlyDir, RepoError, RepoRoot, RepositoryPaths, SpecReader,
    SpecsFolder, TempEntry, Undone, Unremoved, WalkError, WriteFailure, WriteFaults, WriteStep,
};
pub use git::{
    Deadlines, GitFailure, GitRunner, GitRunnerError, HISTORY_BUDGET, KeyWrite, Launcher,
    PlaceChecks, ReadScope, RepositoryGit, SetupResult, SpecHistory, Stopped, run_if_requested,
};
pub use memory_key::{KeyRefusal, migration_key};
pub use memory_mode::read_settings_file;
pub use memory_names::{UnmigratedFolder, store_notes_missing_from, unmigrated_memory};
pub use memory_sources::{MemorySources, Unusable, UnusableFolder, read_memory_sources};
pub use memory_store::observe_memory_store;
pub use memory_store_dir::{
    ApplyError, ApplyFailure, MemoryStoreDir, StoreError, StorePlace, StoreRead, StoreWriter,
    Written,
};
pub use resolve::{
    FetchedLayer, Fetcher, GitLayer, PinnedLayer, PinnedRead, PinnedTreeReader, ReadHow,
    StackResolver, locate_git_source, placement_of_directory, placement_of_source,
    placements_of_stack, working_tree_layer,
};
pub use surroundings::{
    client_root_of, observe_ancestors, observe_client_root, observe_workspace, resolve_below,
};
pub use sys::Fault;
pub use terminal::{PersonAtTerminal, TerminalError};
pub use tool::{Purpose, ToolError, ToolOutput, ToolRunner};
