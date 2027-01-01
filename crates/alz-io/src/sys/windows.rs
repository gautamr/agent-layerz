//! The primitives on Windows: they compile, and they fail closed (decision-46, TASK-175.3).
//!
//! Each primitive that would open, create, change or start something returns [`Fault`] with the
//! cause "not supported on Windows yet (TASK-175)" before it touches the file system or starts a
//! process. [`Handle`] has no value here, so every primitive that takes one is unreachable and
//! says so with an empty `match`: no check can be skipped, because nothing runs after a refusal.
//! The native port (decision-46, phase 2) replaces this module one primitive at a time.

mod change;
mod fault;
mod handle;
mod inspect;
mod listing;
mod lock;
mod open;
mod process;
mod terminal;
mod text;
mod user;

pub use fault::Fault;

pub(crate) use change::{
    create_child_folder, ensure_child_folder, link_child, move_child_folder_without_replacing,
    remove_child_folder, remove_tree, rename_child, rename_child_without_replacing, set_file_group,
    set_file_permissions, unlink_child,
};
pub(crate) use handle::{Handle, duplicate, into_file};
pub(crate) use inspect::{
    child_status, file_facts, is_executable_file, path_status, read_child_link, same_folder,
    status_of,
};
pub(crate) use listing::{Listing, list_folder};
pub(crate) use lock::lock_folder_exclusive;
pub(crate) use open::{
    create_child_file, create_child_file_as, open_child_file, open_child_folder, open_folder_path,
    open_folder_path_without_final_link, open_root_folder,
};
pub(crate) use process::{
    Process, end_current_group, parent_id, spawn_in_own_group, spawn_session_supervisor,
    start_new_session, terminating_signal,
};
pub(crate) use terminal::{
    Settings, discard_type_ahead, input_is_terminal, one_terminal, read_some,
};
pub(crate) use text::{os_str_bytes, os_string_from_bytes};
pub(crate) use user::{effective_groups, effective_user, is_effective_user};
