//! The project memory store (spec §7.14): one folder per project on each machine, named by the
//! stack's client layer and the manifest's `memory.id`. The store lies outside every repository
//! and every account folder, so every account reaches the same one. Nothing here touches the file
//! system: the build only names the store. [`migrate`] is the pure core of `alz memory migrate`
//! (§7.14 "Migrating existing memory"), which is where a person's existing memory enters the
//! store, and, with decision-52, where it goes back to an account folder. [`MemoryMode`] decides
//! which of the two folders Claude uses for one person in one clone.

mod id;
pub mod migrate;
mod mode;
mod store;

pub use id::MemoryId;
pub use mode::{
    DirectoryValue, Disabled, Folder, MemoryMode, Scope, ScopeSetting, ScopeSettings, StoreFolder,
};
pub use store::{MemoryStore, SeveralClients, StoreClient};
