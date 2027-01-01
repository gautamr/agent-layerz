//! The platform seam of alz-io (doc-6 §"The platform seam", decision-46; TASK-175.3).
//!
//! Every call that depends on the operating system lives behind this module: opening a child
//! folder without following a link, looking at a handle, creating a file exclusively, renaming,
//! the effective user, ending a process group, the terminal's settings. The capability types of
//! alz-io (`RepoRoot`, `ReadOnlyDir`, `Dir`, `CacheDir`, `StateDir`, the project store, the git
//! runner, the terminal) call these primitives and nothing else of the platform, so the rules of
//! a capability are written once and the platform only says how a primitive is carried out.
//!
//! The primitives are named for what they do. The types shared here ([`EntryKind`], [`Status`],
//! [`FileId`], [`FaultKind`], the permissions) carry no platform: each platform fills them in.
//!
//! - `unix` is the system-call code of decision-27, moved here unchanged. `rustix` is called from
//!   `sys/unix` and from nowhere else in this crate.
//! - `windows` compiles and fails closed. Every primitive that would open, create or start
//!   something returns [`Fault`] with the cause "not supported on Windows yet (TASK-175)" before
//!   it touches anything, and [`Handle`] has no value there, so nothing after a refused open can
//!   run. The native port (decision-46, phase 2) replaces that module primitive by primitive.

mod fault_kind;
mod file_facts;
mod kind;
mod listed_entry;
mod permissions;
mod status;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
use unix as platform;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as platform;

#[cfg(not(any(unix, windows)))]
compile_error!("alz-io supports Unix and Windows only (decision-25, decision-46)");

pub(crate) use fault_kind::FaultKind;
pub(crate) use file_facts::FileFacts;
pub(crate) use kind::EntryKind;
pub(crate) use listed_entry::ListedEntry;
pub(crate) use permissions::{FilePermissions, FolderPermissions, Wait};
pub(crate) use status::{FileId, Status};

pub use platform::Fault;
pub(crate) use platform::{
    Handle, Listing, Process, Settings, child_status, create_child_file, create_child_file_as,
    create_child_folder, discard_type_ahead, duplicate, effective_groups, effective_user,
    end_current_group, ensure_child_folder, file_facts, input_is_terminal, into_file,
    is_effective_user, is_executable_file, link_child, list_folder, lock_folder_exclusive,
    move_child_folder_without_replacing, one_terminal, open_child_file, open_child_folder,
    open_folder_path, open_folder_path_without_final_link, open_root_folder, os_str_bytes,
    os_string_from_bytes, parent_id, path_status, read_child_link, read_some, remove_child_folder,
    remove_tree, rename_child, rename_child_without_replacing, same_folder, set_file_group,
    set_file_permissions, spawn_in_own_group, spawn_session_supervisor, start_new_session,
    status_of, terminating_signal, unlink_child,
};
