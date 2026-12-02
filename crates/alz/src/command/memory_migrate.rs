//! The warning `memory-migrate` of `alz build` and `alz doctor` (spec §7.14 "Detecting
//! unmigrated memory"): account folders that hold memory notes for this repository that
//! the project store lacks. `alz check` never calls it, because the Stop hook runs `check`.
//!
//! Only names are read, by `alz-io`; the count and the wording are `alz-core`'s.
//!
//! In account mode (spec §7.14 "Memory mode") the account folder holds the live memory, so the
//! warning would always appear and is not given. For that, and for that only, `alz build` reads
//! `.claude/settings.local.json` too; `alz check` does not call this module.

use alz_core::Diagnostics;
use alz_core::memory::migrate::unmigrated_warning;
use alz_io::{RepoRoot, unmigrated_memory};

use crate::command::Surroundings;
use crate::command::memory::mode as memory_mode;
use crate::command::pipeline::Computed;

/// One warning for each account folder with notes the store lacks. None unless the manifest sets
/// `memory.id` (the build then has a store), none when the key cannot be named, and none in
/// account mode.
pub fn warnings(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    computed: &Computed,
) -> Diagnostics {
    surroundings
        .directory
        .path()
        .zip(computed.rendered.memory())
        .filter(|(root, store)| {
            // The committed file is the one the build writes, not the one on disk before it.
            !memory_mode::find_with(
                surroundings,
                repository,
                root,
                store,
                &memory_mode::rendered_project(&computed.rendered),
            )
            .report
            .is_account()
        })
        .map_or_else(Diagnostics::new, |(root, store)| {
            unmigrated_memory(surroundings.env, repository, root, store)
                .into_iter()
                .map(|folder| unmigrated_warning(&folder.shown, folder.missing))
                .collect()
        })
}
