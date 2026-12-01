//! The warning `memory-migrate` of `alz build` and `alz doctor` (spec §7.14 "Detecting
//! unmigrated memory"): account folders that hold memory notes for this repository that
//! the project store lacks. `alz check` never calls it, because the Stop hook runs `check`.
//!
//! Only names are read, by `alz-io`; the count and the wording are `alz-core`'s.

use alz_core::Diagnostics;
use alz_core::memory::migrate::unmigrated_warning;
use alz_io::{RepoRoot, unmigrated_memory};

use crate::command::Surroundings;
use crate::command::pipeline::Computed;

/// One warning for each account folder with notes the store lacks. None unless the manifest sets
/// `memory.id` (the build then has a store), and none when the key cannot be named.
pub fn warnings(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    computed: &Computed,
) -> Diagnostics {
    surroundings
        .directory
        .path()
        .zip(computed.rendered.memory())
        .map_or_else(Diagnostics::new, |(root, store)| {
            unmigrated_memory(surroundings.env, repository, root, store)
                .into_iter()
                .map(|folder| unmigrated_warning(&folder.shown, folder.missing))
                .collect()
        })
}
