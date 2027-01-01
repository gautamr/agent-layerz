//! The user that runs this process: not known on Windows yet.

/// The id of the effective user. `None` on Windows: the owner of a file cannot be checked yet, so
/// `accounts.yaml` and `allowed.yaml` are ignored with the reason of spec §7.13 ("the owner of the
/// file cannot be checked on this platform").
pub(crate) const fn effective_user() -> Option<u32> {
    None
}

/// Whether `owner` is the effective user: never, because the user is not known.
pub(crate) const fn is_effective_user(_owner: u32) -> bool {
    false
}

/// The groups of the user: none are known on Windows yet.
pub(crate) const fn effective_groups() -> Vec<u32> {
    Vec::new()
}
