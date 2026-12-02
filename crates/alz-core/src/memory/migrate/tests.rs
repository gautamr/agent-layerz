//! Tests of the migration core from spec §7.14 "Migrating existing memory": the examples of the
//! plan, and the seven laws of TASK-153.9 (nothing lost, no overwrite, idempotence, order
//! independence, the index, provenance, the key) as properties.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::{Strategy, any, prop, prop_assert, prop_assert_eq, proptest};

use super::{
    Action, Findings, FolderRead, IndexChange, IndexRefusal, KeyProblem, MAX_KEY_LENGTH,
    MigrationPlan, NoteDigest, NoteName, PlanDigest, ProjectKey, SkipReason, SnapshotError,
    SourceEntry, SourceNote, SourceRead, StoreFile, StoreSnapshot, Subject, TildePath, Unread,
    keep_both_line, merge_index, plan, recorded_hash, with_provenance,
};
use crate::leak_guard::text::strict_utf16;
use crate::path::AbsolutePath;
use crate::secret::{self, SecretKind};

mod reverse;

const SECRET: &str = "token AKIAIOSFODNN7EXAMPLE";

fn name(text: &str) -> NoteName {
    NoteName::try_from(text).expect("a note name")
}

fn folder(text: &str) -> TildePath {
    TildePath::try_from(text).expect("a path from home")
}

fn note_of_bytes(name_text: &str, bytes: Vec<u8>) -> SourceEntry {
    SourceEntry::Note(SourceNote::new(name(name_text), bytes).expect("a note"))
}

fn note(name_text: &str, content: &str) -> SourceEntry {
    note_of_bytes(name_text, content.as_bytes().to_vec())
}

fn read(folder_text: &str, entries: Vec<SourceEntry>) -> SourceRead {
    SourceRead {
        folder: folder(folder_text),
        read: FolderRead::Entries(entries),
    }
}

const ACCOUNT_A: &str = "~/.claude/projects/-x/memory/";
const ACCOUNT_B: &str = "~/.claude-work/projects/-x/memory/";

/// The store as files on disk, on a file system that ignores case: what the plan is applied to in
/// the laws. The index is the one file whose name folds to `MEMORY.md`, under the name it has
/// (`MEMORY.md`, `memory.md`, ...). A file created under a name that folds to a held one counts
/// as an overwrite; writing the index under a name that is not the held index's name does too.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Disk {
    files: BTreeMap<NoteName, Vec<u8>>,
    overwrites: usize,
}

impl Disk {
    /// A store with the note `files` and, when there is one, an index named `MEMORY.md`.
    fn new(files: BTreeMap<NoteName, Vec<u8>>, index: Option<Vec<u8>>) -> Self {
        Self::with_index(files, index.map(|bytes| (name("MEMORY.md"), bytes)))
    }

    /// A store with the note `files` (none named like the index) and an index file under `index`.
    fn with_index(files: BTreeMap<NoteName, Vec<u8>>, index: Option<(NoteName, Vec<u8>)>) -> Self {
        Self {
            files: files.into_iter().chain(index).collect(),
            overwrites: 0,
        }
    }

    /// The index file's name and bytes.
    fn index(&self) -> Option<(&NoteName, &Vec<u8>)> {
        self.files.iter().find(|(name, _)| name.is_index())
    }

    /// The index's bytes.
    fn index_bytes(&self) -> Option<&Vec<u8>> {
        self.index().map(|(_, bytes)| bytes)
    }

    /// The files that are notes: all but the index.
    fn notes(&self) -> impl Iterator<Item = (&NoteName, &Vec<u8>)> {
        self.files.iter().filter(|(name, _)| !name.is_index())
    }

    fn snapshot(&self) -> StoreSnapshot {
        StoreSnapshot::new(
            self.notes()
                .map(|(name, bytes)| (name.clone(), StoreFile::of(bytes))),
            self.index()
                .map(|(name, bytes)| (name.clone(), bytes.clone())),
        )
        .expect("a disk holds at most one index file, passed as the index")
    }

    /// What the store's writer does with a plan: create each new file, then write the index under
    /// the name the plan gives.
    fn applied(&self, plan: &MigrationPlan) -> Self {
        let (files, overwrites) = plan.new_files().fold(
            (self.files.clone(), self.overwrites),
            |(files, over), new| {
                let clash = files
                    .keys()
                    .any(|held| held.folded() == new.name().folded());
                let files = files
                    .into_iter()
                    .chain([(new.name().clone(), new.bytes().to_vec())])
                    .collect();
                (files, over + usize::from(clash))
            },
        );
        let Some(write) = plan.index().write() else {
            return Self { files, overwrites };
        };
        let replaces = self.index().is_some_and(|(held, _)| held == write.name());
        let clash = files
            .keys()
            .any(|held| held.folded() == write.name().folded());
        Self {
            files: files
                .into_iter()
                .chain([(write.name().clone(), write.merged().bytes().to_vec())])
                .collect(),
            overwrites: overwrites + usize::from(clash && !replaces),
        }
    }
}

fn action_of<'a>(plan: &'a MigrationPlan, from: &str, subject: &str) -> Option<&'a Action> {
    plan.entries()
        .iter()
        .find(|entry| entry.from().as_str() == from && entry.subject().name() == Some(subject))
        .map(super::plan::PlannedEntry::action)
}

fn is_copy(action: Option<&Action>) -> bool {
    matches!(action, Some(Action::Copy(_)))
}

fn aws() -> Action {
    Action::Skip(SkipReason::SecretFinding(Findings::new(
        SecretKind::AwsAccessKeyId,
        vec![],
    )))
}

fn utf16(text: &str, mark: [u8; 2], unit: fn(u16) -> [u8; 2]) -> Vec<u8> {
    mark.into_iter()
        .chain(text.encode_utf16().flat_map(unit))
        .collect()
}

// ---- Examples of the plan -------------------------------------------------------------------

/// Spec §7.14 "The plan": a note the store lacks is copied, with its provenance.
#[test]
fn a_note_the_store_lacks_is_copied_with_its_provenance() {
    let plan = plan(
        &[read(ACCOUNT_A, vec![note("a.md", "hello\n")])],
        &StoreSnapshot::default(),
    );
    let expected = with_provenance(b"hello\n", &folder(ACCOUNT_A).join(&name("a.md")));
    assert_eq!(
        action_of(&plan, ACCOUNT_A, "a.md").map(|action| matches!(action, Action::Copy(new) if new.bytes() == expected && new.name().as_str() == "a.md")),
        Some(true)
    );
    assert_eq!(plan.index(), &IndexChange::Unchanged);
    assert!(!plan.is_nothing_to_migrate());
}

/// Spec §7.14 "The plan": identical notes are kept once, whether in the store or in an earlier
/// source folder.
#[test]
fn identical_content_is_kept_once() {
    let store = Disk::new(
        BTreeMap::from([(name("held.md"), b"same\n".to_vec())]),
        None,
    );
    let plan = plan(
        &[
            read(
                ACCOUNT_A,
                vec![note("held.md", "same\n"), note("new.md", "n\n")],
            ),
            read(
                ACCOUNT_B,
                vec![note("held.md", "same\n"), note("new.md", "n\n")],
            ),
        ],
        &store.snapshot(),
    );
    assert_eq!(action_of(&plan, ACCOUNT_A, "held.md"), Some(&Action::Same));
    assert_eq!(action_of(&plan, ACCOUNT_B, "held.md"), Some(&Action::Same));
    assert!(is_copy(action_of(&plan, ACCOUNT_A, "new.md")));
    assert_eq!(action_of(&plan, ACCOUNT_B, "new.md"), Some(&Action::Same));
    assert_eq!(plan.new_files().count(), 1);
}

/// Spec §7.14 "The plan": a name clash with different content keeps both; the copy is
/// `<stem>.alz-<h>.md` and the index gets one line for it.
#[test]
fn a_name_clash_keeps_both_under_a_suffixed_name_with_one_index_line() {
    let store = Disk::new(
        BTreeMap::from([(name("a.md"), b"mine\n".to_vec())]),
        Some(b"- [a](a.md)\n".to_vec()),
    );
    let plan = plan(
        &[read(ACCOUNT_A, vec![note("a.md", "theirs\n")])],
        &store.snapshot(),
    );
    let suffixed = format!("a.alz-{}.md", NoteDigest::of(b"theirs\n").short());
    assert!(
        matches!(action_of(&plan, ACCOUNT_A, "a.md"), Some(Action::KeepBoth(new)) if new.name().as_str() == suffixed)
    );
    let IndexChange::Merge(write) = plan.index() else {
        panic!("the index is merged: {:?}", plan.index());
    };
    let merged = write.merged();
    assert_eq!(write.name().as_str(), "MEMORY.md");
    assert_eq!(
        String::from_utf8_lossy(merged.bytes()),
        format!("- [a](a.md)\n- [a.md (migrated copy)](<{suffixed}>)\n")
    );
    assert_eq!(merged.added(), 1);
}

/// Spec §7.14 "The plan": when the suffixed name already holds the same content it is *same*,
/// and when it holds other content the note is skipped, never overwritten.
#[test]
fn a_suffixed_name_that_holds_the_content_is_same_and_one_that_holds_other_content_is_skipped() {
    let theirs = "theirs\n";
    let suffixed = name("a.md").suffixed(&NoteDigest::of(theirs.as_bytes()));
    let with = |content: &str| {
        Disk::new(
            BTreeMap::from([
                (name("a.md"), b"mine\n".to_vec()),
                (suffixed.clone(), content.as_bytes().to_vec()),
            ]),
            None,
        )
    };
    let sources = [read(ACCOUNT_A, vec![note("a.md", theirs)])];
    let same = plan(&sources, &with(theirs).snapshot());
    assert_eq!(action_of(&same, ACCOUNT_A, "a.md"), Some(&Action::Same));
    let taken = plan(&sources, &with("something else\n").snapshot());
    assert_eq!(
        action_of(&taken, ACCOUNT_A, "a.md"),
        Some(&Action::Skip(SkipReason::NameTaken))
    );
}

/// Spec §7.14 "The plan": a case variant of a held name is a clash, so a note `foo.md` next to a
/// store file `Foo.md` with other content is kept under the suffixed name, with the same content
/// it is *same*, and when a case variant of the suffixed name is held it is skipped.
#[test]
fn a_case_variant_of_a_held_name_is_a_clash() {
    let theirs = "theirs\n";
    let sources = [read(ACCOUNT_A, vec![note("foo.md", theirs)])];
    let suffixed = format!("foo.alz-{}.md", NoteDigest::of(theirs.as_bytes()).short());
    let held = |files: &[(&str, &str)]| {
        Disk::new(
            files
                .iter()
                .map(|(n, c)| (name(n), c.as_bytes().to_vec()))
                .collect(),
            None,
        )
    };
    let clash = plan(&sources, &held(&[("Foo.md", "mine\n")]).snapshot());
    assert!(
        matches!(action_of(&clash, ACCOUNT_A, "foo.md"), Some(Action::KeepBoth(new)) if new.name().as_str() == suffixed)
    );
    let same = plan(&sources, &held(&[("FOO.md", theirs)]).snapshot());
    assert_eq!(action_of(&same, ACCOUNT_A, "foo.md"), Some(&Action::Same));
    let variant = suffixed.to_uppercase().replace(".MD", ".md");
    let taken = plan(
        &sources,
        &held(&[("Foo.md", "mine\n"), (variant.as_str(), "other\n")]).snapshot(),
    );
    assert_eq!(
        action_of(&taken, ACCOUNT_A, "foo.md"),
        Some(&Action::Skip(SkipReason::NameTaken))
    );
}

/// Spec §7.14 "The plan": two source notes whose names differ only in case never both plan a
/// plain copy, in one folder or in two; and a second plan against the applied store is quiet.
#[test]
fn two_sources_that_differ_only_in_case_never_both_copy() {
    let one_folder = [read(
        ACCOUNT_A,
        vec![note("Foo.md", "upper\n"), note("foo.md", "lower\n")],
    )];
    let two_folders = [
        read(ACCOUNT_A, vec![note("foo.md", "lower\n")]),
        read(ACCOUNT_B, vec![note("Foo.md", "upper\n")]),
    ];
    for sources in [&one_folder[..], &two_folders[..]] {
        let planned = plan(sources, &StoreSnapshot::default());
        let kinds: Vec<&Action> = planned
            .entries()
            .iter()
            .map(super::plan::PlannedEntry::action)
            .collect();
        assert_eq!(
            kinds
                .iter()
                .filter(|action| matches!(action, Action::Copy(_)))
                .count(),
            1
        );
        assert_eq!(
            kinds
                .iter()
                .filter(|action| matches!(action, Action::KeepBoth(_)))
                .count(),
            1
        );
        let after = Disk::default().applied(&planned);
        assert_eq!(after.overwrites, 0);
        assert!(plan(sources, &after.snapshot()).is_nothing_to_migrate());
    }
    let same_content = [read(
        ACCOUNT_A,
        vec![note("Foo.md", "same\n"), note("foo.md", "same\n")],
    )];
    let planned = plan(&same_content, &StoreSnapshot::default());
    assert_eq!(planned.new_files().count(), 1);
}

/// Spec §7.14 "The plan": every case variant of `MEMORY.md` is the index. A source note
/// `memory.md` is merged and never copied as a plain note, and a store file `memory.md` is the
/// store's index, never a note that a new `MEMORY.md` could overwrite.
#[test]
fn a_case_variant_of_memory_md_is_the_index_and_never_a_plain_note() {
    let planned = plan(
        &[read(
            ACCOUNT_A,
            vec![
                note("memory.md", "- [a](a.md)\n"),
                note("Memory.md", "- [b](b.md)\n"),
            ],
        )],
        &StoreSnapshot::default(),
    );
    assert_eq!(planned.new_files().count(), 0);
    let IndexChange::Create(write) = planned.index() else {
        panic!("the index is created: {:?}", planned.index());
    };
    assert_eq!(write.name().as_str(), "MEMORY.md");
    assert_eq!(write.merged().bytes(), b"- [b](b.md)\n- [a](a.md)\n");
}

/// Spec §7.14 "The plan": the store's existing index keeps its name. With `memory.md` = `z` and
/// a source `MEMORY.md` = `a`, the plan merges into `memory.md`, so the `z` line is kept and no
/// second file is created; a snapshot that lists such a file among the notes, or names an index
/// that is none, does not build.
#[test]
fn the_existing_index_keeps_its_name_and_a_snapshot_cannot_hide_it() {
    let held = || {
        StoreSnapshot::new([], Some((name("memory.md"), b"- [z](z.md)\n".to_vec())))
            .expect("a snapshot")
    };
    let planned = plan(
        &[read(
            ACCOUNT_A,
            vec![note("MEMORY.md", "- [a](a.md)\n"), note("a.md", "x\n")],
        )],
        &held(),
    );
    let IndexChange::Merge(write) = planned.index() else {
        panic!("the index is merged: {:?}", planned.index());
    };
    assert_eq!(write.name().as_str(), "memory.md");
    assert_eq!(write.merged().bytes(), b"- [z](z.md)\n- [a](a.md)\n");
    assert_eq!(planned.new_files().count(), 1);
    assert!(is_copy(action_of(&planned, ACCOUNT_A, "a.md")));
    let listed = StoreSnapshot::new([(name("memory.md"), StoreFile::of(b"z"))], None);
    assert_eq!(listed, Err(SnapshotError::IndexListedAsNote));
    let two = StoreSnapshot::new(
        [(name("Memory.md"), StoreFile::of(b"z"))],
        Some((name("MEMORY.md"), b"a".to_vec())),
    );
    assert_eq!(two, Err(SnapshotError::IndexListedAsNote));
    let wrong = StoreSnapshot::new([], Some((name("a.md"), b"a".to_vec())));
    assert_eq!(wrong, Err(SnapshotError::NotAnIndexName));
}

/// Spec §7.14 "The plan": a UTF-16 source index is converted to UTF-8 before it is merged, one
/// that does not decode is skipped with its reason, and a store index that is UTF-16 is never
/// merged into: the plan says so, the notes are still copied.
#[test]
fn a_utf16_index_is_converted_skipped_or_refused_and_never_merged_as_bytes() {
    let le = |text: &str| utf16(text, [0xFF, 0xFE], u16::to_le_bytes);
    let be = |text: &str| utf16(text, [0xFE, 0xFF], u16::to_be_bytes);
    let store = Disk::new(BTreeMap::new(), Some(b"- [a](a.md)\n".to_vec()));
    let planned = plan(
        &[
            read(
                ACCOUNT_A,
                vec![note_of_bytes("MEMORY.md", le("- [b](b.md)\n"))],
            ),
            read(
                ACCOUNT_B,
                vec![note_of_bytes("MEMORY.md", be("- [c](c.md)\n"))],
            ),
        ],
        &store.snapshot(),
    );
    let IndexChange::Merge(write) = planned.index() else {
        panic!("the index is merged: {:?}", planned.index());
    };
    assert_eq!(
        write.merged().bytes(),
        b"- [a](a.md)\n- [b](b.md)\n- [c](c.md)\n"
    );
    let broken = [0xFF, 0xFE, b'a', 0, 0x41];
    let planned = plan(
        &[read(
            ACCOUNT_A,
            vec![note_of_bytes("MEMORY.md", broken.to_vec())],
        )],
        &store.snapshot(),
    );
    assert_eq!(
        action_of(&planned, ACCOUNT_A, "MEMORY.md"),
        Some(&Action::Skip(SkipReason::UndecodableIndex))
    );
    assert_eq!(planned.index(), &IndexChange::Unchanged);
    let utf16_store = Disk::new(BTreeMap::new(), Some(le("- [a](a.md)\n")));
    let sources = [read(
        ACCOUNT_A,
        vec![note("MEMORY.md", "- [b](b.md)\n"), note("b.md", "x\n")],
    )];
    let planned = plan(&sources, &utf16_store.snapshot());
    assert_eq!(
        planned.index(),
        &IndexChange::Refused(IndexRefusal::StoreIndexIsUtf16)
    );
    assert!(is_copy(action_of(&planned, ACCOUNT_A, "b.md")));
    let after = utf16_store.applied(&planned);
    assert_eq!(after.index_bytes(), utf16_store.index_bytes());
    let quiet = plan(
        &[read(ACCOUNT_A, vec![note("b.md", "x\n")])],
        &after.snapshot(),
    );
    assert_eq!(quiet.index(), &IndexChange::Unchanged);
}

/// Spec §7.14 "Secrets": a note with a finding is skipped by rule, the rest of the plan stands,
/// and the plan never holds the text.
#[test]
fn a_note_with_a_secret_is_skipped_by_rule_and_the_rest_is_planned() {
    let plan = plan(
        &[read(
            ACCOUNT_A,
            vec![
                note("bad.md", SECRET),
                note("ok.md", "fine\n"),
                note("MEMORY.md", SECRET),
            ],
        )],
        &StoreSnapshot::default(),
    );
    assert_eq!(action_of(&plan, ACCOUNT_A, "bad.md"), Some(&aws()));
    assert_eq!(action_of(&plan, ACCOUNT_A, "MEMORY.md"), Some(&aws()));
    assert!(is_copy(action_of(&plan, ACCOUNT_A, "ok.md")));
    assert_eq!(plan.index(), &IndexChange::Unchanged);
    assert!(!format!("{plan:?}").contains("AKIA"));
}

/// Spec §7.14 "Secrets" and §9.2: the scan decodes a note as the leak guard does, so a key in a
/// UTF-16 note (either byte order, with its byte order mark) and a key with NUL bytes inside it
/// are found, and a plain UTF-8 note with a leading byte order mark is read as UTF-8.
#[test]
fn the_secret_scan_reads_a_note_as_the_leak_guard_does() {
    let key = "AKIAIOSFODNN7EXAMPLE";
    let sources = [read(
        ACCOUNT_A,
        vec![
            note_of_bytes("le.md", utf16(key, [0xFF, 0xFE], u16::to_le_bytes)),
            note_of_bytes("be.md", utf16(key, [0xFE, 0xFF], u16::to_be_bytes)),
            note("nul.md", "AKIAIOSFODNN7EX\0AMPLE"),
            note("bom.md", &format!("\u{feff}token {key}")),
            note_of_bytes("clean.md", utf16("fine", [0xFF, 0xFE], u16::to_le_bytes)),
        ],
    )];
    let planned = plan(&sources, &StoreSnapshot::default());
    for skipped in ["le.md", "be.md", "nul.md", "bom.md"] {
        assert_eq!(
            action_of(&planned, ACCOUNT_A, skipped),
            Some(&aws()),
            "{skipped}"
        );
    }
    assert!(is_copy(action_of(&planned, ACCOUNT_A, "clean.md")));
    assert_eq!(planned.new_files().count(), 1);
}

/// Spec §7.14 "Sources": entries that were not read and folders outside the account folders are
/// skipped with their reason.
#[test]
fn unread_entries_and_outside_folders_are_skipped_with_their_reason() {
    let sources = [
        read(
            ACCOUNT_A,
            vec![SourceEntry::Unread {
                name: "link.md".to_owned(),
                why: Unread::Link,
            }],
        ),
        SourceRead {
            folder: folder(ACCOUNT_B),
            read: FolderRead::OutsideAccounts,
        },
    ];
    let plan = plan(&sources, &StoreSnapshot::default());
    assert_eq!(
        action_of(&plan, ACCOUNT_A, "link.md"),
        Some(&Action::Skip(SkipReason::Unread(Unread::Link)))
    );
    assert!(
        plan.entries()
            .iter()
            .any(|entry| entry.subject() == &Subject::Folder
                && entry.action() == &Action::Skip(SkipReason::OutsideAccounts))
    );
    assert!(plan.is_nothing_to_migrate());
}

/// Spec §7.14 "The plan": with no index in the store, the first source's is taken byte for byte,
/// then later ones add their missing lines.
#[test]
fn without_a_store_index_the_first_source_index_is_taken_byte_for_byte() {
    let plan = plan(
        &[
            read(
                ACCOUNT_A,
                vec![note("MEMORY.md", "- [a](a.md)  \n\n- [b](b.md)")],
            ),
            read(
                ACCOUNT_B,
                vec![note("MEMORY.md", "- [a](a.md)\n- [c](c.md)\n")],
            ),
        ],
        &StoreSnapshot::default(),
    );
    let IndexChange::Create(write) = plan.index() else {
        panic!("the index is created: {:?}", plan.index());
    };
    let merged = write.merged();
    assert_eq!(
        String::from_utf8_lossy(merged.bytes()),
        "- [a](a.md)  \n\n- [b](b.md)\n- [c](c.md)\n"
    );
    assert_eq!(merged.added(), 3);
}

/// Spec §7.14 "Dry run, then apply": the digest is 12 hex digits, equal for equal inputs and
/// different when a source note, the store or the order of folders changes what is planned.
#[test]
fn the_plan_digest_changes_with_what_is_planned_and_not_otherwise() {
    let sources = |content: &str| [read(ACCOUNT_A, vec![note("a.md", content)])];
    let base = plan(&sources("one\n"), &StoreSnapshot::default());
    assert_eq!(
        base.digest(),
        plan(&sources("one\n"), &StoreSnapshot::default()).digest()
    );
    assert_eq!(base.digest().to_string().len(), 12);
    assert_eq!(
        PlanDigest::try_from(base.digest().to_string().as_str()),
        Ok(base.digest())
    );
    assert_ne!(
        base.digest(),
        plan(&sources("two\n"), &StoreSnapshot::default()).digest()
    );
    let held = Disk::new(BTreeMap::from([(name("a.md"), b"x".to_vec())]), None);
    assert_ne!(
        base.digest(),
        plan(&sources("one\n"), &held.snapshot()).digest()
    );
    let moved = [read(ACCOUNT_B, vec![note("a.md", "one\n")])];
    assert_ne!(
        base.digest(),
        plan(&moved, &StoreSnapshot::default()).digest()
    );
}

/// A note whose bytes are already in the store with provenance is the same by its recorded hash
/// (spec §7.14 "Provenance"): a second run of a copy that was edited by Claude since.
#[test]
fn a_store_note_is_the_same_by_its_recorded_hash_when_its_bytes_changed() {
    let source = b"body\n";
    let migrated = with_provenance(source, &folder(ACCOUNT_A).join(&name("a.md")));
    let edited = [migrated.as_slice(), b"more\n"].concat();
    let store = Disk::new(BTreeMap::from([(name("a.md"), edited)]), None);
    let plan = plan(
        &[read(ACCOUNT_A, vec![note("a.md", "body\n")])],
        &store.snapshot(),
    );
    assert_eq!(action_of(&plan, ACCOUNT_A, "a.md"), Some(&Action::Same));
}

/// The index line of a kept-both note names the original and links the suffixed copy, the target
/// in `<...>` so a name with a space or a parenthesis is still one link.
#[test]
fn the_keep_both_line_names_the_original_and_links_the_copy() {
    assert_eq!(
        keep_both_line(&name("a.md"), &name("a.alz-ba7816bf.md")),
        "- [a.md (migrated copy)](<a.alz-ba7816bf.md>)"
    );
    assert_eq!(
        keep_both_line(&name("a [b] (c).md"), &name("a [b] (c).alz-ba7816bf.md")),
        "- [a \\[b\\] (c).md (migrated copy)](<a [b] (c).alz-ba7816bf.md>)"
    );
    assert_eq!(
        keep_both_line(&name("x<y>\\z).md"), &name("x<y>\\z).alz-ba7816bf.md")),
        "- [x<y>\\\\z).md (migrated copy)](<x\\<y\\>\\\\z).alz-ba7816bf.md>)"
    );
}

// ---- Generators -----------------------------------------------------------------------------

fn note_names() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec![
        "a.md",
        "b.md",
        "c.md",
        "A.md",
        "B.md",
        "MEMORY.md",
        "memory.md",
    ])
}

fn contents() -> impl Strategy<Value = String> {
    let keyed = format!("---\nalz_source_sha256: {}\n---\nq\n", NoteDigest::of(b"x"));
    prop::sample::select(vec![
        String::new(),
        "x".to_owned(),
        "y\n".to_owned(),
        "---\nname: x\n---\nbody\n".to_owned(),
        "---\nname: y\n---\nbody\n".to_owned(),
        "---\r\nname: x\r\n---\r\nbody\r\n".to_owned(),
        "\u{feff}---\nname: x\n---\nbody\n".to_owned(),
        "no front\n".to_owned(),
        // Notes that carry provenance keys of their own, which `with_provenance` drops: a copy of
        // one is not an exact `with_provenance` of it, so the round trips need the stripped rule.
        "---\nalz_migrated_from: 'old'\nname: x\n---\nbody\n".to_owned(),
        "---\nname: x\nalz_source_sha256: not a hash\n---\nbody\n".to_owned(),
        "---\nalz_migrated_from: >-\n  old\n  more\nname: x\n---\n".to_owned(),
        "- [a](a.md)\n\n- [b](b.md)\n".to_owned(),
        "- [b](b.md)  \n- [c](c.md)".to_owned(),
        "\u{feff}- [a](a.md)\n- [z](z.md)\n".to_owned(),
        keyed,
        SECRET.to_owned(),
    ])
}

/// The entries of one folder: a folder lists each name once.
fn entries() -> impl Strategy<Value = Vec<SourceEntry>> {
    prop::collection::vec(any_entry(), 0..5).prop_map(|entries| {
        entries
            .into_iter()
            .map(|entry| (entry.name().to_owned(), entry))
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .collect()
    })
}

fn any_entry() -> impl Strategy<Value = SourceEntry> {
    let unread = (
        prop::sample::select(vec!["dir", "l.md", ".h.md"]),
        prop::sample::select(vec![
            Unread::Link,
            Unread::NotARegularFile,
            Unread::NotANoteName,
        ]),
    )
        .prop_map(|(name, why)| SourceEntry::Unread {
            name: name.to_owned(),
            why,
        });
    proptest::prop_oneof![
        8 => (note_names(), contents()).prop_map(|(n, c)| note(n, &c)),
        2 => (index_names(), index_files()).prop_map(|(n, bytes)| note_of_bytes(n, bytes)),
        1 => unread,
    ]
}

/// The names an index can have: `MEMORY.md` and its case variants.
fn index_names() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["MEMORY.md", "memory.md", "Memory.md"])
}

/// The bytes of an index: UTF-8 contents, and UTF-16 text in either byte order, well formed or
/// not (an odd last byte, an unpaired surrogate).
fn index_files() -> impl Strategy<Value = Vec<u8>> {
    let le = |text: &str| utf16(text, [0xFF, 0xFE], u16::to_le_bytes);
    let be = |text: &str| utf16(text, [0xFE, 0xFF], u16::to_be_bytes);
    let utf16_files = vec![
        le("- [a](a.md)\n- [q](q.md)\n"),
        be("- [b](b.md)\n\n- [q](q.md)"),
        le(""),
        vec![0xFF, 0xFE, b'a', 0, 0x41],
        vec![0xFF, 0xFE, 0x00, 0xD8],
        vec![0xFE, 0xFF, 0xD8, 0x00],
    ];
    proptest::prop_oneof![
        3 => contents().prop_map(String::into_bytes),
        1 => prop::sample::select(utf16_files),
    ]
}

/// The folders to read: each real folder once, in any order (the capability layer reads a folder
/// that is reached through two account folders only once).
fn sources() -> impl Strategy<Value = Vec<SourceRead>> {
    let folders = prop::sample::select(vec![
        ACCOUNT_A,
        ACCOUNT_B,
        "~/.claude-alt/projects/-x/memory/",
    ]);
    prop::collection::vec((folders, entries()), 0..4).prop_map(|folders| {
        folders
            .into_iter()
            .fold(
                Vec::new(),
                |kept: Vec<(&str, Vec<SourceEntry>)>, (folder, entries)| {
                    if kept.iter().any(|(seen, _)| *seen == folder) {
                        kept
                    } else {
                        kept.into_iter().chain([(folder, entries)]).collect()
                    }
                },
            )
            .into_iter()
            .map(|(folder, entries)| read(folder, entries))
            .collect()
    })
}

/// The files of a store: plain notes with case variants, and notes named `<stem>.alz-<h>.md` that
/// hold the content `<h>` was taken from or other content, so the suffixed-name branches of the
/// plan (same, and name taken) are reached.
fn disk_files() -> impl Strategy<Value = BTreeMap<NoteName, Vec<u8>>> {
    let plain = prop::collection::btree_map(
        prop::sample::select(vec!["a.md", "b.md", "c.md", "A.md", "B.md"]).prop_map(name),
        contents().prop_map(String::into_bytes),
        0..4,
    );
    let suffixed = prop::collection::vec(
        (
            prop::sample::select(vec!["a.md", "b.md", "c.md", "A.md"]),
            contents(),
            contents(),
        ),
        0..3,
    )
    .prop_map(|files| {
        files
            .into_iter()
            .map(|(stem, taken_from, held)| {
                (
                    name(stem).suffixed(&NoteDigest::of(taken_from.as_bytes())),
                    held.into_bytes(),
                )
            })
            .collect::<Vec<_>>()
    });
    (plain, suffixed).prop_map(|(plain, suffixed)| plain.into_iter().chain(suffixed).collect())
}

/// A store: the notes, and an index that has one of the names an index can have (a store that
/// already holds `memory.md` or `Memory.md` is a store whose index has that name).
fn disks() -> impl Strategy<Value = Disk> {
    (
        disk_files(),
        proptest::option::of((index_names().prop_map(name), index_files())),
    )
        .prop_map(|(files, index)| Disk::with_index(files, index))
}

fn notes_of(sources: &[SourceRead]) -> Vec<(&TildePath, &SourceNote)> {
    sources
        .iter()
        .flat_map(|source| match &source.read {
            FolderRead::Entries(entries) => entries
                .iter()
                .filter_map(|entry| match entry {
                    SourceEntry::Note(note) => Some((&source.folder, note)),
                    SourceEntry::Unread { .. } => None,
                })
                .collect(),
            FolderRead::OutsideAccounts => Vec::new(),
        })
        .collect()
}

fn has_finding(note: &SourceNote) -> bool {
    !secret::scan_bytes(note.bytes()).is_empty()
}

/// The lines of an index that are not blank, each without a byte order mark and trailing white
/// space: the form in which the merge compares lines.
fn non_blank_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .split(|byte| *byte == b'\n')
        .map(|line| {
            line.strip_prefix(&[0xEF, 0xBB, 0xBF][..])
                .unwrap_or(line)
                .trim_ascii_end()
                .to_vec()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

proptest! {
    /// Law 1, nothing lost: after apply, every source note is in the store (its bytes or a
    /// recorded hash equal) or the plan skips it with a reason; every source index line is in the
    /// index; every entry that was not read is skipped.
    #[test]
    fn nothing_is_lost(sources in sources(), before in disks()) {
        let planned = plan(&sources, &before.snapshot());
        let after = before.applied(&planned);
        for (from, note) in notes_of(&sources) {
            if has_finding(note) {
                prop_assert!(matches!(
                    action_of(&planned, from.as_str(), note.name().as_str()),
                    Some(Action::Skip(SkipReason::SecretFinding(_)))
                ));
            } else if note.name().is_index() {
                // A UTF-16 index is merged as the UTF-8 text it decodes to; one that does not
                // decode is skipped; and a store index in UTF-16 takes no line at all.
                match strict_utf16(note.bytes()) {
                    Some(Err(_)) => prop_assert_eq!(
                        action_of(&planned, from.as_str(), note.name().as_str()),
                        Some(&Action::Skip(SkipReason::UndecodableIndex))
                    ),
                    decoded if !matches!(planned.index(), IndexChange::Refused(_)) => {
                        let text = decoded.map_or_else(|| note.bytes().to_vec(), |text| text.unwrap_or_default().into_bytes());
                        let lines = non_blank_lines(after.index_bytes().map_or(&[][..], Vec::as_slice));
                        for line in non_blank_lines(&text) {
                            prop_assert!(lines.contains(&line));
                        }
                    }
                    Some(Ok(_)) | None => {}
                }
            } else {
                let source = StoreFile::of(note.bytes());
                let held = after.files.values().any(|bytes| StoreFile::of(bytes).is_same_as(&source));
                let skipped = matches!(
                    action_of(&planned, from.as_str(), note.name().as_str()),
                    Some(Action::Skip(SkipReason::NameTaken))
                );
                prop_assert!(held || skipped, "{:?} from {from}", note.name());
            }
        }
        for (from, entries) in sources.iter().filter_map(|s| match &s.read {
            FolderRead::Entries(e) => Some((&s.folder, e)),
            FolderRead::OutsideAccounts => None,
        }) {
            for unread in entries.iter().filter(|e| matches!(e, SourceEntry::Unread { .. })) {
                prop_assert!(matches!(
                    action_of(&planned, from.as_str(), unread.name()),
                    Some(Action::Skip(SkipReason::Unread(_)))
                ));
            }
        }
    }

    /// Law 2, no overwrite: every store file is byte-identical after apply, no file the plan
    /// creates has the name, or a case variant of the name, of a file that exists or that the plan
    /// creates earlier, and no file is created as the index.
    #[test]
    fn no_store_file_is_overwritten(sources in sources(), before in disks()) {
        let planned = plan(&sources, &before.snapshot());
        let after = before.applied(&planned);
        prop_assert_eq!(after.overwrites, 0);
        for (file, bytes) in before.notes() {
            prop_assert_eq!(after.files.get(file), Some(bytes));
        }
        let targets: Vec<&NoteName> = planned.new_files().map(super::NewFile::name).collect();
        let folded: BTreeSet<_> = targets.iter().map(|target| target.folded()).collect();
        prop_assert_eq!(folded.len(), targets.len());
        for target in targets {
            prop_assert!(before.files.keys().all(|held| held.folded() != target.folded()), "{target}");
            prop_assert!(!target.is_index());
        }
        // The index is the one file that is written to, under the name it already has, and its
        // old bytes are a prefix of the new ones; there is never a second index file.
        if let Some((held, old)) = before.index() {
            prop_assert_eq!(after.index().map(|(name, _)| name), Some(held));
            prop_assert!(after.index_bytes().is_some_and(|new| new.starts_with(old)));
        }
        prop_assert!(after.files.keys().filter(|file| file.is_index()).count() <= 1);
    }

    /// Law 3, idempotence: planning against the applied store copies, keeps and merges nothing,
    /// so applying again writes nothing.
    #[test]
    fn a_second_plan_has_nothing_to_migrate(sources in sources(), before in disks()) {
        let after = before.applied(&plan(&sources, &before.snapshot()));
        let again = plan(&sources, &after.snapshot());
        prop_assert_eq!(again.new_files().count(), 0);
        prop_assert!(matches!(again.index(), IndexChange::Unchanged | IndexChange::Refused(_)));
        prop_assert!(again.is_nothing_to_migrate());
        prop_assert_eq!(after.applied(&again), after);
    }

    /// Law 4, order independence: the plan, its digest included, does not depend on the order in
    /// which the entries of a folder are listed. (The order of the folders does matter, and is
    /// the order of the account folders.)
    #[test]
    fn the_order_of_entries_within_a_folder_does_not_matter(
        sources in sources(),
        before in disks(),
        turn in any::<usize>(),
    ) {
        let rotated: Vec<SourceRead> = sources
            .iter()
            .map(|source| match &source.read {
                FolderRead::Entries(entries) => {
                    let mut turned: Vec<SourceEntry> = entries.iter().rev().cloned().collect();
                    let by = turn.checked_rem(turned.len()).unwrap_or(0);
                    turned.rotate_left(by);
                    SourceRead { folder: source.folder.clone(), read: FolderRead::Entries(turned) }
                }
                FolderRead::OutsideAccounts => source.clone(),
            })
            .collect();
        prop_assert_eq!(plan(&sources, &before.snapshot()), plan(&rotated, &before.snapshot()));
    }

    /// Law 4, determinism: the same inputs give the same plan and digest.
    #[test]
    fn the_same_inputs_give_the_same_plan(sources in sources(), before in disks()) {
        prop_assert_eq!(plan(&sources, &before.snapshot()), plan(&sources, &before.snapshot()));
    }
}

// ---- Law 5: the index ----------------------------------------------------------------------

fn index_texts() -> impl Strategy<Value = Vec<u8>> {
    (
        prop::collection::vec(
            prop::sample::select(vec![
                "a",
                "b",
                "c",
                "",
                "  ",
                "a  ",
                "\u{feff}a",
                "\u{feff}",
                "- [x](x.md)",
            ]),
            0..7,
        ),
        any::<bool>(),
    )
        .prop_map(|(lines, newline)| {
            let text = lines.join("\n");
            if newline {
                format!("{text}\n").into_bytes()
            } else {
                text.into_bytes()
            }
        })
}

fn doubled_blank_lines(bytes: &[u8]) -> usize {
    let lines: Vec<bool> = bytes
        .strip_suffix(b"\n")
        .unwrap_or(bytes)
        .split(|byte| *byte == b'\n')
        .map(|line| non_blank_lines(line).is_empty())
        .collect();
    lines
        .windows(2)
        .filter(|pair| pair.iter().all(|blank| *blank))
        .count()
}

proptest! {
    /// Law 5, the index: the store's index is a prefix of the result; each source line and each
    /// extra line is in it (a byte order mark and trailing white space ignored); merging twice
    /// equals merging once; no blank line is doubled.
    #[test]
    fn the_index_merge_keeps_the_store_adds_each_line_once_and_is_idempotent(
        store in proptest::option::of(index_texts()),
        sources in prop::collection::vec(index_texts(), 0..4),
        extra in prop::collection::vec(prop::sample::select(vec!["- [k](<k.alz-12345678.md>)".to_owned(), "a".to_owned()]), 0..3),
    ) {
        let refs: Vec<&[u8]> = sources.iter().map(Vec::as_slice).collect();
        let merged = merge_index(store.as_deref(), &refs, &extra);
        if let Some(store) = &store {
            prop_assert!(merged.bytes().starts_with(store));
            prop_assert_eq!(doubled_blank_lines(merged.bytes()), doubled_blank_lines(store));
        }
        let lines = non_blank_lines(merged.bytes());
        for line in sources.iter().flat_map(|source| non_blank_lines(source)).chain(extra.iter().map(|line| line.trim_end().as_bytes().to_vec())) {
            prop_assert!(lines.contains(&line), "{:?}", String::from_utf8_lossy(&line));
        }
        let again = merge_index(Some(merged.bytes()), &refs, &extra);
        prop_assert_eq!(again.bytes(), merged.bytes());
        prop_assert_eq!(again.added(), 0);
    }
}

/// Spec §7.14 "The plan": a blank line is added only as the separator before an added line, and
/// never after a blank one.
#[test]
fn a_blank_line_is_only_a_separator_before_an_added_line() {
    let merged = merge_index(Some(b"a\n"), &[b"a\n\n\nb\n\n".as_slice(), b"b\n\n"], &[]);
    assert_eq!(merged.bytes(), b"a\n\nb\n");
    let ends_blank = merge_index(Some(b"a\n\n"), &[b"a\n\nb\n".as_slice()], &[]);
    assert_eq!(ends_blank.bytes(), b"a\n\nb\n");
    assert_eq!(
        merge_index(Some(b"a\n"), &[b"a\n\n".as_slice()], &[]).bytes(),
        b"a\n"
    );
}

/// A store index with no final line feed still gets the added lines on lines of their own.
#[test]
fn an_index_without_a_final_line_feed_gets_one_before_an_added_line() {
    let merged = merge_index(Some(b"a"), &[b"b".as_slice()], &[]);
    assert_eq!(merged.bytes(), b"a\nb\n");
    assert_eq!(merged.added(), 1);
}

/// Spec §7.14 "The plan": a UTF-8 byte order mark is ignored when index lines are compared, and an
/// added line never carries one into the middle of the index.
#[test]
fn a_byte_order_mark_is_ignored_when_index_lines_are_compared() {
    let bom = "\u{feff}";
    let store = format!("{bom}- [a](a.md)\n");
    let same = merge_index(Some(store.as_bytes()), &[b"- [a](a.md)\n".as_slice()], &[]);
    assert_eq!(same.bytes(), store.as_bytes());
    let source = format!("{bom}- [a](a.md)\n{bom}- [b](b.md)\n");
    let added = merge_index(Some(b"- [a](a.md)\n"), &[source.as_bytes()], &[]);
    assert_eq!(added.bytes(), b"- [a](a.md)\n- [b](b.md)\n");
}

// ---- Law 6: provenance ---------------------------------------------------------------------

/// The shape of a note for the provenance laws: an optional UTF-8 byte order mark, a line ending,
/// and a frontmatter that is absent, closed or left open, then a body.
#[derive(Debug, Clone)]
struct Shape {
    bom: bool,
    eol: &'static str,
    front: Option<(Vec<&'static str>, bool)>,
    body: &'static str,
}

impl Shape {
    fn bom(&self) -> &'static str {
        if self.bom { "\u{feff}" } else { "" }
    }

    fn opening(&self) -> String {
        format!("---{}", self.eol)
    }

    fn fields(&self, fields: &[&str]) -> String {
        fields
            .iter()
            .map(|field| [field, self.eol].concat())
            .collect()
    }

    /// The note, with `extra` lines among the fields of a closed frontmatter.
    fn note(&self, extra: &[&str]) -> String {
        let front = self
            .front
            .as_ref()
            .map_or_else(String::new, |(fields, closed)| {
                let all: Vec<&str> = fields.iter().chain(extra).copied().collect();
                let closing = if *closed {
                    self.opening()
                } else {
                    String::new()
                };
                format!("{}{}{closing}", self.opening(), self.fields(&all))
            });
        format!("{}{front}{}", self.bom(), self.body)
    }

    /// What §7.14 "Provenance" says the copy of the note is, given the two lines to insert (for
    /// the line ending it is given): after the opening line of a closed frontmatter, with the
    /// byte order mark first; otherwise a frontmatter of its own after the mark, then the note.
    fn expected(&self, inserted: impl Fn(&str) -> String) -> String {
        match &self.front {
            Some((fields, true)) => format!(
                "{}{}{}{}{}{}",
                self.bom(),
                self.opening(),
                inserted(self.eol),
                self.fields(fields),
                self.opening(),
                self.body
            ),
            Some((_, false)) | None => format!(
                "{}---\n{}---\n{}",
                self.bom(),
                inserted("\n"),
                self.note(&[]).strip_prefix(self.bom()).unwrap_or_default()
            ),
        }
    }
}

/// Bodies after a closed frontmatter: anything, fences included.
const BODIES_AFTER_CLOSED: [&str; 6] = [
    "",
    "text\n",
    "text\n---\nmore\n",
    "---\nin the body\n---\n",
    "--- not a fence\nx\n",
    "no final newline",
];
/// Bodies of a note with no frontmatter: the first line is not a fence, a later one may be.
const BODIES_WITHOUT_FRONT: [&str; 5] = [
    "",
    "text\n",
    "text\n---\nmore\n",
    "--- not a fence\nx\n",
    "no final newline",
];
/// Bodies of a note whose frontmatter is left open: no fence line at all.
const BODIES_AFTER_OPEN: [&str; 4] = ["", "text\n", "--- not a fence\nx\n", "no final newline"];

fn shapes() -> impl Strategy<Value = Shape> {
    let fields = prop::collection::vec(
        prop::sample::select(vec!["name: x", "k: v", "tags: [a, b]", "description: it's"]),
        0..3,
    );
    (
        any::<bool>(),
        prop::sample::select(vec!["\n", "\r\n"]),
        proptest::option::of((fields, any::<bool>())),
    )
        .prop_flat_map(|(bom, eol, front)| {
            let bodies = match &front {
                Some((_, true)) => BODIES_AFTER_CLOSED.to_vec(),
                Some((_, false)) => BODIES_AFTER_OPEN.to_vec(),
                None => BODIES_WITHOUT_FRONT.to_vec(),
            };
            prop::sample::select(bodies).prop_map(move |body| Shape {
                bom,
                eol,
                front: front.clone(),
                body,
            })
        })
}

proptest! {
    /// Law 6, provenance: the recorded hash of `with_provenance(b)` is the SHA-256 of `b`, the
    /// copy is the note with the two keys inserted as §7.14 says (after the opening line of a
    /// closed frontmatter, else in a frontmatter of its own, a leading byte order mark first, the
    /// line ending of the opening line), and a second pass changes nothing.
    #[test]
    fn provenance_records_the_source_hash_and_keeps_the_rest(shape in shapes(), quote in any::<bool>()) {
        let note = shape.note(&[]);
        let from = folder(if quote { "~/it's/a/" } else { ACCOUNT_A }).join(&name("a.md"));
        let digest = NoteDigest::of(note.as_bytes());
        let inserted = |ending: &str| format!(
            "alz_migrated_from: '{}'{ending}alz_source_sha256: {digest}{ending}",
            from.as_str().replace('\'', "''")
        );
        let out = with_provenance(note.as_bytes(), &from);
        prop_assert_eq!(recorded_hash(&out), Some(digest));
        prop_assert_eq!(String::from_utf8(out.clone()).expect("utf-8"), shape.expected(inserted));
        prop_assert_eq!(with_provenance(&out, &from), out);
    }

    /// Law 6, no doubled key: a note whose closed frontmatter already has `alz_migrated_from` or
    /// an `alz_source_sha256` that is not a hash (with continuation lines) gets each key once,
    /// the new ones, at the top; the other lines and the body are unchanged.
    #[test]
    fn an_existing_key_without_a_valid_hash_is_replaced_and_the_rest_kept(
        mut shape in shapes(),
        stray in prop::collection::vec(
            prop::sample::select(vec![
                "alz_migrated_from: old",
                "alz_migrated_from: >-\n  folded\n  more",
                "alz_source_sha256: nope",
                "alz_source_sha256:\n  continued",
                "alz_source_sha256: ABCDEF",
            ]),
            1..4,
        ),
    ) {
        shape.front = Some((shape.front.map_or_else(Vec::new, |(fields, _)| fields), true));
        let note = shape.note(&stray);
        let from = folder(ACCOUNT_A).join(&name("a.md"));
        let digest = NoteDigest::of(note.as_bytes());
        let inserted = |ending: &str| format!(
            "alz_migrated_from: '{from}'{ending}alz_source_sha256: {digest}{ending}"
        );
        let out = String::from_utf8(with_provenance(note.as_bytes(), &from)).expect("utf-8");
        prop_assert_eq!(&out, &shape.expected(inserted));
        prop_assert_eq!(out.matches("alz_migrated_from:").count(), 1);
        prop_assert_eq!(out.matches("alz_source_sha256:").count(), 1);
    }
}

/// Spec §7.14 "Provenance": a note that already records a valid `alz_source_sha256` is copied
/// unchanged, whatever its other lines.
#[test]
fn a_note_that_records_a_valid_hash_is_unchanged_in_every_shape() {
    let recorded = NoteDigest::of(b"origin");
    for eol in ["\n", "\r\n"] {
        for bom in ["", "\u{feff}"] {
            let note = format!(
                "{bom}---{eol}name: x{eol}alz_source_sha256: {recorded}{eol}alz_migrated_from: 'x'{eol}---{eol}body"
            );
            let from = folder(ACCOUNT_A).join(&name("a.md"));
            assert_eq!(with_provenance(note.as_bytes(), &from), note.as_bytes());
        }
    }
}

// ---- Law 7: the key ------------------------------------------------------------------------

/// The components of a root path: any characters but `/` and NUL, and never `.` or `..`.
fn root_components() -> impl Strategy<Value = Vec<String>> {
    prop::collection::vec(
        prop::collection::vec(any::<char>(), 1..8).prop_map(|chars| {
            let component: String = chars
                .into_iter()
                .map(|c| if c == '/' || c == '\0' { 'x' } else { c })
                .collect();
            if component == "." || component == ".." {
                format!("{component}x")
            } else {
                component
            }
        }),
        0..40,
    )
}

proptest! {
    /// Law 7, the key: built from the components of the root joined with `/` (empty parts and a
    /// trailing `/` do not count); only `[A-Za-z0-9-]`; up to 200 characters, the same length as
    /// that path in UTF-16 units; longer refuses.
    #[test]
    fn the_key_has_only_letters_digits_and_dashes_and_the_length_of_the_root(
        components in root_components(),
        doubled in any::<bool>(),
        trailing in prop::sample::select(vec!["", "/", "//"]),
    ) {
        let separator = if doubled { "//" } else { "/" };
        let written = format!("/{}{trailing}", components.join(separator));
        let normal = format!("/{}", components.join("/"));
        let units = normal.encode_utf16().count();
        let absolute = AbsolutePath::try_from(written.as_str()).expect("an absolute path");
        match ProjectKey::of_root(&absolute) {
            Ok(key) => {
                prop_assert!(units <= MAX_KEY_LENGTH);
                prop_assert!(key.as_str().chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
                prop_assert_eq!(key.as_str().len(), units);
                let plain = AbsolutePath::try_from(normal.as_str()).expect("an absolute path");
                prop_assert_eq!(Ok(key), ProjectKey::of_root(&plain));
            }
            Err(KeyProblem::TooLong { length }) => {
                prop_assert!(units > MAX_KEY_LENGTH);
                prop_assert_eq!(length, units);
            }
            Err(problem) => prop_assert!(false, "of_root said {problem:?} for a normal path"),
        }
    }

    /// The key keeps every letter and digit where it was, so two roots share a key only when
    /// they differ in characters that become `-`.
    #[test]
    fn letters_and_digits_stay_where_they_were(root in "(/[A-Za-z0-9_ -]{1,8}){1,5}") {
        let absolute = AbsolutePath::try_from(root.as_str()).expect("an absolute path");
        let key = ProjectKey::of_root(&absolute).expect("a short key");
        for (from, to) in absolute.as_str().chars().zip(key.as_str().chars()) {
            prop_assert_eq!(to, if from.is_ascii_alphanumeric() { from } else { '-' });
        }
    }

    /// A suffixed name is always a note name of at most 255 bytes, and the same for the same input.
    #[test]
    fn a_suffixed_name_is_always_a_note_name(stem in "[a-zé\u{1f600}]{1,60}", seed in any::<u8>()) {
        let original = name(&format!("{stem}.md"));
        let suffixed = original.suffixed(&NoteDigest::of(&[seed]));
        prop_assert_eq!(NoteName::try_from(suffixed.as_str()), Ok(suffixed.clone()));
        prop_assert_eq!(original.suffixed(&NoteDigest::of(&[seed])), suffixed);
    }
}

/// Spec §7.14 "Secrets": a finding is reported by rule and never by its text.
#[test]
fn a_secret_finding_prints_the_rule_and_never_the_text() {
    let finding = SkipReason::SecretFinding(
        Findings::of(&secret::scan(SECRET)).expect("the scan finds the key"),
    );
    let printed = format!("{finding:?} {finding}");
    assert!(printed.contains("AWS access key id"), "{printed}");
    assert!(!printed.contains("AKIA"), "{printed}");
    assert_eq!(Findings::of(&[]), None);
}
