//! What one `fstat` of an open file says: the facts `alz spec archive` decides on before it rewrites
//! a file (spec §9.6 "Archive").

use crate::sys::{EntryKind, FileId, FilePermissions, is_effective_user};

/// What `fstat` said about an open file: what it is, how many names it has, whose it is, which
/// group and which mode, and which file it is. The mode and the group that a rewritten file keeps
/// are taken from the same value that the owner and the link count were checked on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileFacts {
    kind: EntryKind,
    links: u64,
    owner: u32,
    group: u32,
    mode: u16,
    id: FileId,
}

impl FileFacts {
    /// Facts with the given values.
    pub(crate) const fn new(
        kind: EntryKind,
        links: u64,
        owner: u32,
        group: u32,
        mode: u16,
        id: FileId,
    ) -> Self {
        Self {
            kind,
            links,
            owner,
            group,
            mode,
            id,
        }
    }

    /// What the entry is.
    pub(crate) const fn kind(&self) -> EntryKind {
        self.kind
    }

    /// How many names the file has (`st_nlink`).
    pub(crate) const fn links(&self) -> u64 {
        self.links
    }

    /// The group id of the file.
    pub(crate) const fn group(&self) -> u32 {
        self.group
    }

    /// Which file it is.
    pub(crate) const fn id(&self) -> FileId {
        self.id
    }

    /// Whether the user that runs this process owns the file.
    pub(crate) fn owned_by_effective_user(&self) -> bool {
        is_effective_user(self.owner)
    }

    /// The permissions a rewrite of the file keeps: its permission bits, without the set-user-id,
    /// set-group-id and sticky bits.
    pub(crate) fn kept_permissions(&self) -> FilePermissions {
        FilePermissions::kept(self.mode)
    }

    /// Whether `other` is the same file in the same state as far as a rewrite cares: the same
    /// file, owner, group and mode.
    pub(crate) fn is_unchanged_by(&self, other: &Self) -> bool {
        self.id == other.id
            && self.owner == other.owner
            && self.group == other.group
            && self.mode == other.mode
    }
}
