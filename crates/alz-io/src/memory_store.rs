//! The project memory store on disk, for `alz doctor` (spec §7.14, §10.3). The only read is
//! `lstat` of the store's folder, so nothing inside the store is opened and no account folder is
//! touched.

use std::fs;
use std::path::Path;

use alz_core::doctor::{MemoryFacts, MemoryStoreState};
use alz_core::memory::MemoryStore;

use crate::env::EnvSnapshot;

/// What the store is on disk. `HOME` has to be an absolute path to expand the store's `~/`.
#[must_use]
pub fn observe_memory_store(env: &EnvSnapshot, store: &MemoryStore) -> MemoryFacts {
    let path = store.path();
    let state = env
        .home()
        .map(Path::new)
        .filter(|home| home.is_absolute())
        .zip(path.strip_prefix("~/"))
        .map_or(MemoryStoreState::HomeUnknown, |(home, below)| {
            state_of(&home.join(below))
        });
    MemoryFacts {
        path,
        state,
        mode: None,
    }
}

fn state_of(folder: &Path) -> MemoryStoreState {
    match fs::symlink_metadata(folder) {
        Ok(metadata) if metadata.is_dir() => MemoryStoreState::Folder,
        Ok(_) => MemoryStoreState::NotAFolder,
        Err(_) => MemoryStoreState::NotCreated,
    }
}
