//! The plan (spec §7.14 "The plan"): a pure function of the notes read in the account folders and
//! the files of the store. For each source note exactly one of copy, same, keep both or skip; the
//! indexes are merged; the digest of the whole is what `--apply` must be given back.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use super::index::{UndecodableIndex, utf8_index};
use super::note_name::FoldedName;
use crate::leak_guard::text::has_utf16_mark;
use crate::memory::migrate::{
    FolderRead, MergedIndex, NoteDigest, NoteName, PlanDigest, SourceEntry, SourceNote, SourceRead,
    StoreFile, StoreSnapshot, TildePath, Unread, keep_both_line, merge_index, with_provenance,
};
use crate::secret::{self, SecretKind};

/// A file the plan creates in the store: it never exists there beforehand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewFile {
    name: NoteName,
    bytes: Vec<u8>,
}

impl NewFile {
    /// The name in the store.
    #[must_use]
    pub const fn name(&self) -> &NoteName {
        &self.name
    }

    /// The bytes to write: the source note with its provenance (§7.14 "Provenance").
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// The kinds of token that the secret scan found in a note: at least one, never the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Findings {
    first: SecretKind,
    rest: Vec<SecretKind>,
}

impl Findings {
    /// The findings `first` and `rest`.
    #[must_use]
    pub const fn new(first: SecretKind, rest: Vec<SecretKind>) -> Self {
        Self { first, rest }
    }

    /// The findings in `kinds`, or `None` when the scan found nothing.
    #[must_use]
    pub fn of(kinds: &[SecretKind]) -> Option<Self> {
        kinds
            .split_first()
            .map(|(first, rest)| Self::new(*first, rest.to_vec()))
    }

    /// The kinds, in the order of the scan.
    pub fn kinds(&self) -> impl Iterator<Item = SecretKind> + '_ {
        std::iter::once(self.first).chain(self.rest.iter().copied())
    }
}

/// Why a source entry is skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkipReason {
    /// The entry was listed and never read.
    Unread(Unread),
    /// The memory folder's real path is outside the account folders.
    OutsideAccounts,
    /// The secret scan (§9.2) found these kinds in the note. Never the text.
    SecretFinding(Findings),
    /// The name is taken by other content, and so is `<stem>.alz-<h>.md`: nothing is overwritten.
    NameTaken,
    /// The source `MEMORY.md` starts with a UTF-16 byte order mark and is not well-formed UTF-16,
    /// so its lines cannot be read.
    UndecodableIndex,
}

impl SkipReason {
    /// A stable word for the reason, for the digest of the plan.
    const fn code(&self) -> &'static str {
        match self {
            Self::Unread(Unread::Link) => "link",
            Self::Unread(Unread::NotARegularFile) => "not-a-regular-file",
            Self::Unread(Unread::NotANoteName) => "not-a-note-name",
            Self::Unread(Unread::TooLarge) => "too-large",
            Self::Unread(Unread::Unreadable) => "unreadable",
            Self::OutsideAccounts => "outside-accounts",
            Self::SecretFinding(_) => "secret-finding",
            Self::NameTaken => "name-taken",
            Self::UndecodableIndex => "undecodable-index",
        }
    }
}

impl fmt::Display for SkipReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unread(why) => write!(formatter, "{why}"),
            Self::OutsideAccounts => {
                formatter.write_str("the folder's real path is outside the account folders")
            }
            Self::SecretFinding(kinds) => {
                let names: Vec<&str> = kinds.kinds().map(SecretKind::name).collect();
                write!(formatter, "secret finding: {}", names.join(", "))
            }
            Self::NameTaken => {
                formatter.write_str("the name and its suffixed name hold other content")
            }
            Self::UndecodableIndex => {
                formatter.write_str("the index is UTF-16 text that does not decode")
            }
        }
    }
}

/// What the plan does with one source entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// The store has no file of that name: create it.
    Copy(NewFile),
    /// The store, or an earlier source note, already holds this content: nothing to do.
    Same,
    /// The name holds different content: create the note as `<stem>.alz-<h>.md` and add a line
    /// for it to the index.
    KeepBoth(NewFile),
    /// Not copied.
    Skip(SkipReason),
}

/// What a plan entry is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    /// A note that was read.
    Note(NoteName),
    /// An entry that was not read; untrusted text, escaped before it is printed (§10.1).
    Entry(String),
    /// The whole memory folder.
    Folder,
}

impl Subject {
    /// The name, when there is one; untrusted text for [`Subject::Entry`].
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Note(name) => Some(name.as_str()),
            Self::Entry(name) => Some(name),
            Self::Folder => None,
        }
    }
}

/// One line of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannedEntry {
    from: TildePath,
    subject: Subject,
    action: Action,
}

impl PlannedEntry {
    /// The memory folder the entry is in, written from `~/`.
    #[must_use]
    pub const fn from(&self) -> &TildePath {
        &self.from
    }

    /// What the entry is.
    #[must_use]
    pub const fn subject(&self) -> &Subject {
        &self.subject
    }

    /// What the plan does with it.
    #[must_use]
    pub const fn action(&self) -> &Action {
        &self.action
    }
}

/// The index file to write: its name in the store and its merged bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexWrite {
    name: NoteName,
    merged: MergedIndex,
}

impl IndexWrite {
    /// The name to write: `MEMORY.md` for a new index, and the name the store's index already has
    /// (`memory.md`, say) when there is one, so that on a file system that ignores case the write
    /// replaces that file and no other.
    #[must_use]
    pub const fn name(&self) -> &NoteName {
        &self.name
    }

    /// The merged index.
    #[must_use]
    pub const fn merged(&self) -> &MergedIndex {
        &self.merged
    }
}

/// Why the plan does not touch the store's index although sources have lines for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexRefusal {
    /// The store's index starts with a UTF-16 byte order mark. Merging UTF-8 lines into it would
    /// corrupt it, and rewriting it would change its encoding, so it is left as it is.
    StoreIndexIsUtf16,
}

impl IndexRefusal {
    /// A stable word for the reason, for the digest of the plan.
    const fn code(self) -> &'static str {
        match self {
            Self::StoreIndexIsUtf16 => "store-index-is-utf-16",
        }
    }
}

impl fmt::Display for IndexRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StoreIndexIsUtf16 => {
                formatter.write_str("the store's index is UTF-16, so no line is added to it")
            }
        }
    }
}

/// What the plan does to the store's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexChange {
    /// Nothing to add.
    Unchanged,
    /// The store has no index: write this one, as `MEMORY.md`.
    Create(IndexWrite),
    /// Replace the store's index with this one, which starts with it, under the name the store's
    /// index has.
    Merge(IndexWrite),
    /// There are lines to add and they cannot be: the index is left as it is.
    Refused(IndexRefusal),
}

impl IndexChange {
    /// The index file to write, when the plan writes one.
    #[must_use]
    pub const fn write(&self) -> Option<&IndexWrite> {
        match self {
            Self::Create(write) | Self::Merge(write) => Some(write),
            Self::Unchanged | Self::Refused(_) => None,
        }
    }
}

/// The plan of a migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationPlan {
    entries: Vec<PlannedEntry>,
    index: IndexChange,
    digest: PlanDigest,
}

impl MigrationPlan {
    fn new(entries: Vec<PlannedEntry>, index: IndexChange) -> Self {
        let digest = PlanDigest::of(canonical(&entries, &index).as_bytes());
        Self {
            entries,
            index,
            digest,
        }
    }

    /// The source entries, in folder order and then name order.
    #[must_use]
    pub fn entries(&self) -> &[PlannedEntry] {
        &self.entries
    }

    /// What happens to `MEMORY.md`.
    #[must_use]
    pub const fn index(&self) -> &IndexChange {
        &self.index
    }

    /// The digest `--apply` must be given.
    #[must_use]
    pub const fn digest(&self) -> PlanDigest {
        self.digest
    }

    /// The files to create, in plan order.
    pub fn new_files(&self) -> impl Iterator<Item = &NewFile> + '_ {
        self.entries.iter().filter_map(|entry| match &entry.action {
            Action::Copy(file) | Action::KeepBoth(file) => Some(file),
            Action::Same | Action::Skip(_) => None,
        })
    }

    /// Whether a note was skipped because the secret scan found something in it. The command
    /// exits 1 then, after it has done the rest (decision-51 (c)).
    #[must_use]
    pub fn has_secret_findings(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| matches!(entry.action, Action::Skip(SkipReason::SecretFinding(_))))
    }

    /// Whether the plan writes nothing: no file to create and no index to write. Skipped entries
    /// and a refused index do not count (they are reported, and a second run plans the same).
    #[must_use]
    pub fn is_nothing_to_migrate(&self) -> bool {
        self.new_files().next().is_none() && self.index.write().is_none()
    }
}

/// The canonical text of a plan, which its digest covers: every field is length-prefixed, so no
/// untrusted name can shift one field into another.
fn canonical(entries: &[PlannedEntry], index: &IndexChange) -> String {
    let record = |parts: &[&str]| {
        let fields: String = parts
            .iter()
            .map(|part| [part.len().to_string().as_str(), ":", part].concat())
            .collect();
        format!("{fields}\n")
    };
    let entry_records = entries.iter().map(|entry| {
        let (subject_kind, subject) = match &entry.subject {
            Subject::Note(name) => ("note", name.as_str()),
            Subject::Entry(name) => ("entry", name.as_str()),
            Subject::Folder => ("folder", ""),
        };
        let file = |tag: &'static str, file: &NewFile| {
            (
                tag,
                file.name.as_str().to_owned(),
                NoteDigest::of(&file.bytes).to_hex(),
            )
        };
        let (tag, name, detail) = match &entry.action {
            Action::Copy(new) => file("copy", new),
            Action::KeepBoth(new) => file("keep-both", new),
            Action::Same => ("same", String::new(), String::new()),
            Action::Skip(why) => (why.code(), String::new(), why.to_string()),
        };
        record(&[
            "entry",
            entry.from.as_str(),
            subject_kind,
            subject,
            tag,
            &name,
            &detail,
        ])
    });
    let index_record = match index {
        IndexChange::Unchanged => record(&["index", "unchanged"]),
        IndexChange::Create(write) => index_record("create", write, &record),
        IndexChange::Merge(write) => index_record("merge", write, &record),
        IndexChange::Refused(why) => record(&["index", "refused", why.code()]),
    };
    entry_records.chain([index_record]).collect()
}

fn index_record(tag: &str, write: &IndexWrite, record: &impl Fn(&[&str]) -> String) -> String {
    record(&[
        "index",
        tag,
        write.name.as_str(),
        &NoteDigest::of(write.merged.bytes()).to_hex(),
        &write.merged.added().to_string(),
    ])
}

/// The plan state while the source entries are folded in order.
struct Planning {
    /// The files the store holds now or will hold when the plan so far is applied, by folded
    /// name: names that differ only in case or normalisation form share an entry, and a file
    /// system that ignores case holds one of them.
    held: BTreeMap<FoldedName, Vec<StoreFile>>,
    entries: Vec<PlannedEntry>,
    /// The bytes of each source `MEMORY.md` that passed the scan, in folder order.
    indexes: Vec<Vec<u8>>,
    /// The index lines of kept-both notes.
    keep_both_lines: Vec<String>,
}

impl Planning {
    fn start(store: &StoreSnapshot) -> Self {
        Self {
            held: store
                .files()
                .iter()
                .fold(BTreeMap::new(), |mut held, (name, file)| {
                    held.entry(name.folded())
                        .or_insert_with(Vec::new)
                        .push(*file);
                    held
                }),
            entries: Vec::new(),
            indexes: Vec::new(),
            keep_both_lines: Vec::new(),
        }
    }

    fn record(mut self, from: &TildePath, subject: Subject, action: Action) -> Self {
        self.entries.push(PlannedEntry {
            from: from.clone(),
            subject,
            action,
        });
        self
    }

    fn folder(self, source: &SourceRead) -> Self {
        match &source.read {
            FolderRead::OutsideAccounts => self.record(
                &source.folder,
                Subject::Folder,
                Action::Skip(SkipReason::OutsideAccounts),
            ),
            // Name order, then the entry itself, so the plan does not depend on the order in
            // which the folder was listed.
            FolderRead::Entries(entries) => entries
                .iter()
                .map(|entry| (entry.name(), entry))
                .collect::<BTreeSet<_>>()
                .into_iter()
                .fold(self, |planning, (_, entry)| {
                    planning.entry(&source.folder, entry)
                }),
        }
    }

    fn entry(self, folder: &TildePath, entry: &SourceEntry) -> Self {
        match entry {
            SourceEntry::Unread { name, why } => self.record(
                folder,
                Subject::Entry(name.clone()),
                Action::Skip(SkipReason::Unread(*why)),
            ),
            SourceEntry::Note(note) => {
                // The scan reads the bytes as §9.2 reads a file: UTF-16 after its byte order mark,
                // no NUL, invalid UTF-8 replaced.
                match Findings::of(&secret::scan_bytes(note.bytes())) {
                    Some(findings) => self.record(
                        folder,
                        Subject::Note(note.name().clone()),
                        Action::Skip(SkipReason::SecretFinding(findings)),
                    ),
                    None if note.name().is_index() => self.index(folder, note),
                    None => self.note(folder, note),
                }
            }
        }
    }

    /// Takes a source index into the merge, as UTF-8: a UTF-16 index is converted first, and one
    /// that does not decode is skipped with its reason.
    fn index(mut self, folder: &TildePath, note: &SourceNote) -> Self {
        match utf8_index(note.bytes()) {
            Ok(utf8) => {
                self.indexes.push(utf8.into_owned());
                self
            }
            Err(UndecodableIndex) => self.record(
                folder,
                Subject::Note(note.name().clone()),
                Action::Skip(SkipReason::UndecodableIndex),
            ),
        }
    }

    /// Places one note: under its name when the store has none (a case variant counts as the
    /// name), as the same when the content is there, else under `<stem>.alz-<h>.md`.
    fn note(self, folder: &TildePath, note: &SourceNote) -> Self {
        let digest = NoteDigest::of(note.bytes());
        let name = note.name();
        let kept_as = name.suffixed(&digest);
        let holds = |files: &Vec<StoreFile>| files.iter().any(|file| file.holds(&digest));
        match (
            self.held.get(&name.folded()),
            self.held.get(&kept_as.folded()),
        ) {
            (None, _) => self.create(folder, note, name, false),
            (Some(held), _) if holds(held) => {
                self.record(folder, Subject::Note(name.clone()), Action::Same)
            }
            (Some(_), None) => self.create(folder, note, &kept_as, true),
            (Some(_), Some(held)) if holds(held) => {
                self.record(folder, Subject::Note(name.clone()), Action::Same)
            }
            (Some(_), Some(_)) => self.record(
                folder,
                Subject::Note(name.clone()),
                Action::Skip(SkipReason::NameTaken),
            ),
        }
    }

    /// Plans a new file `target` holding `note` with its provenance.
    fn create(
        mut self,
        folder: &TildePath,
        note: &SourceNote,
        target: &NoteName,
        kept: bool,
    ) -> Self {
        let bytes = with_provenance(note.bytes(), &folder.join(note.name()));
        self.held
            .entry(target.folded())
            .or_default()
            .push(StoreFile::of(&bytes));
        let new = NewFile {
            name: target.clone(),
            bytes,
        };
        if kept {
            self.keep_both_lines
                .push(keep_both_line(note.name(), target));
            self.record(
                folder,
                Subject::Note(note.name().clone()),
                Action::KeepBoth(new),
            )
        } else {
            self.record(
                folder,
                Subject::Note(note.name().clone()),
                Action::Copy(new),
            )
        }
    }

    fn finish(self, store: &StoreSnapshot) -> MigrationPlan {
        let sources: Vec<&[u8]> = self.indexes.iter().map(Vec::as_slice).collect();
        let has_lines = !sources.is_empty() || !self.keep_both_lines.is_empty();
        let merged = merge_index(store.index(), &sources, &self.keep_both_lines);
        let write = |name: NoteName| IndexWrite {
            name,
            merged: merged.clone(),
        };
        let index = match (store.index_name(), store.index()) {
            (Some(_), Some(old)) if has_utf16_mark(old) && has_lines => {
                IndexChange::Refused(IndexRefusal::StoreIndexIsUtf16)
            }
            (Some(_), Some(old)) if old == merged.bytes() => IndexChange::Unchanged,
            (Some(name), _) => IndexChange::Merge(write(name.clone())),
            (None, _) if merged.bytes().is_empty() => IndexChange::Unchanged,
            (None, _) => IndexChange::Create(write(NoteName::index())),
        };
        MigrationPlan::new(self.entries, index)
    }
}

/// Plans the migration of `sources`, the memory folders in the order of the account folders, into
/// the store `store` (spec §7.14 "The plan"). For each source note, in folder order and then name
/// order, exactly one of:
/// - copy: the store has no file of that name and no earlier note was planned under it;
/// - same: the store, or an earlier source note, holds that content under that name (equal bytes,
///   or a recorded hash equal to the note's SHA-256);
/// - keep both: the name holds different content, so the note goes to `<stem>.alz-<h>.md`;
/// - skip: not read, the secret scan finds something in it, or both names hold other content.
///
/// A source `MEMORY.md` is merged into the index instead, unless it is skipped.
///
/// The result does not depend on the order of the entries within a folder, and it never names a
/// file the store has: nothing is overwritten.
#[must_use]
pub fn plan(sources: &[SourceRead], store: &StoreSnapshot) -> MigrationPlan {
    sources
        .iter()
        .fold(Planning::start(store), Planning::folder)
        .finish(store)
}
