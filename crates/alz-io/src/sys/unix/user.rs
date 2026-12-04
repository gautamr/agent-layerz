//! The user that runs this process.

use rustix::process::geteuid;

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
