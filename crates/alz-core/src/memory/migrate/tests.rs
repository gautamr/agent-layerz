//! Tests of the migration core from spec §7.14 "Migrating existing memory": the examples of the
//! plan, and the seven laws of TASK-153.9 (nothing lost, no overwrite, idempotence, order
//! independence, the index, provenance, the key) as properties.

use std::collections::BTreeMap;

use proptest::prelude::{Strategy, any, prop, prop_assert, prop_assert_eq, proptest};

use super::{
    Action, FolderRead, IndexChange, MAX_KEY_LENGTH, MigrationPlan, NoteDigest, NoteName,
    PlanDigest, ProjectKey, SkipReason, SourceEntry, SourceNote, SourceRead, StoreFile,
    StoreSnapshot, Subject, TildePath, Unread, keep_both_line, merge_index, plan, recorded_hash,
    with_provenance,
};
use crate::path::AbsolutePath;
use crate::secret::{self, SecretKind};

const SECRET: &str = "token AKIAIOSFODNN7EXAMPLE";

fn name(text: &str) -> NoteName {
    NoteName::try_from(text).expect("a note name")
}

fn folder(text: &str) -> TildePath {
    TildePath::try_from(text).expect("a path from home")
}

fn note(name_text: &str, content: &str) -> SourceEntry {
    SourceEntry::Note(
        SourceNote::new(name(name_text), content.as_bytes().to_vec()).expect("a note"),
    )
}

fn read(folder_text: &str, entries: Vec<SourceEntry>) -> SourceRead {
    SourceRead {
        folder: folder(folder_text),
        read: FolderRead::Entries(entries),
    }
}

const ACCOUNT_A: &str = "~/.claude/projects/-x/memory/";
const ACCOUNT_B: &str = "~/.claude-work/projects/-x/memory/";

/// The store as files on disk: what the plan is applied to in the laws.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Disk {
    files: BTreeMap<NoteName, Vec<u8>>,
    index: Option<Vec<u8>>,
}

impl Disk {
    fn snapshot(&self) -> StoreSnapshot {
        StoreSnapshot::new(
            self.files
                .iter()
                .map(|(name, bytes)| (name.clone(), StoreFile::of(bytes))),
            self.index.clone(),
        )
    }

    /// What the store's writer does with a plan: create each new file, replace the index.
    fn applied(&self, plan: &MigrationPlan) -> Self {
        let files = plan.new_files().fold(self.files.clone(), |mut files, new| {
            files.insert(new.name().clone(), new.bytes().to_vec());
            files
        });
        let index = match plan.index() {
            IndexChange::Unchanged => self.index.clone(),
            IndexChange::Create(merged) | IndexChange::Merge(merged) => {
                Some(merged.bytes().to_vec())
            }
        };
        Self { files, index }
    }
}

fn action_of<'a>(plan: &'a MigrationPlan, from: &str, subject: &str) -> Option<&'a Action> {
    plan.entries()
        .iter()
        .find(|entry| entry.from().as_str() == from && entry.subject().name() == Some(subject))
        .map(super::plan::PlannedEntry::action)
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
    let store = Disk {
        files: BTreeMap::from([(name("held.md"), b"same\n".to_vec())]),
        index: None,
    };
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
    assert!(matches!(
        action_of(&plan, ACCOUNT_A, "new.md"),
        Some(Action::Copy(_))
    ));
    assert_eq!(action_of(&plan, ACCOUNT_B, "new.md"), Some(&Action::Same));
    assert_eq!(plan.new_files().count(), 1);
}

/// Spec §7.14 "The plan": a name clash with different content keeps both; the copy is
/// `<stem>.alz-<h>.md` and the index gets one line for it.
#[test]
fn a_name_clash_keeps_both_under_a_suffixed_name_with_one_index_line() {
    let store = Disk {
        files: BTreeMap::from([(name("a.md"), b"mine\n".to_vec())]),
        index: Some(b"- [a](a.md)\n".to_vec()),
    };
    let plan = plan(
        &[read(ACCOUNT_A, vec![note("a.md", "theirs\n")])],
        &store.snapshot(),
    );
    let suffixed = format!("a.alz-{}.md", NoteDigest::of(b"theirs\n").short());
    assert!(
        matches!(action_of(&plan, ACCOUNT_A, "a.md"), Some(Action::KeepBoth(new)) if new.name().as_str() == suffixed)
    );
    let IndexChange::Merge(merged) = plan.index() else {
        panic!("the index is merged: {:?}", plan.index());
    };
    assert_eq!(
        String::from_utf8_lossy(merged.bytes()),
        format!("- [a](a.md)\n- [a.md (migrated copy)]({suffixed})\n")
    );
    assert_eq!(merged.added(), 1);
}

/// Spec §7.14 "The plan": when the suffixed name already holds the same content it is *same*,
/// and when it holds other content the note is skipped, never overwritten.
#[test]
fn a_suffixed_name_that_holds_the_content_is_same_and_one_that_holds_other_content_is_skipped() {
    let theirs = "theirs\n";
    let suffixed = name("a.md").suffixed(&NoteDigest::of(theirs.as_bytes()));
    let with = |content: &str| Disk {
        files: BTreeMap::from([
            (name("a.md"), b"mine\n".to_vec()),
            (suffixed.clone(), content.as_bytes().to_vec()),
        ]),
        index: None,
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
    let skipped = Action::Skip(SkipReason::SecretFinding(vec![SecretKind::AwsAccessKeyId]));
    assert_eq!(action_of(&plan, ACCOUNT_A, "bad.md"), Some(&skipped));
    assert_eq!(action_of(&plan, ACCOUNT_A, "MEMORY.md"), Some(&skipped));
    assert!(matches!(
        action_of(&plan, ACCOUNT_A, "ok.md"),
        Some(Action::Copy(_))
    ));
    assert_eq!(plan.index(), &IndexChange::Unchanged);
    assert!(!format!("{plan:?}").contains("AKIA"));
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
    let IndexChange::Create(merged) = plan.index() else {
        panic!("the index is created: {:?}", plan.index());
    };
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
    let held = Disk {
        files: BTreeMap::from([(name("a.md"), b"x".to_vec())]),
        index: None,
    };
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
    let store = Disk {
        files: BTreeMap::from([(name("a.md"), edited)]),
        index: None,
    };
    let plan = plan(
        &[read(ACCOUNT_A, vec![note("a.md", "body\n")])],
        &store.snapshot(),
    );
    assert_eq!(action_of(&plan, ACCOUNT_A, "a.md"), Some(&Action::Same));
}

/// The index line of a kept-both note names the original and links the suffixed copy.
#[test]
fn the_keep_both_line_names_the_original_and_links_the_copy() {
    assert_eq!(
        keep_both_line(&name("a.md"), &name("a.alz-ba7816bf.md")),
        "- [a.md (migrated copy)](a.alz-ba7816bf.md)"
    );
}

// ---- Generators -----------------------------------------------------------------------------

fn note_names() -> impl Strategy<Value = &'static str> {
    prop::sample::select(vec!["a.md", "b.md", "c.md", "MEMORY.md"])
}

fn contents() -> impl Strategy<Value = String> {
    let keyed = format!("---\nalz_source_sha256: {}\n---\nq\n", NoteDigest::of(b"x"));
    prop::sample::select(vec![
        String::new(),
        "x".to_owned(),
        "y\n".to_owned(),
        "---\nname: x\n---\nbody\n".to_owned(),
        "---\nname: y\n---\nbody\n".to_owned(),
        "no front\n".to_owned(),
        "- [a](a.md)\n\n- [b](b.md)\n".to_owned(),
        "- [b](b.md)  \n- [c](c.md)".to_owned(),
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
        1 => unread,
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
        let mut seen = std::collections::BTreeSet::new();
        folders
            .into_iter()
            .filter(|(folder, _)| seen.insert(*folder))
            .map(|(folder, entries)| read(folder, entries))
            .collect()
    })
}

fn disks() -> impl Strategy<Value = Disk> {
    (
        prop::collection::btree_map(
            prop::sample::select(vec!["a.md", "b.md", "c.md"]).prop_map(name),
            contents().prop_map(String::into_bytes),
            0..3,
        ),
        proptest::option::of(contents().prop_map(String::into_bytes)),
    )
        .prop_map(|(files, index)| Disk { files, index })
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
    !secret::scan(&String::from_utf8_lossy(note.bytes())).is_empty()
}

fn non_blank_lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    bytes
        .split(|byte| *byte == b'\n')
        .map(|line| line.trim_ascii_end().to_vec())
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
            let digest = NoteDigest::of(note.bytes());
            if has_finding(note) {
                prop_assert!(matches!(
                    action_of(&planned, from.as_str(), note.name().as_str()),
                    Some(Action::Skip(SkipReason::SecretFinding(_)))
                ));
            } else if note.name().is_index() {
                let index = after.index.clone().unwrap_or_default();
                let lines = non_blank_lines(&index);
                for line in non_blank_lines(note.bytes()) {
                    prop_assert!(lines.contains(&line));
                }
            } else {
                let held = after.files.values().any(|bytes| StoreFile::of(bytes).holds(&digest));
                let skipped = matches!(
                    action_of(&planned, from.as_str(), note.name().as_str()),
                    Some(Action::Skip(SkipReason::NameTaken))
                );
                prop_assert!(held || skipped, "{:?} from {from}", note.name());
            }
        }
        for entry in sources.iter().filter_map(|s| match &s.read { FolderRead::Entries(e) => Some((&s.folder, e)), FolderRead::OutsideAccounts => None }) {
            for unread in entry.1.iter().filter(|e| matches!(e, SourceEntry::Unread { .. })) {
                prop_assert!(matches!(
                    action_of(&planned, entry.0.as_str(), unread.name()),
                    Some(Action::Skip(SkipReason::Unread(_)))
                ));
            }
        }
    }

    /// Law 2, no overwrite: every store file is byte-identical after apply, and no file the plan
    /// creates exists before or is created twice.
    #[test]
    fn no_store_file_is_overwritten(sources in sources(), before in disks()) {
        let planned = plan(&sources, &before.snapshot());
        let after = before.applied(&planned);
        for (file, bytes) in &before.files {
            prop_assert_eq!(after.files.get(file), Some(bytes));
        }
        let targets: Vec<&NoteName> = planned.new_files().map(super::NewFile::name).collect();
        prop_assert_eq!(targets.iter().collect::<std::collections::BTreeSet<_>>().len(), targets.len());
        for target in targets {
            prop_assert!(!before.files.contains_key(target), "{target}");
            prop_assert!(!target.is_index());
        }
        if let Some(old) = &before.index {
            prop_assert!(after.index.as_ref().is_some_and(|new| new.starts_with(old)));
        }
    }

    /// Law 3, idempotence: planning against the applied store copies, keeps and merges nothing,
    /// so applying again writes nothing.
    #[test]
    fn a_second_plan_has_nothing_to_migrate(sources in sources(), before in disks()) {
        let after = before.applied(&plan(&sources, &before.snapshot()));
        let again = plan(&sources, &after.snapshot());
        prop_assert_eq!(again.new_files().count(), 0);
        prop_assert_eq!(again.index(), &IndexChange::Unchanged);
        prop_assert!(again.is_nothing_to_migrate());
        prop_assert_eq!(after.applied(&again), after);
    }

    /// Law 4, order independence: the plan, its digest included, does not depend on the order in
    /// which the entries of a folder are listed.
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
            prop::sample::select(vec!["a", "b", "c", "", "  ", "a  ", "- [x](x.md)"]),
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
        .map(|line| line.trim_ascii_end().is_empty())
        .collect();
    lines
        .windows(2)
        .filter(|pair| pair.iter().all(|blank| *blank))
        .count()
}

proptest! {
    /// Law 5, the index: the store's index is a prefix of the result; each source line and each
    /// extra line is in it (trailing white space ignored); merging twice equals merging once; no
    /// blank line is doubled.
    #[test]
    fn the_index_merge_keeps_the_store_adds_each_line_once_and_is_idempotent(
        store in proptest::option::of(index_texts()),
        sources in prop::collection::vec(index_texts(), 0..4),
        extra in prop::collection::vec(prop::sample::select(vec!["- [k](k.alz-12345678.md)".to_owned(), "a".to_owned()]), 0..3),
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

// ---- Law 6: provenance ---------------------------------------------------------------------

proptest! {
    /// Law 6, provenance: the recorded hash of `with_provenance(b)` is the SHA-256 of `b`, the
    /// rest of the note is byte for byte what it was, and a second pass changes nothing.
    #[test]
    fn provenance_records_the_source_hash_and_keeps_the_rest(
        note in "(---\n([a-z]{1,3}: [a-z]{1,3}\n){0,2}---\n)?[a-z \n]{0,12}",
        quote in any::<bool>(),
    ) {
        let from = folder(if quote { "~/it's/a/" } else { ACCOUNT_A }).join(&name("a.md"));
        let out = with_provenance(note.as_bytes(), &from);
        prop_assert_eq!(recorded_hash(&out), Some(NoteDigest::of(note.as_bytes())));
        let out_text = String::from_utf8(out.clone()).expect("utf-8");
        let inserted = format!(
            "alz_migrated_from: '{}'\nalz_source_sha256: {}\n",
            from.as_str().replace('\'', "''"),
            NoteDigest::of(note.as_bytes())
        );
        let in_existing = out_text.replacen(&inserted, "", 1) == note;
        let own = out_text == format!("---\n{inserted}---\n{note}");
        prop_assert!(in_existing ^ own, "{out_text:?}");
        prop_assert_eq!(with_provenance(&out, &from), out);
    }
}

proptest! {
    /// Law 6, no doubled key: a note that already has `alz_migrated_from` gets exactly one, the
    /// new one, at the top of its frontmatter; the other lines and the body are unchanged.
    #[test]
    fn an_existing_migrated_from_key_is_replaced_and_the_rest_kept(
        before in prop::collection::vec("[a-z]{1,3}: [a-z]{1,3}\n", 0..3),
        old in "[a-z]{1,3}",
        after in prop::collection::vec("[a-z]{1,3}: [a-z]{1,3}\n", 0..3),
        body in "[a-z \n]{0,12}",
    ) {
        let others = format!("{}{}", before.concat(), after.concat());
        let note = format!("---\n{}alz_migrated_from: {old}\n{}---\n{body}", before.concat(), after.concat());
        let from = folder(ACCOUNT_A).join(&name("a.md"));
        let out = String::from_utf8(with_provenance(note.as_bytes(), &from)).expect("utf-8");
        let inserted = format!(
            "alz_migrated_from: '{from}'\nalz_source_sha256: {}\n",
            NoteDigest::of(note.as_bytes())
        );
        prop_assert_eq!(&out, &format!("---\n{inserted}{others}---\n{body}"));
        prop_assert_eq!(out.matches("alz_migrated_from").count(), 1);
        prop_assert_eq!(recorded_hash(out.as_bytes()), Some(NoteDigest::of(note.as_bytes())));
    }
}

// ---- Law 7: the key ------------------------------------------------------------------------

proptest! {
    /// Law 7, the key: only `[A-Za-z0-9-]`; up to 200 characters, the same length as the input in
    /// UTF-16 units; longer refuses.
    #[test]
    fn the_key_has_only_letters_digits_and_dashes_and_the_length_of_the_root(
        root in prop::collection::vec(any::<char>(), 0..260).prop_map(|chars| chars.into_iter().filter(|c| *c != '\0').collect::<String>()),
    ) {
        let absolute = AbsolutePath::try_from(format!("/{root}").as_str()).expect("an absolute path");
        let units = absolute.as_str().encode_utf16().count();
        match ProjectKey::of_root(&absolute) {
            Ok(key) => {
                prop_assert!(units <= MAX_KEY_LENGTH);
                prop_assert!(key.as_str().chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
                prop_assert_eq!(key.as_str().len(), units);
            }
            Err(super::KeyProblem::TooLong { length }) => {
                prop_assert!(units > MAX_KEY_LENGTH);
                prop_assert_eq!(length, units);
            }
            Err(super::KeyProblem::NotOneComponent) => prop_assert!(false, "of_root never says this"),
        }
    }

    /// The key keeps every letter and digit where it was, so two roots share a key only when
    /// they differ in characters that become `-`.
    #[test]
    fn letters_and_digits_stay_where_they_were(root in "[A-Za-z0-9./_ -]{1,40}") {
        let absolute = AbsolutePath::try_from(format!("/{root}").as_str()).expect("an absolute path");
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
    let finding = SkipReason::SecretFinding(secret::scan(SECRET));
    let printed = format!("{finding:?} {finding}");
    assert!(printed.contains("AWS access key id"), "{printed}");
    assert!(!printed.contains("AKIA"), "{printed}");
}
