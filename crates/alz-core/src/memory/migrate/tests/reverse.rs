//! Tests of the reverse migration from spec §7.14 "Moving memory back to an account" (decision-52):
//! the plan from the store into one account folder's key folder, the widened *same* rule and the
//! round-trip law: copying a note across and back, with no edit in between, plans nothing.

use std::collections::BTreeMap;

use proptest::prelude::{Strategy, prop, prop_assert, prop_assert_eq, prop_assume, proptest};

use super::{
    ACCOUNT_A, Disk, SECRET, action_of, contents, folder, index_files, name, note, read, utf16,
};
use crate::memory::migrate::{
    Action, FolderRead, IndexChange, IndexRefusal, MigrationPlan, NoteDigest, SkipReason,
    SourceEntry, SourceNote, SourceRead, StoreFile, StoreSnapshot, Target, plan, plan_to,
    unedited_copy_of, with_provenance,
};
use crate::path::AbsolutePath;
use crate::secret::SecretKind;

const STORE: &str = "~/.local/share/agent-layerz/memory/_/x/";

fn real(path: &str) -> AbsolutePath {
    AbsolutePath::try_from(path).expect("an absolute path")
}

fn to_account() -> Target {
    Target::AccountKey(real("/home/p/.claude/projects/-x/memory"))
}

/// The files of a disk as the entries of a source folder: every file, the index included.
fn entries_of(disk: &Disk) -> Vec<SourceEntry> {
    disk.files
        .iter()
        .map(|(file, bytes)| {
            SourceEntry::Note(SourceNote::new(file.clone(), bytes.clone()).expect("a note"))
        })
        .collect()
}

fn from_disk(folder_text: &str, disk: &Disk) -> Vec<SourceRead> {
    vec![read(folder_text, entries_of(disk))]
}

fn disk_of(files: &[(&str, &[u8])]) -> Disk {
    Disk::new(
        files
            .iter()
            .map(|(file, bytes)| (name(file), bytes.to_vec()))
            .collect(),
        None,
    )
}

// ---- Examples -------------------------------------------------------------------------------

/// Spec §7.14 "Moving memory back to an account": a store note the account folder lacks is
/// copied, and its provenance records the store's path written from `~/`.
#[test]
fn a_store_note_is_copied_into_the_account_folder_with_the_store_path_as_provenance() {
    let store = disk_of(&[("a.md", b"body\n")]);
    let planned = plan_to(
        to_account(),
        &from_disk(STORE, &store),
        &StoreSnapshot::default(),
    );
    let Some(Action::Copy(new)) = action_of(&planned, STORE, "a.md") else {
        panic!("expected a copy: {:?}", planned.entries());
    };
    let bytes = String::from_utf8(new.bytes().to_vec()).expect("utf-8");
    assert!(
        bytes.contains(&format!("alz_migrated_from: '{STORE}a.md'\n")),
        "{bytes}"
    );
    assert_eq!(
        unedited_copy_of(new.bytes()),
        Some(NoteDigest::of(b"body\n"))
    );
    assert_eq!(planned.target(), &to_account());
}

/// Spec §7.14 "Moving memory back to an account": the rules are the migration's, so a name clash
/// keeps both, and the account's own note is never overwritten.
#[test]
fn a_name_clash_in_the_account_folder_keeps_both_and_overwrites_nothing() {
    let store = disk_of(&[("a.md", b"store\n")]);
    let account = disk_of(&[("a.md", b"account\n")]);
    let planned = plan_to(to_account(), &from_disk(STORE, &store), &account.snapshot());
    let Some(Action::KeepBoth(new)) = action_of(&planned, STORE, "a.md") else {
        panic!("expected keep both: {:?}", planned.entries());
    };
    assert_eq!(
        new.name(),
        &name("a.md").suffixed(&NoteDigest::of(b"store\n"))
    );
    assert!(planned.index().write().is_some(), "the keep-both line");
    assert_eq!(account.applied(&planned).overwrites, 0);
}

/// Spec §7.14 "The plan": a note and the same note plus only alz's provenance keys count as one,
/// whichever side holds which: the copy that adds only provenance is *same* as the original, and
/// the original is *same* as the copy.
#[test]
fn a_note_and_its_unedited_copy_are_the_same_note_in_both_directions() {
    let original = b"---\nname: x\n---\nbody\n".as_slice();
    let copy = with_provenance(original, &folder(STORE).join(&name("a.md")));
    for (source, held) in [(copy.as_slice(), original), (original, copy.as_slice())] {
        let source_side = disk_of(&[("a.md", source)]);
        let target_side = disk_of(&[("a.md", held)]);
        for (target, from) in [(Target::Store, ACCOUNT_A), (to_account(), STORE)] {
            let planned = plan_to(
                target,
                &from_disk(from, &source_side),
                &target_side.snapshot(),
            );
            assert_eq!(
                action_of(&planned, from, "a.md"),
                Some(&Action::Same),
                "{source:?} against {held:?}"
            );
            assert!(planned.is_nothing_to_migrate());
        }
    }
}

/// Spec §7.14 "The plan": a note edited since it was copied is never the same as its original:
/// it is kept both ways, so the edit is neither lost nor overwritten, whichever side was edited.
#[test]
fn a_note_edited_since_it_was_copied_is_kept_both_ways() {
    let original = b"body\n".as_slice();
    let copy = with_provenance(original, &folder(STORE).join(&name("a.md")));
    let edited_copy = [copy.as_slice(), b"edit\n"].concat();
    let edited_original = b"body\nedit\n".as_slice();

    // The edit is in the source: the target holds the note it was copied from.
    for (target, from) in [(Target::Store, ACCOUNT_A), (to_account(), STORE)] {
        let planned = plan_to(
            target,
            &from_disk(from, &disk_of(&[("a.md", &edited_copy)])),
            &disk_of(&[("a.md", original)]).snapshot(),
        );
        assert!(
            matches!(action_of(&planned, from, "a.md"), Some(Action::KeepBoth(_))),
            "{:?}",
            planned.entries()
        );
    }
    // The edit is in the target: the plan keeps what the target has and adds nothing.
    for (target, from) in [(Target::Store, ACCOUNT_A), (to_account(), STORE)] {
        let planned = plan_to(
            target,
            &from_disk(from, &disk_of(&[("a.md", original)])),
            &disk_of(&[("a.md", &edited_copy)]).snapshot(),
        );
        assert_eq!(action_of(&planned, from, "a.md"), Some(&Action::Same));
    }
    // The original was edited, then copied again: a different note, kept both.
    let planned = plan_to(
        to_account(),
        &from_disk(STORE, &disk_of(&[("a.md", edited_original)])),
        &disk_of(&[("a.md", original)]).snapshot(),
    );
    assert!(matches!(
        action_of(&planned, STORE, "a.md"),
        Some(Action::KeepBoth(_))
    ));
}

/// The two directions of a plan, with the folder each reads from.
fn directions() -> [(Target, &'static str); 2] {
    [(Target::Store, ACCOUNT_A), (to_account(), STORE)]
}

/// The action for note `a.md` when `source` is read from the folder of the direction and the
/// target holds `held`.
fn action_for(target: Target, from: &str, source: &[u8], held: &[u8]) -> Option<Action> {
    let planned = plan_to(
        target,
        &from_disk(from, &disk_of(&[("a.md", source)])),
        &disk_of(&[("a.md", held)]).snapshot(),
    );
    action_of(&planned, from, "a.md").cloned()
}

/// Spec §7.14 "Round trips": two unedited copies of one note, made from different paths (the
/// store's and an account folder's, or two account folders'), are the same note in both
/// directions: they differ in the provenance path and nothing else. A copy edited since is kept
/// both ways, and an edited target copy keeps the version it has.
#[test]
fn two_copies_of_one_note_from_different_paths_are_the_same_note() {
    let original = b"---\nname: x\n---\nbody\n".as_slice();
    let from_claude = with_provenance(
        original,
        &folder("~/.claude/projects/-x/memory/").join(&name("a.md")),
    );
    let from_work = with_provenance(
        original,
        &folder("~/.claude-work/projects/-x/memory/").join(&name("a.md")),
    );
    assert_ne!(from_claude, from_work);
    for (source, held) in [(&from_claude, &from_work), (&from_work, &from_claude)] {
        for (target, from) in directions() {
            assert_eq!(
                action_for(target, from, source, held),
                Some(Action::Same),
                "{}",
                String::from_utf8_lossy(source)
            );
        }
    }
    // The target's copy was edited since: it keeps what it has and the plan adds nothing.
    let edited_held = [from_work.as_slice(), b"edit\n"].concat();
    for (target, from) in directions() {
        assert_eq!(
            action_for(target, from, &from_claude, &edited_held),
            Some(Action::Same)
        );
    }
    // The source's copy was edited since: it is a different note, so both are kept.
    let edited_source = [from_claude.as_slice(), b"edit\n"].concat();
    for (target, from) in directions() {
        assert!(matches!(
            action_for(target, from, &edited_source, &from_work),
            Some(Action::KeepBoth(_))
        ));
    }
}

/// Spec §7.14 "Round trips": a note that has key lines of its own, which provenance drops, and
/// its copy are the same note in both directions; a copy edited since is kept both ways.
#[test]
fn a_note_with_provenance_keys_of_its_own_and_its_copy_are_the_same_note() {
    let notes = [
        b"---\nalz_migrated_from: 'old'\nname: x\n---\nbody\n".as_slice(),
        b"---\nname: x\nalz_source_sha256: not a hash\n---\nbody\n",
        b"---\nalz_migrated_from: >-\n  old\n  more\nname: x\n---\n",
    ];
    for original in notes {
        let copy = with_provenance(original, &folder(STORE).join(&name("a.md")));
        assert_ne!(copy, original);
        assert_eq!(
            unedited_copy_of(&copy),
            None,
            "it is not original plus keys"
        );
        for (source, held) in [(copy.as_slice(), original), (original, copy.as_slice())] {
            for (target, from) in directions() {
                assert_eq!(
                    action_for(target, from, source, held),
                    Some(Action::Same),
                    "{}",
                    String::from_utf8_lossy(source)
                );
            }
        }
        let edited = [copy.as_slice(), b"edit\n"].concat();
        for (target, from) in directions() {
            assert!(matches!(
                action_for(target, from, &edited, original),
                Some(Action::KeepBoth(_))
            ));
        }
    }
}

/// Spec §7.14 "Dry run, then apply": a plan to the store has the digest it had before the reverse
/// direction existed (the value was taken from the plan of `main` at c60f44d for the same inputs).
#[test]
fn a_plan_to_the_store_has_the_digest_it_always_had() {
    let sources = [read(
        ACCOUNT_A,
        vec![
            note("a.md", "body\n"),
            note("b.md", "other\n"),
            note("MEMORY.md", "- [a](a.md)\n"),
        ],
    )];
    let held = disk_of(&[("b.md", b"mine\n")]);
    assert_eq!(
        plan(&sources, &held.snapshot()).digest().to_string(),
        "86eb80651a09"
    );
}

/// Spec §7.14 "Moving memory back to an account": a finding in the account's `MEMORY.md` leaves
/// it as it is, and the text says so also when no line would have been added.
#[test]
fn the_refusal_text_for_an_index_with_a_secret_does_not_promise_lines_that_were_never_coming() {
    let account = Disk::new(BTreeMap::new(), Some(SECRET.as_bytes().to_vec()));
    let nothing_to_add = plan_to(
        to_account(),
        &from_disk(STORE, &disk_of(&[("a.md", b"body\n")])),
        &account.snapshot(),
    );
    let IndexChange::Refused(why) = nothing_to_add.index() else {
        panic!("expected a refusal: {:?}", nothing_to_add.index());
    };
    let text = why.to_string();
    assert!(
        text.contains("left as it is") && text.contains("AWS access key id"),
        "{text}"
    );
    assert!(!text.contains("AKIA"), "{text}");
    assert!(nothing_to_add.has_secret_findings());
}

/// Spec §7.14 "Dry run, then apply": the digest covers the direction and the real path of the
/// account folder, so a plan for one account never applies to another, nor to the store.
#[test]
fn the_digest_covers_the_direction_and_the_real_path_of_the_target() {
    let sources = from_disk(STORE, &disk_of(&[("a.md", b"body\n")]));
    let empty = StoreSnapshot::default();
    let here = plan_to(
        Target::AccountKey(real("/home/p/.claude/k")),
        &sources,
        &empty,
    );
    let there = plan_to(
        Target::AccountKey(real("/home/p/.claude-work/k")),
        &sources,
        &empty,
    );
    let to_store = plan_to(Target::Store, &sources, &empty);
    assert_ne!(here.digest(), there.digest());
    assert_ne!(here.digest(), to_store.digest());
    assert_ne!(there.digest(), to_store.digest());
    assert_eq!(
        here.digest(),
        plan_to(
            Target::AccountKey(real("/home/p/.claude/k")),
            &sources,
            &empty
        )
        .digest()
    );
    // The plan to the store is what `plan` has always been.
    assert_eq!(to_store, plan(&sources, &empty));
}

/// Spec §7.14 "Moving memory back to an account", "Secrets": the account folder's `MEMORY.md` is
/// scanned, because a backup of it goes into the store. A finding leaves it alone and is
/// reported by rule; the notes are still copied. The store's own index is not scanned.
#[test]
fn an_account_index_with_a_secret_is_not_merged_into_and_is_reported_by_rule() {
    let store = Disk::new(
        BTreeMap::from([(name("a.md"), b"body\n".to_vec())]),
        Some(b"- [a](a.md)\n".to_vec()),
    );
    let account_index = Disk::new(BTreeMap::new(), Some(SECRET.as_bytes().to_vec()));
    let planned = plan_to(
        to_account(),
        &from_disk(STORE, &store),
        &account_index.snapshot(),
    );
    let IndexChange::Refused(IndexRefusal::TargetIndexSecret(findings)) = planned.index() else {
        panic!("expected a refusal: {:?}", planned.index());
    };
    assert_eq!(
        findings.kinds().collect::<Vec<_>>(),
        vec![SecretKind::AwsAccessKeyId]
    );
    assert!(planned.has_secret_findings());
    assert_eq!(planned.new_files().count(), 1, "the note is still copied");
    let printed = format!(
        "{:?} {}",
        planned.index(),
        IndexRefusal::TargetIndexSecret(findings.clone())
    );
    assert!(!printed.contains("AKIA"), "{printed}");

    // The same index as the store's is not scanned: the plan to the store is as it always was.
    let planned = plan(&from_disk(ACCOUNT_A, &store), &account_index.snapshot());
    assert!(!planned.has_secret_findings());
    assert!(matches!(planned.index(), IndexChange::Merge(_)));
    // And the finding is part of what the digest covers.
    let other = Disk::new(
        BTreeMap::new(),
        Some(format!("{SECRET} and ghp_{}", "a".repeat(36)).into_bytes()),
    );
    let again = plan_to(to_account(), &from_disk(STORE, &store), &other.snapshot());
    assert_ne!(
        again.digest(),
        plan_to(
            to_account(),
            &from_disk(STORE, &store),
            &account_index.snapshot()
        )
        .digest()
    );
}

/// Spec §7.14 "Moving memory back to an account": an account `MEMORY.md` that is a link or not a
/// regular file is never replaced: the notes are copied, no line is merged, the plan says why.
#[test]
fn an_index_that_cannot_be_replaced_is_left_alone_and_the_notes_are_still_copied() {
    let store = Disk::new(
        BTreeMap::from([(name("a.md"), b"body\n".to_vec())]),
        Some(b"- [a](a.md)\n".to_vec()),
    );
    let blocked = StoreSnapshot::with_unreplaceable_index(Vec::new(), name("MEMORY.md"))
        .expect("an index name");
    let planned = plan_to(to_account(), &from_disk(STORE, &store), &blocked);
    assert_eq!(
        planned.index(),
        &IndexChange::Refused(IndexRefusal::NotReplaceable)
    );
    assert_eq!(planned.new_files().count(), 1);
    assert!(planned.index().write().is_none());

    // With no line to add there is nothing to refuse.
    let only_notes = from_disk(STORE, &disk_of(&[("a.md", b"body\n")]));
    let planned = plan_to(to_account(), &only_notes, &blocked);
    assert_eq!(planned.index(), &IndexChange::Unchanged);

    // A plain note named like the index cannot be listed beside it.
    assert!(
        StoreSnapshot::with_unreplaceable_index(
            [(name("memory.md"), StoreFile::of(b"x"))],
            name("MEMORY.md")
        )
        .is_err()
    );
    assert!(StoreSnapshot::with_unreplaceable_index(Vec::new(), name("a.md")).is_err());
}

/// Spec §7.14 "Moving memory back to an account": the store's index lines merge into the
/// account's `MEMORY.md`, which keeps its own lines first.
#[test]
fn the_store_index_lines_merge_into_the_account_index() {
    let store = Disk::new(
        BTreeMap::new(),
        Some(b"- [a](a.md)\n- [b](b.md)\n".to_vec()),
    );
    let account = Disk::new(
        BTreeMap::new(),
        Some(b"- [b](b.md)\n- [z](z.md)\n".to_vec()),
    );
    let planned = plan_to(to_account(), &from_disk(STORE, &store), &account.snapshot());
    let write = planned.index().write().expect("a merge");
    assert_eq!(
        write.merged().bytes(),
        b"- [b](b.md)\n- [z](z.md)\n- [a](a.md)\n"
    );
}

// ---- Round trips ----------------------------------------------------------------------------

/// A note that a person wrote, as the generator gives it: no provenance of its own.
fn plain_contents() -> impl Strategy<Value = String> {
    contents()
}

/// One side of a round trip: notes with names that stay distinct on a file system that ignores
/// case, and maybe an index. A real folder holds no two such names, and on one a copy of
/// `A.md` and `a.md` would clash by design.
fn side() -> impl Strategy<Value = Disk> {
    let files = prop::collection::btree_map(
        prop::sample::select(vec!["a.md", "b.md", "c.md", "d.md"]).prop_map(name),
        plain_contents().prop_map(String::into_bytes),
        0..4,
    );
    (files, proptest::option::of(index_files())).prop_map(|(files, index)| Disk::new(files, index))
}

/// What one leg of a round trip does: plan, apply, and keep the plan.
fn leg(target: Target, from: &str, source: &Disk, onto: &Disk) -> (MigrationPlan, Disk) {
    let planned = plan_to(target, &from_disk(from, source), &onto.snapshot());
    let applied = onto.applied(&planned);
    (planned, applied)
}

/// A plan that moves nothing: no new file, no index to write, no entry that is not the same or
/// skipped.
fn plans_nothing(planned: &MigrationPlan) -> bool {
    planned.is_nothing_to_migrate()
        && planned
            .entries()
            .iter()
            .all(|entry| matches!(entry.action(), Action::Same | Action::Skip(_)))
}

proptest! {
    /// The round-trip law, project to account to project: after the store's notes are copied into
    /// an empty account folder, copying the account folder's notes back into the store, with no
    /// edit in between, plans nothing; and the store is what it was.
    #[test]
    fn project_to_account_to_project_plans_nothing_on_the_second_leg(store in side()) {
        let (_, account) = leg(to_account(), STORE, &store, &Disk::default());
        let (back, store_after) = leg(Target::Store, ACCOUNT_A, &account, &store);
        prop_assert!(plans_nothing(&back), "{:?}", back.entries());
        prop_assert_eq!(store_after, store);
    }

    /// The round-trip law, account to project to account: the same in the other direction.
    #[test]
    fn account_to_project_to_account_plans_nothing_on_the_second_leg(account in side()) {
        let (_, store) = leg(Target::Store, ACCOUNT_A, &account, &Disk::default());
        let (back, account_after) = leg(to_account(), STORE, &store, &account);
        prop_assert!(plans_nothing(&back), "{:?}", back.entries());
        prop_assert_eq!(account_after, account);
    }

    /// Law 2 for the reverse plan, no overwrite: whatever the account folder holds, applying the
    /// plan changes no file of it except the index, which only grows, and creates no file under a
    /// name it has.
    #[test]
    fn a_plan_into_an_account_folder_overwrites_nothing(
        store in side(),
        account in super::disks(),
    ) {
        let planned = plan_to(to_account(), &from_disk(STORE, &store), &account.snapshot());
        let after = account.applied(&planned);
        prop_assert_eq!(after.overwrites, 0);
        for (file, bytes) in account.notes() {
            prop_assert_eq!(after.files.get(file), Some(bytes));
        }
        if let Some((held, old)) = account.index() {
            prop_assert_eq!(after.index().map(|(name, _)| name), Some(held));
            prop_assert!(after.index_bytes().is_some_and(|new| new.starts_with(old)));
        }
    }

    /// Law 3 for the reverse plan, idempotence: planning again against the applied account
    /// folder writes nothing.
    #[test]
    fn a_second_plan_into_an_account_folder_has_nothing_to_migrate(
        store in side(),
        account in super::disks(),
    ) {
        let (_, after) = leg(to_account(), STORE, &store, &account);
        let again = plan_to(to_account(), &from_disk(STORE, &store), &after.snapshot());
        prop_assert!(again.is_nothing_to_migrate(), "{:?} {:?}", again.entries(), again.index());
        prop_assert_eq!(after.applied(&again), after);
    }

    /// The widened rule, the law itself: a note and the same note with only alz's provenance
    /// added are one note, in either order and whatever path the provenance records.
    #[test]
    fn a_note_and_the_same_note_with_provenance_are_the_same(
        body in contents(),
        from in prop::sample::select(vec![STORE, ACCOUNT_A, "~/it's/"]),
    ) {
        let original = body.into_bytes();
        let copy = with_provenance(&original, &folder(from).join(&name("a.md")));
        let (plain, copied) = (StoreFile::of(&original), StoreFile::of(&copy));
        prop_assert!(plain.is_same_as(&copied));
        prop_assert!(copied.is_same_as(&plain));
        // Only a note with no key lines of its own is exactly an original plus keys: provenance
        // drops the lines it had, and the stripped rule covers those.
        let keyless = !String::from_utf8_lossy(&original).contains("alz_");
        prop_assert_eq!(unedited_copy_of(&copy).is_some(), copy != original && keyless);
    }

    /// A copy edited since is not the same as its original from the source side: an edit is never
    /// swallowed by a note that merely records where it came from.
    #[test]
    fn an_edited_copy_is_not_the_same_as_its_original_from_the_source_side(
        body in contents(),
        edit in "[a-z]{1,8}",
    ) {
        let original = body.into_bytes();
        let copy = with_provenance(&original, &folder(STORE).join(&name("a.md")));
        // A note that records a hash of its own is returned as it is: it gained no keys.
        prop_assume!(original != copy);
        let edited = [copy.as_slice(), edit.as_bytes()].concat();
        prop_assert!(!StoreFile::of(&original).is_same_as(&StoreFile::of(&edited)));
    }
}

// ---- Boundaries -----------------------------------------------------------------------------

/// An unread entry and an outside folder are reported the same way in both directions.
#[test]
fn unread_entries_are_skipped_with_their_reason_going_to_an_account_folder_too() {
    let sources = vec![
        SourceRead {
            folder: folder(STORE),
            read: FolderRead::Entries(vec![
                SourceEntry::Unread {
                    name: "handoff".to_owned(),
                    why: crate::memory::migrate::Unread::NotARegularFile,
                },
                note("a.md", "body\n"),
            ]),
        },
        SourceRead {
            folder: folder("~/elsewhere/"),
            read: FolderRead::OutsideAccounts,
        },
    ];
    let planned = plan_to(to_account(), &sources, &StoreSnapshot::default());
    assert!(matches!(
        action_of(&planned, STORE, "handoff"),
        Some(Action::Skip(SkipReason::Unread(_)))
    ));
    assert!(matches!(
        action_of(&planned, STORE, "a.md"),
        Some(Action::Copy(_))
    ));
    let utf16_index = utf16("- [a](a.md)\n", [0xFF, 0xFE], u16::to_le_bytes);
    let account = Disk::new(BTreeMap::new(), Some(utf16_index));
    let planned = plan_to(
        to_account(),
        &from_disk(
            STORE,
            &Disk::new(BTreeMap::new(), Some(b"- [b](b.md)\n".to_vec())),
        ),
        &account.snapshot(),
    );
    assert_eq!(
        planned.index(),
        &IndexChange::Refused(IndexRefusal::StoreIndexIsUtf16)
    );
}
