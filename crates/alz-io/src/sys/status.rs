//! What the platform says about one entry or one open handle.

use crate::sys::{EntryKind, is_effective_user};

/// Which file or folder: equal ids are the same entry. It is what `..` and a kept `.git` are
/// checked against, and never printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileId {
    volume: i128,
    index: i128,
}

impl FileId {
    /// The id of the entry at `index` on `volume`.
    pub(super) const fn new(volume: i128, index: i128) -> Self {
        Self { volume, index }
    }
}

/// What `fstat` (or `lstat`, for a name) said: the kind, the owner, the bits that matter to alz
/// and which entry it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Status {
    kind: EntryKind,
    owner: u32,
    group_or_others_can_write: bool,
    owner_can_execute: bool,
    id: FileId,
}

impl Status {
    /// A status with the given facts.
    pub(super) const fn new(
        kind: EntryKind,
        owner: u32,
        group_or_others_can_write: bool,
        owner_can_execute: bool,
        id: FileId,
    ) -> Self {
        Self {
            kind,
            owner,
            group_or_others_can_write,
            owner_can_execute,
            id,
        }
    }

    /// What the entry is.
    pub(crate) const fn kind(&self) -> EntryKind {
        self.kind
    }

    /// The user id that owns the entry.
    pub(crate) const fn owner(&self) -> u32 {
        self.owner
    }

    /// Whether group or others can write the entry.
    pub(crate) const fn writable_by_group_or_others(&self) -> bool {
        self.group_or_others_can_write
    }

    /// Whether the owner may execute the entry.
    pub(crate) const fn executable_by_owner(&self) -> bool {
        self.owner_can_execute
    }

    /// Which entry it is.
    pub(crate) const fn id(&self) -> FileId {
        self.id
    }

    /// Whether the user that runs this process owns the entry.
    pub(crate) fn owned_by_effective_user(&self) -> bool {
        is_effective_user(self.owner)
    }

    /// Whether the entry is private to the user that runs this process: owned by that user and
    /// not writable by group or others.
    pub(crate) fn is_private(&self) -> bool {
        self.owned_by_effective_user() && !self.group_or_others_can_write
    }
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::{FileId, Status};
    use crate::sys::{EntryKind, effective_user};

    fn folder(owner: u32, writable_by_group_or_others: bool) -> Status {
        Status::new(
            EntryKind::Folder,
            owner,
            writable_by_group_or_others,
            false,
            FileId::new(0, 0),
        )
    }

    #[test]
    fn a_folder_is_private_when_this_user_owns_it_and_neither_group_nor_others_can_write() {
        let own = effective_user().expect("a user id on Unix");
        let other = own.wrapping_add(1);
        assert!(folder(own, false).is_private());
        assert!(!folder(own, true).is_private());
        assert!(!folder(other, false).is_private());
    }
}
