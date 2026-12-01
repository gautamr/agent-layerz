//! The notes of a repository's memory folders in the account folders, read for `alz memory
//! migrate` (spec §7.14 "Sources", §9.1 exception, decision-51 (c)): the only code that opens a
//! file in an account folder.
//!
//! Reading is possible only with a [`PersonAtTerminal`], the proof that a person at a terminal,
//! outside an agent session, asked for it. Which folders are read, and whether a folder's real
//! path lies in an account folder, is decided by [`memory_folders`](crate::account_names), the
//! helper the names-only detection uses too. Nothing here writes, renames or deletes.

use std::path::Path;

use alz_core::memory::migrate::{FolderRead, ProjectKey, SourceRead, TildePath};

use crate::account_names::{MemoryFolder, memory_folders};
use crate::env::EnvSnapshot;
use crate::fs::read_entries;
use crate::memory_names::shown;
use crate::terminal::PersonAtTerminal;

/// Why a memory folder is not part of the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unusable {
    /// It does not lie below `$HOME`, so its path cannot be written from `~/` as the plan and the
    /// provenance of a copied note need.
    OutsideHome,
    /// The folder could not be opened or listed.
    CannotBeRead,
}

/// A memory folder that was found and is not part of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnusableFolder {
    /// The folder as named, written from `~/` when it lies in the home folder. Untrusted text.
    pub shown: String,
    /// Why.
    pub why: Unusable,
}

/// What reading the memory folders gave.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemorySources {
    /// The folders that are part of the plan, in the order of the account folders.
    pub reads: Vec<SourceRead>,
    /// The folders that exist and are not.
    pub unusable: Vec<UnusableFolder>,
}

/// Reads the memory folders of `key` in the account folders `alz doctor` counts, each real path
/// once, under the first name. Only a person at a terminal may ask: `_person` is the proof.
#[must_use]
pub fn read_memory_sources(
    _person: &PersonAtTerminal,
    env: &EnvSnapshot,
    key: &ProjectKey,
) -> MemorySources {
    let home = env.home().map(Path::new).filter(|home| home.is_absolute());
    memory_folders(env, key)
        .into_iter()
        .fold(MemorySources::default(), |sources, located| {
            let text = shown(&located.named, home);
            let Ok(folder) = TildePath::try_from(text.as_str()) else {
                return sources.with_unusable(text, Unusable::OutsideHome);
            };
            match &located.folder {
                MemoryFolder::OutsideAccounts => sources.with_read(SourceRead {
                    folder,
                    read: FolderRead::OutsideAccounts,
                }),
                MemoryFolder::Inside(real) => match read_entries(real) {
                    Ok(entries) => sources.with_read(SourceRead {
                        folder,
                        read: FolderRead::Entries(entries),
                    }),
                    Err(_unreadable) => sources.with_unusable(text, Unusable::CannotBeRead),
                },
            }
        })
}

impl MemorySources {
    fn with_read(mut self, read: SourceRead) -> Self {
        self.reads.push(read);
        self
    }

    fn with_unusable(mut self, shown: String, why: Unusable) -> Self {
        self.unusable.push(UnusableFolder { shown, why });
        self
    }
}
