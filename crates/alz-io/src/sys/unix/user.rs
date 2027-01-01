//! The user that runs this process.

use rustix::process::{getegid, geteuid, getgroups};

/// The id of the effective user, which owns what alz trusts. `None` on a platform where the owner
/// of a file cannot be checked yet.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the platform seam has one signature: Windows has no user id to give"
)]
pub(crate) fn effective_user() -> Option<u32> {
    Some(geteuid().as_raw())
}

/// Whether `owner` is the effective user.
pub(crate) fn is_effective_user(owner: u32) -> bool {
    owner == geteuid().as_raw()
}

/// The groups of the user that runs this process: the effective group and every supplementary one.
/// A list that cannot be read is the effective group alone, which is the stricter answer.
pub(crate) fn effective_groups() -> Vec<u32> {
    std::iter::once(getegid().as_raw())
        .chain(
            getgroups()
                .unwrap_or_default()
                .into_iter()
                .map(rustix::fs::Gid::as_raw),
        )
        .collect()
}
