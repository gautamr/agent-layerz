//! The one writer of the project store (spec §7.14 "Dry run, then apply", §9.1 exception,
//! decision-51 (c)): where the store may lie, the lock, the backup, and files created only where
//! none exists. Every run has a fake `HOME` in a scratch folder.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use alz_core::env::EnvVars;
    use alz_core::memory::migrate::{
        FolderRead, NoteName, SourceEntry, SourceNote, SourceRead, TildePath, plan,
    };
    use alz_core::memory::{MemoryId, MemoryStore};
    use alz_core::path::AbsolutePath;
    use alz_io::{
        ApplyFailure, EnvSnapshot, MemoryStoreDir, RepositoryPaths, StoreError, StorePlace,
    };
    use alz_test_support::ScratchDir;

    const STORE: &str = "home/.local/share/agent-layerz/memory/_/shop";

    fn env(home: &Path) -> EnvSnapshot {
        EnvSnapshot::from_vars(
            std::iter::once((OsString::from("HOME"), home.as_os_str().to_owned()))
                .collect::<EnvVars>(),
        )
    }

    fn store() -> MemoryStore {
        MemoryStore::decide(MemoryId::try_from("shop").expect("an id"), &[]).expect("a store")
    }

    fn repository(path: &Path) -> RepositoryPaths {
        let root = AbsolutePath::try_from(path.to_str().expect("text")).expect("absolute");
        RepositoryPaths::new(root.clone(), root)
    }

    fn sources(names: &[&str]) -> Vec<SourceRead> {
        vec![SourceRead {
            folder: TildePath::try_from("~/.claude/projects/-x/memory").expect("a path"),
            read: FolderRead::Entries(
                names
                    .iter()
                    .map(|name| {
                        SourceEntry::Note(
                            SourceNote::new(
                                NoteName::try_from(*name).expect("a name"),
                                format!("{name}\n").into_bytes(),
                            )
                            .expect("a note"),
                        )
                    })
                    .collect(),
            ),
        }]
    }

    fn scratch() -> ScratchDir {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home").expect("made");
        scratch.make_dirs("repo").expect("made");
        scratch
    }

    /// Spec §7.14: a file that exists when the writer gets to it is never overwritten. The run
    /// stops, reports what it wrote and leaves the ledger, which lists every file it meant to add.
    #[test]
    fn a_file_that_appeared_after_the_plan_is_not_overwritten_and_the_run_stops() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        let dir = MemoryStoreDir::locate(
            &env(&real.join("home")),
            &store(),
            repository(&real.join("repo")),
        )
        .expect("a place");
        let writer = dir.open_for_write().expect("a writer");
        let current = writer.read().expect("read");
        let planned = plan(&sources(&["a.md", "b.md", "c.md"]), current.snapshot());
        scratch
            .write(format!("{STORE}/b.md"), "appeared\n")
            .expect("written");
        let error = writer.apply(&planned, &current).expect_err("a clash");
        assert!(matches!(&error.failure, ApplyFailure::Clash(name) if name.as_str() == "b.md"));
        assert_eq!(
            error
                .written
                .iter()
                .map(NoteName::as_str)
                .collect::<Vec<_>>(),
            ["a.md"]
        );
        assert_eq!(
            scratch.read_text(format!("{STORE}/b.md")).expect("read"),
            "appeared\n"
        );
        assert!(scratch.exists(format!("{STORE}/a.md")));
        assert!(!scratch.exists(format!("{STORE}/c.md")));
        let ledger = scratch
            .read_text(format!("{STORE}/{}/ledger.txt", error.backup))
            .expect("the ledger");
        assert_eq!(ledger.lines().count(), 3, "{ledger}");
        drop(writer);
        assert!(!scratch.exists(format!("{STORE}/.alz/lock")));
    }

    /// Spec §7.14 (N1): an index that changed after it was read, say a Claude session saved it, is
    /// not replaced; the notes written so far stay and no temporary file is left.
    #[test]
    fn an_index_that_changed_since_it_was_read_is_not_replaced() {
        for existing in [true, false] {
            let scratch = scratch();
            let real = scratch.real_path().expect("a real path");
            if existing {
                scratch.make_dirs(STORE).expect("made");
                scratch
                    .write(format!("{STORE}/MEMORY.md"), "mine\n")
                    .expect("written");
            }
            let dir = MemoryStoreDir::locate(
                &env(&real.join("home")),
                &store(),
                repository(&real.join("repo")),
            )
            .expect("a place");
            let writer = dir.open_for_write().expect("a writer");
            let current = writer.read().expect("read");
            let planned = plan(&sources(&["a.md", "MEMORY.md"]), current.snapshot());
            scratch
                .write(format!("{STORE}/MEMORY.md"), "saved by a session\n")
                .expect("written");
            let error = writer.apply(&planned, &current).expect_err("a change");
            assert!(
                matches!(error.failure, ApplyFailure::IndexChanged),
                "{existing}"
            );
            assert_eq!(
                scratch
                    .read_text(format!("{STORE}/MEMORY.md"))
                    .expect("read"),
                "saved by a session\n"
            );
            assert!(scratch.exists(format!("{STORE}/a.md")));
            let left: Vec<String> = scratch
                .list(STORE)
                .into_iter()
                .filter(|name| name.contains(".tmp"))
                .collect();
            assert!(left.is_empty(), "{left:?}");
        }
    }

    /// Spec §7.14: a lock file that exists means another run: the writer refuses and removes
    /// nothing.
    #[test]
    fn an_existing_lock_file_refuses_the_second_writer_and_stays() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        let dir = MemoryStoreDir::locate(
            &env(&real.join("home")),
            &store(),
            repository(&real.join("repo")),
        )
        .expect("a place");
        let first = dir.open_for_write().expect("a writer");
        let second = dir.open_for_write();
        assert!(matches!(second, Err(StoreError::LockHeld(_))), "{second:?}");
        assert!(scratch.exists(format!("{STORE}/.alz/lock")));
        drop(first);
        assert!(!scratch.exists(format!("{STORE}/.alz/lock")));
    }

    /// Spec §9.1: a store whose real path lies in the repository is refused, and nothing is made.
    #[test]
    fn a_store_inside_the_repository_is_refused_before_anything_is_created() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        let home = real.join("repo/home");
        scratch.make_dirs("repo/home").expect("made");
        let refused = MemoryStoreDir::locate(&env(&home), &store(), repository(&real.join("repo")));
        assert!(
            matches!(
                refused,
                Err(StoreError::Place(StorePlace::InsideRepository))
            ),
            "{refused:?}"
        );
        assert!(!scratch.exists("repo/home/.local"));
    }

    /// Spec §9.1: a store inside a git work tree is refused.
    #[test]
    fn a_store_inside_a_git_work_tree_is_refused() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        scratch.make_dirs("home/.git").expect("made");
        let refused = MemoryStoreDir::locate(
            &env(&real.join("home")),
            &store(),
            repository(&real.join("repo")),
        );
        assert!(
            matches!(
                refused,
                Err(StoreError::Place(StorePlace::InsideWorkTree(_)))
            ),
            "{refused:?}"
        );
    }

    /// Spec §7.14 "The plan": a store that has two files named like the index is refused, because
    /// the index could not be told from the other.
    #[test]
    fn a_store_with_two_index_names_is_refused() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        scratch.make_dirs(STORE).expect("made");
        scratch
            .write(format!("{STORE}/MEMORY.md"), "a\n")
            .expect("written");
        scratch
            .write(format!("{STORE}/memory.md"), "b\n")
            .expect("written");
        let dir = MemoryStoreDir::locate(
            &env(&real.join("home")),
            &store(),
            repository(&real.join("repo")),
        )
        .expect("a place");
        let both_names = scratch.list(STORE).len() == 2;
        // A case-insensitive file system holds one file under both names: nothing to refuse.
        assert_eq!(dir.read().is_err(), both_names);
    }
}
