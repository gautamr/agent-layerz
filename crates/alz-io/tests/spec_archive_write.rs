//! The write protocol of `alz spec archive` (spec §9.6 "Archive", "a run that writes"; decision-60):
//! the lock on `specs/`, the checks before the first write, the write in path order with the
//! re-check before each rename, the folder move last, and the undo of a failed write. Every run is
//! in a scratch folder with a fake `HOME`; the plan is the real one, made by `alz-core` from the
//! store the locked handle reads, and nothing is mocked but the history, which an add-only change
//! never asks.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::io;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    use std::path::{Path, PathBuf};

    use alz_core::UtcDay;
    use alz_core::env::EnvVars;
    use alz_core::path::AbsolutePath;
    use alz_core::spec::{
        ArchivePlan, AtCommit, CommitId, History, HistoryFailure, KebabName, LivingFile, archive,
    };
    use alz_io::{ArchiveError, EnvSnapshot, RepoRoot, Undone, Unremoved, WriteStep};
    use alz_test_support::{Entry, ScratchDir, TreeFile, copy_tree, read_tree, snapshot};

    /// A history that no add-only change asks.
    struct NoHistory;

    impl History for NoHistory {
        fn file_at(
            &mut self,
            _commit: &CommitId,
            _file: &LivingFile,
        ) -> Result<AtCommit, HistoryFailure> {
            Err(HistoryFailure::GitMissing)
        }
    }

    const ORDERS: &str = "specs/orders/spec.md";
    const ARCHITECTURE: &str = "specs/orders/architecture.md";
    const RETURNS: &str = "specs/returns/spec.md";

    struct World {
        scratch: ScratchDir,
        base: PathBuf,
        repository: RepoRoot,
    }

    fn day() -> UtcDay {
        UtcDay::from_unix_seconds(1_800_000_000).expect("a day")
    }

    fn change() -> KebabName {
        KebabName::try_from("refunds").expect("a change id")
    }

    const RETURN_BLOCK: &str = "\n### REQ-RET-001 Return window\nWhen a return is requested, the system shall accept it within 30 days.\n\nScenario: Accept a return\n  Given a delivered order\n  When a return is requested\n  Then it is accepted\n";

    impl World {
        /// The clean fixture store, as `repo`, with a fake home.
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let base = scratch.real_path().expect("a real path");
            scratch.make_dirs("home").expect("made");
            scratch.make_dirs("outside").expect("made");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec-lint/clean");
            copy_tree(&fixture, &base.join("repo")).expect("the fixture is copied");
            let repository = Self::open(&base);
            Self {
                scratch,
                base,
                repository,
            }
        }

        fn open(base: &Path) -> RepoRoot {
            let env = EnvSnapshot::from_vars(
                std::iter::once((OsString::from("HOME"), base.join("home").into_os_string()))
                    .collect::<EnvVars>(),
            );
            let at = AbsolutePath::try_from(base.join("repo").to_str().expect("text"))
                .expect("absolute");
            RepoRoot::at(&env, &at).expect("the repository opens")
        }

        /// The change also adds a requirement to a context that has no spec yet, so that a file
        /// and its folder are created.
        fn with_a_new_context(&self) {
            self.edit(
                "specs/README.md",
                "Open questions",
                "| returns | RET | returns/spec.md | domain-expert |\n\nOpen questions",
            );
            self.edit(
                "specs/README.md",
                "| payments | PAY | payments/spec.md | domain-expert |\n\n| returns",
                "| payments | PAY | payments/spec.md | domain-expert |\n| returns",
            );
            self.edit(
                "specs/changes/refunds/proposal.md",
                "Contexts: ORD.",
                "Contexts: ORD, RET.",
            );
            self.edit(
                "specs/changes/refunds/design.md",
                "Addresses: REQ-ORD-002\n",
                "Addresses: REQ-ORD-002, REQ-RET-001\n",
            );
            self.scratch.make_dirs("repo/specs/returns").expect("made");
            let deltas = self.text("specs/changes/refunds/deltas.md");
            self.put(
                "specs/changes/refunds/deltas.md",
                &format!("{deltas}{RETURN_BLOCK}"),
            );
        }

        fn put(&self, path: &str, text: &str) {
            self.scratch
                .write(format!("repo/{path}"), text)
                .expect("written");
        }

        fn text(&self, path: &str) -> String {
            self.scratch
                .read_text(format!("repo/{path}"))
                .expect("read")
        }

        fn edit(&self, path: &str, from: &str, to: &str) {
            let text = self.text(path);
            assert!(text.contains(from), "{path} holds {from:?}");
            self.put(path, &text.replace(from, to));
        }

        fn exists(&self, path: &str) -> bool {
            self.scratch.exists(format!("repo/{path}"))
        }

        fn tree(&self) -> (BTreeMap<String, TreeFile>, BTreeMap<String, Entry>) {
            let root = self.base.join("repo");
            (
                read_tree(&root).expect("a tree"),
                snapshot(&root).expect("a snapshot"),
            )
        }

        fn plan(&self) -> ArchivePlan {
            let specs = self
                .repository
                .open_specs()
                .expect("opens")
                .expect("specs exists");
            archive(&mut specs.reader(), &mut NoHistory, &change(), day()).expect("a plan")
        }
    }

    fn name_of(plan: &ArchivePlan) -> String {
        plan.target().as_str().to_owned()
    }

    fn lock_and_prepare<'a>(
        specs: &'a alz_io::LockedSpecs<'_>,
        plan: &'a ArchivePlan,
    ) -> Result<alz_io::Prepared<'a>, ArchiveError> {
        specs.prepare(plan)
    }

    fn locked(world: &World) -> alz_io::LockedSpecs<'_> {
        world
            .repository
            .open_specs()
            .expect("opens")
            .expect("specs exists")
            .lock()
            .expect("locked")
    }

    /// Spec §9.6 "Archive": the files are rewritten in path order, the change's folder moves to
    /// `specs/archive/<day>-<id>/` last, and what was written is what the plan says.
    #[test]
    fn a_plan_is_written_and_the_change_folder_moves_last() {
        let world = World::new();
        world.with_a_new_context();
        let plan = world.plan();
        let specs = locked(&world);
        let prepared = lock_and_prepare(&specs, &plan).expect("checked");
        prepared.write().expect("written");
        for file in plan.files() {
            assert_eq!(
                world.text(&file.file().path_text()),
                file.after(),
                "{}",
                file.file()
            );
        }
        assert!(!world.exists("specs/changes/refunds"));
        assert!(world.exists(&format!("specs/archive/{}/deltas.md", name_of(&plan))));
        assert!(world.exists(RETURNS));
        // A created file is 0644 less the umask: never more.
        let mode = world
            .scratch
            .mode(format!("repo/{RETURNS}"))
            .expect("a mode")
            & 0o777;
        assert_eq!(mode & !0o644, 0, "{mode:o}");
        assert_eq!(mode & 0o600, 0o600, "{mode:o}");
    }

    /// Spec §9.6 "Archive": a rewritten file keeps its permission bits, so a private file stays
    /// private.
    #[test]
    fn a_rewritten_file_keeps_its_permission_bits() {
        let world = World::new();
        world
            .scratch
            .set_mode(format!("repo/{ORDERS}"), 0o600)
            .expect("mode");
        world
            .scratch
            .set_mode(format!("repo/{ARCHITECTURE}"), 0o664)
            .expect("mode");
        let plan = world.plan();
        let specs = locked(&world);
        lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write()
            .expect("written");
        let mode =
            |path: &str| world.scratch.mode(format!("repo/{path}")).expect("a mode") & 0o7777;
        assert_eq!(mode(ORDERS), 0o600);
        assert_eq!(mode(ARCHITECTURE), 0o664);
    }

    /// Spec §9.6 "Archive" (R1): a file of a group the user is in other than the effective one keeps
    /// that group and its mode, because the new file is given the old one's group.
    #[test]
    fn a_rewritten_file_keeps_a_supplementary_group_and_its_mode() {
        let world = World::new();
        let effective = id_output("-g");
        let supplementary = id_output("-G")
            .split_whitespace()
            .filter_map(|group| group.parse::<u32>().ok())
            .find(|group| Some(*group) != effective.trim().parse::<u32>().ok());
        let Some(group) = supplementary else {
            skipped("the user is in no group other than the effective one");
            return;
        };
        let path = world.base.join("repo").join(ORDERS);
        if std::os::unix::fs::chown(&path, None, Some(group)).is_err() {
            skipped(&format!("the user may not give a file the group {group}"));
            return;
        }
        world
            .scratch
            .set_mode(format!("repo/{ORDERS}"), 0o640)
            .expect("mode");
        let plan = world.plan();
        let specs = locked(&world);
        lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write()
            .expect("written");
        let metadata = std::fs::metadata(&path).expect("metadata");
        assert_eq!(metadata.gid(), group);
        assert_eq!(metadata.permissions().mode() & 0o7777, 0o640);
    }

    /// A test that cannot run here is skipped on a machine of a person and fails in CI, where the
    /// environment is the one that the law is proved in.
    fn skipped(reason: &str) {
        assert!(
            EnvSnapshot::capture().vars().get("CI").is_none(),
            "this test must run in CI, and cannot: {reason}"
        );
        eprintln!("skipped: {reason}");
    }

    /// What `id <flag>` prints, given ten seconds to finish, after which it is ended and the test
    /// fails, so that a process that blocks does not hang the run.
    fn id_output(flag: &str) -> String {
        let mut child = std::process::Command::new("id")
            .arg(flag)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .expect("id starts");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while child.try_wait().expect("id is polled").is_none() {
            if std::time::Instant::now() >= deadline {
                child.kill().expect("id is ended");
                panic!("id did not finish within ten seconds");
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let output = child.wait_with_output().expect("id output");
        String::from_utf8_lossy(&output.stdout).into_owned()
    }

    /// Spec §9.6 "Archive": a check that fails writes nothing. A file changed since it was read,
    /// a file of a second hard link and a change file that changed each leave the whole tree
    /// as it was.
    #[test]
    fn a_failed_check_writes_nothing() {
        // A file edited after the plan was made.
        let world = World::new();
        let plan = world.plan();
        world.edit(ORDERS, "receipt", "invoice");
        let before = world.tree();
        let specs = locked(&world);
        let refused = lock_and_prepare(&specs, &plan).expect_err("refused");
        assert!(
            matches!(&refused, ArchiveError::Changed { path } if path == ORDERS),
            "{refused:?}"
        );
        assert_eq!(world.tree(), before);
        drop(specs);

        // A second hard link to a file the plan rewrites.
        let world = World::new();
        let plan = world.plan();
        std::fs::hard_link(
            world.base.join("repo").join(ORDERS),
            world.base.join("outside/other-name"),
        )
        .expect("linked");
        let before = world.tree();
        let specs = locked(&world);
        let refused = lock_and_prepare(&specs, &plan).expect_err("refused");
        assert!(
            matches!(&refused, ArchiveError::Linked { path } if path == ORDERS),
            "{refused:?}"
        );
        assert_eq!(world.tree(), before);
        drop(specs);

        // A file of the change's folder that changed.
        let world = World::new();
        let plan = world.plan();
        world.edit("specs/changes/refunds/proposal.md", "Why", "Because");
        let before = world.tree();
        let specs = locked(&world);
        let refused = lock_and_prepare(&specs, &plan).expect_err("refused");
        assert!(
            matches!(&refused, ArchiveError::Changed { path } if path == "specs/changes/refunds/proposal.md"),
            "{refused:?}"
        );
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive": a file that is created is created where nothing is, and the archive
    /// folder is not there yet; either appearing after the plan refuses the run.
    #[test]
    fn a_file_or_an_archive_folder_that_appeared_after_the_plan_refuses() {
        let world = World::new();
        world.with_a_new_context();
        let plan = world.plan();
        world.put(RETURNS, "someone wrote this\n");
        let before = world.tree();
        let specs = locked(&world);
        assert!(matches!(
            lock_and_prepare(&specs, &plan),
            Err(ArchiveError::Changed { path }) if path == RETURNS
        ));
        assert_eq!(world.tree(), before);
        drop(specs);

        let world = World::new();
        let plan = world.plan();
        world
            .scratch
            .make_dirs(format!("repo/specs/archive/{}", name_of(&plan)))
            .expect("made");
        let before = world.tree();
        let specs = locked(&world);
        assert!(matches!(
            lock_and_prepare(&specs, &plan),
            Err(ArchiveError::Changed { .. })
        ));
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.4 "Links", §9.6 "Archive": nothing is written through a link. A link at
    /// `specs/archive` and a link in place of a context folder are refused, and the folder the
    /// link names is not touched.
    #[test]
    fn nothing_is_written_through_a_link() {
        let world = World::new();
        let plan = world.plan();
        world
            .scratch
            .make_link("repo/specs/archive", "../../outside")
            .expect("linked");
        let specs = locked(&world);
        assert!(lock_and_prepare(&specs, &plan).is_err());
        assert_eq!(world.scratch.list("outside").len(), 0);
        drop(specs);

        let world = World::new();
        let plan = world.plan();
        world
            .scratch
            .rename("repo/specs/orders", "outside/orders")
            .expect("moved");
        world
            .scratch
            .make_link("repo/specs/orders", "../../outside/orders")
            .expect("linked");
        let outside = world.base.join("outside/orders/spec.md");
        let kept = std::fs::read(&outside).expect("read");
        let specs = locked(&world);
        assert!(matches!(
            lock_and_prepare(&specs, &plan),
            Err(ArchiveError::Changed { .. })
        ));
        assert_eq!(std::fs::read(&outside).expect("read"), kept);
    }

    /// Spec §9.6 "Archive": every folder is opened from the locked handle of `specs/`, so a
    /// `specs` that is swapped for a link after the lock is not followed: the writes go where the
    /// lock is, and the folder the link names is not touched.
    #[test]
    fn a_specs_folder_swapped_after_the_lock_is_not_followed() {
        let world = World::new();
        let plan = world.plan();
        let specs = locked(&world);
        world
            .scratch
            .rename("repo/specs", "outside/specs-moved")
            .expect("moved");
        world
            .scratch
            .make_dirs("outside/decoy/orders")
            .expect("made");
        world
            .scratch
            .make_link("repo/specs", "../outside/decoy")
            .expect("linked");
        lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write()
            .expect("written");
        assert_eq!(world.scratch.list("outside/decoy/orders").len(), 0);
        let moved = world
            .scratch
            .read_text("outside/specs-moved/orders/spec.md")
            .expect("read");
        assert!(moved.contains("REQ-ORD-002"));
    }

    /// Spec §9.6 "Archive": a second run on the same store is refused while the first holds the
    /// lock, a dry run is not, and the lock ends when the holder does.
    #[test]
    fn a_second_run_is_refused_while_the_lock_is_held_and_a_dry_run_is_not() {
        let world = World::new();
        let plan = world.plan();
        let first = locked(&world);
        let second = world
            .repository
            .open_specs()
            .expect("opens")
            .expect("specs exists");
        // A dry run makes the checks and takes no lock.
        second
            .check(&plan)
            .expect("a dry run checks beside the lock");
        let refused = second.lock().expect_err("busy");
        assert!(matches!(refused, ArchiveError::Busy), "{refused:?}");
        assert_eq!(refused.path(), "specs/");
        assert_eq!(refused.to_string(), "another alz spec archive is running");
        drop(first);
        // A child that another test starts in this process holds a copy of the descriptor between
        // its fork and its exec, so the lock is taken again within a short patience.
        let patience = std::time::Instant::now();
        loop {
            let again = world
                .repository
                .open_specs()
                .expect("opens")
                .expect("specs exists")
                .lock();
            match again {
                Ok(_) => break,
                Err(ArchiveError::Busy)
                    if patience.elapsed() < std::time::Duration::from_secs(10) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(other) => panic!("not free again: {other:?}"),
            }
        }
    }

    /// Spec §9.6 "Archive": a lock that cannot be taken for another reason is `cannot lock
    /// specs/`, and a missing `specs/` takes no lock.
    #[test]
    fn a_specs_link_cannot_be_locked_and_a_missing_specs_takes_no_lock() {
        let world = World::new();
        world
            .scratch
            .rename("repo/specs", "outside/specs")
            .expect("moved");
        world
            .scratch
            .make_link("repo/specs", "../outside/specs")
            .expect("linked");
        let error = world
            .repository
            .open_specs()
            .expect_err("a link is refused");
        assert!(matches!(error, ArchiveError::Open(_)), "{error:?}");
        assert!(
            error.to_string().starts_with("cannot open specs/: "),
            "{error}"
        );
        // A run that writes opens it only to lock it, and says so.
        let locking = error.while_locking();
        assert!(matches!(locking, ArchiveError::Lock(_)), "{locking:?}");
        assert!(
            locking.to_string().starts_with("cannot lock specs/: "),
            "{locking}"
        );
        world.scratch.remove_file("repo/specs").expect("removed");
        assert!(world.repository.open_specs().expect("opens").is_none());
    }

    /// A fault that fails the write once `path` is in place, and changes nothing else.
    fn fail_after(path: &str) -> impl FnMut(WriteStep<'_>) -> io::Result<()> + use<'_> {
        move |step| match step {
            WriteStep::AfterFile { path: written } if written == path => {
                Err(io::Error::other("an injected fault"))
            }
            WriteStep::AfterFile { .. }
            | WriteStep::BeforeRename { .. }
            | WriteStep::BeforeMove
            | WriteStep::BeforeUndo { .. }
            | WriteStep::AfterLink { .. } => Ok(()),
        }
    }

    /// Spec §9.6 "Archive": a write that fails is undone: every rewritten file is back to its
    /// bytes, mode and group, every created file is gone, and the change is still open.
    #[test]
    fn a_failed_write_is_undone_and_the_change_stays_open() {
        let world = World::new();
        world.with_a_new_context();
        world
            .scratch
            .set_mode(format!("repo/{ORDERS}"), 0o640)
            .expect("mode");
        let plan = world.plan();
        let before = world.tree();
        let specs = locked(&world);
        // The files are written in path order: the architecture, the orders spec, then returns.
        let paths: Vec<String> = plan
            .files()
            .iter()
            .map(|file| file.file().path_text())
            .collect();
        assert_eq!(paths, [ARCHITECTURE, ORDERS, RETURNS]);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut fail_after(RETURNS))
            .expect_err("a fault");
        assert!(
            matches!(&failure.error, ArchiveError::Write { path, .. } if path == RETURNS),
            "{:?}",
            failure.error
        );
        assert_eq!(
            failure.undone,
            [
                Undone::Restored {
                    path: ARCHITECTURE.to_owned()
                },
                Undone::Restored {
                    path: ORDERS.to_owned()
                },
                Undone::Removed {
                    path: RETURNS.to_owned()
                }
            ]
        );
        assert_eq!(failure.left, []);
        assert_eq!(world.tree(), before, "the whole tree is as it was");
        assert!(world.exists("specs/changes/refunds/deltas.md"));
    }

    /// Spec §9.6 "Archive": a fault right after the first file puts back that one file, and the
    /// archive folder the run made is removed.
    #[test]
    fn a_fault_after_the_first_file_restores_that_file_and_removes_the_archive_folder() {
        let world = World::new();
        let plan = world.plan();
        let before = world.tree();
        let specs = locked(&world);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut fail_after(ARCHITECTURE))
            .expect_err("a fault");
        assert_eq!(
            failure.undone,
            [Undone::Restored {
                path: ARCHITECTURE.to_owned()
            }]
        );
        assert_eq!(world.tree(), before);
        assert!(!world.exists("specs/archive"));
    }

    /// Spec §9.6 "Archive": a context folder that is gone since the checks is made, and a failed
    /// write removes it again with the file it made in it.
    #[test]
    fn a_context_folder_that_is_gone_is_made_and_a_failed_write_removes_it_again() {
        let world = World::new();
        world.with_a_new_context();
        let plan = world.plan();
        world
            .scratch
            .remove_tree("repo/specs/returns")
            .expect("removed");
        let before = world.tree();
        let specs = locked(&world);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut fail_after(RETURNS))
            .expect_err("a fault");
        assert_eq!(failure.left, []);
        assert_eq!(world.tree(), before, "no context folder is left behind");
        assert!(!world.exists("specs/returns"));
        // Without a fault the folder is made and holds the file.
        lock_and_prepare(&specs, &plan)
            .expect("checked again")
            .write()
            .expect("written");
        assert!(world.text(RETURNS).contains("REQ-RET-001"));
    }

    /// Spec §9.6 "Archive": a fault after only `specs/archive/` was made removes it, and a file that
    /// is changed between its check and its rename is refused by the check just before the rename,
    /// which undoes what was written.
    #[test]
    fn the_archive_folder_it_created_is_removed_and_a_change_before_the_rename_is_refused() {
        let world = World::new();
        let plan = world.plan();
        let before = world.tree();
        let specs = locked(&world);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::BeforeRename { .. } => Err(io::Error::other("an injected fault")),
                WriteStep::AfterFile { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("a fault");
        assert_eq!(failure.undone, []);
        assert_eq!(failure.left, []);
        assert_eq!(world.tree(), before);
        assert!(!world.exists("specs/archive"));

        // The second file is edited after the first was written, before its own rename.
        let edit = world.base.join("repo").join(ORDERS);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::BeforeRename { path } if path == ORDERS => {
                    std::fs::write(&edit, "edited\n")
                }
                WriteStep::BeforeRename { .. }
                | WriteStep::AfterFile { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("the re-check refuses");
        assert!(
            matches!(&failure.error, ArchiveError::Changed { path } if path == ORDERS),
            "{:?}",
            failure.error
        );
        // The first file is restored; the edited file is left as it was edited; no temporary file
        // is left in the folder.
        assert_eq!(world.text(ORDERS), "edited\n");
        assert!(!world.text(ARCHITECTURE).contains("ARC-ORD-002"));
        assert!(!world.exists("specs/archive"));
        assert!(failure.undone.iter().all(Undone::is_undone));
        assert_eq!(
            world
                .scratch
                .list("repo/specs/orders")
                .iter()
                .filter(|name| name.starts_with(".alz-"))
                .count(),
            0
        );
    }

    /// Spec §9.6 "Archive": a written file that was edited before the undo reaches it is left as it
    /// is, and reported as not restored.
    #[test]
    fn a_file_edited_since_it_was_written_is_left_alone_by_the_undo() {
        let world = World::new();
        let plan = world.plan();
        let specs = locked(&world);
        let first = world.base.join("repo").join(ARCHITECTURE);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::AfterFile { path } if path == ORDERS => {
                    std::fs::write(&first, "someone else's edit\n")?;
                    Err(io::Error::other("an injected fault"))
                }
                WriteStep::AfterFile { .. }
                | WriteStep::BeforeRename { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("a fault");
        assert_eq!(world.text(ARCHITECTURE), "someone else's edit\n");
        assert_eq!(
            failure.undone,
            [
                Undone::NotRestored {
                    path: ARCHITECTURE.to_owned(),
                    cause: "changed since alz spec archive wrote it".to_owned()
                },
                Undone::Restored {
                    path: ORDERS.to_owned()
                }
            ]
        );
        assert!(!world.text(ORDERS).contains("REQ-ORD-002"));
        assert!(world.exists("specs/changes/refunds/deltas.md"));
    }

    /// Spec §9.6 "Archive": the undo checks the file again just before it renames the old bytes
    /// over it, so a file that is edited while the undo stages its temporary file is not
    /// overwritten, and the temporary file is removed.
    #[test]
    fn a_file_edited_while_the_undo_stages_its_rewrite_is_not_overwritten() {
        let world = World::new();
        let plan = world.plan();
        let specs = locked(&world);
        let orders = world.base.join("repo").join(ORDERS);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::AfterFile { path } if path == ORDERS => {
                    Err(io::Error::other("an injected fault"))
                }
                WriteStep::BeforeUndo { path } if path == ORDERS => {
                    std::fs::write(&orders, "edited during the undo\n")
                }
                WriteStep::AfterFile { .. }
                | WriteStep::BeforeRename { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("a fault");
        assert_eq!(world.text(ORDERS), "edited during the undo\n");
        assert!(failure.undone.contains(&Undone::NotRestored {
            path: ORDERS.to_owned(),
            cause: "changed since alz spec archive wrote it".to_owned()
        }));
        assert_eq!(failure.left, []);
        assert_eq!(
            world
                .scratch
                .list("repo/specs/orders")
                .iter()
                .filter(|name| name.starts_with(".alz-"))
                .count(),
            0
        );
    }

    /// Spec §9.6 "Archive": the undo checks the identity of the file and not only its bytes: a file
    /// that was replaced by another file (a new inode) holding the very same bytes is not the one
    /// archive wrote, so it is not overwritten and is reported as changed.
    #[test]
    fn a_written_file_replaced_by_another_file_with_the_same_bytes_is_not_restored() {
        let world = World::new();
        let plan = world.plan();
        let specs = locked(&world);
        let orders = world.base.join("repo").join(ORDERS);
        let sibling = world.base.join("repo/specs/orders/replacement.tmp");
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::AfterFile { path } if path == ORDERS => {
                    Err(io::Error::other("an injected fault"))
                }
                WriteStep::BeforeUndo { path } if path == ORDERS => {
                    let bytes = std::fs::read(&orders)?;
                    std::fs::write(&sibling, bytes)?;
                    world.scratch.rename(
                        "repo/specs/orders/replacement.tmp",
                        format!("repo/{ORDERS}"),
                    )
                }
                WriteStep::AfterFile { .. }
                | WriteStep::BeforeRename { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("a fault");
        assert!(
            world.text(ORDERS).contains("REQ-ORD-002"),
            "the merged file stays"
        );
        assert!(failure.undone.contains(&Undone::NotRestored {
            path: ORDERS.to_owned(),
            cause: "changed since alz spec archive wrote it".to_owned()
        }));
        assert_eq!(failure.left, []);
    }

    /// Spec §9.6 "Archive": a file the run created that someone else edited is left as it is and is
    /// reported as changed since it was written, not as a file to delete.
    #[test]
    fn a_created_file_that_was_edited_is_left_and_reported_as_changed() {
        let world = World::new();
        world.with_a_new_context();
        let plan = world.plan();
        let specs = locked(&world);
        let created = world.base.join("repo").join(RETURNS);
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::BeforeMove => {
                    std::fs::write(&created, "edited by someone\n")?;
                    Err(io::Error::other("an injected fault"))
                }
                WriteStep::AfterFile { .. }
                | WriteStep::BeforeRename { .. }
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("a fault");
        assert_eq!(world.text(RETURNS), "edited by someone\n");
        assert!(failure.undone.contains(&Undone::NotRemoved {
            path: RETURNS.to_owned(),
            cause: Unremoved::Edited
        }));
    }

    /// Spec §9.6 "Archive": an archive folder that appears after the check is not replaced: the
    /// move fails, the run is undone and the change stays open.
    #[test]
    fn an_archive_folder_that_appears_after_the_check_is_not_replaced() {
        let world = World::new();
        let plan = world.plan();
        let before = world.tree();
        let specs = locked(&world);
        let appear = world.base.join("repo/specs/archive").join(name_of(&plan));
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::BeforeMove => {
                    std::fs::create_dir_all(&appear)?;
                    std::fs::write(appear.join("theirs.md"), "a file of someone else\n")
                }
                WriteStep::BeforeRename { .. }
                | WriteStep::AfterFile { .. }
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("the move fails");
        assert!(
            matches!(&failure.error, ArchiveError::Write { .. }),
            "{:?}",
            failure.error
        );
        assert_eq!(
            world.text(&format!("specs/archive/{}/theirs.md", name_of(&plan))),
            "a file of someone else\n"
        );
        assert!(world.exists("specs/changes/refunds/deltas.md"));
        assert_eq!(
            world.text(ORDERS),
            before
                .0
                .get(ORDERS)
                .map(|file| String::from_utf8_lossy(&file.bytes).into_owned())
                .expect("a file")
        );
    }

    /// Spec §9.6 "Archive": the change's files still hold the bytes it read, and no entry was
    /// added to its folder: a file added before the checks, or between the checks and the move, is
    /// refused, and the second undoes what was written.
    #[test]
    fn an_entry_added_to_the_changes_folder_refuses_the_run_before_and_before_the_move() {
        let world = World::new();
        let plan = world.plan();
        world.put("specs/changes/refunds/extra.md", "added\n");
        let before = world.tree();
        let specs = locked(&world);
        let refused = lock_and_prepare(&specs, &plan).expect_err("an entry was added");
        assert!(
            matches!(&refused, ArchiveError::Changed { path } if path == "specs/changes/refunds/extra.md"),
            "{refused:?}"
        );
        assert_eq!(world.tree(), before);
        world
            .scratch
            .remove_file("repo/specs/changes/refunds/extra.md")
            .expect("removed");

        let late = world.base.join("repo/specs/changes/refunds/late.md");
        let failure = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::BeforeMove => std::fs::write(&late, "added late\n"),
                WriteStep::BeforeRename { .. }
                | WriteStep::AfterFile { .. }
                | WriteStep::BeforeUndo { .. }
                | WriteStep::AfterLink { .. } => Ok(()),
            })
            .expect_err("the move is refused");
        assert!(
            matches!(&failure.error, ArchiveError::Changed { path } if path == "specs/changes/refunds/late.md"),
            "{:?}",
            failure.error
        );
        assert!(failure.undone.iter().all(Undone::is_undone));
        assert!(world.exists("specs/changes/refunds/late.md"));
        assert!(!world.exists("specs/archive"));
        assert!(!world.text(ORDERS).contains("REQ-ORD-002"));
    }

    /// Spec §9.6 "Archive": a complete run that cannot remove the temporary name of a file it created
    /// is still complete: `write` is `Ok`, and gives back exactly one file left, at the exact path of
    /// the temporary name. The unlink fails because a non-empty folder took the name's place.
    #[test]
    fn a_complete_run_that_cannot_remove_a_temporary_name_gives_it_back_as_left() {
        let world = World::new();
        world.with_a_new_context();
        let plan = world.plan();
        let specs = locked(&world);
        let left = lock_and_prepare(&specs, &plan)
            .expect("checked")
            .write_with(&mut |step: WriteStep<'_>| match step {
                WriteStep::AfterLink { path } if path == RETURNS => {
                    // The file is linked to its name; the temporary name is still there.
                    let temporary = world
                        .scratch
                        .list("repo/specs/returns")
                        .into_iter()
                        .find(|name| name.starts_with(".alz-"))
                        .ok_or_else(|| io::Error::other("no temporary name"))?;
                    let place = format!("repo/specs/returns/{temporary}");
                    world.scratch.remove_file(&place)?;
                    world.scratch.make_dirs(format!("{place}/inside"))
                }
                WriteStep::AfterLink { .. }
                | WriteStep::AfterFile { .. }
                | WriteStep::BeforeRename { .. }
                | WriteStep::BeforeMove
                | WriteStep::BeforeUndo { .. } => Ok(()),
            })
            .expect("a complete run");
        let temporary = world
            .scratch
            .list("repo/specs/returns")
            .into_iter()
            .find(|name| name.starts_with(".alz-"))
            .expect("the folder of the name is there");
        assert_eq!(left.len(), 1, "{left:?}");
        assert_eq!(
            left.first().map(|one| one.path.as_str()),
            Some(format!("specs/returns/{temporary}").as_str())
        );
        assert!(world.text(RETURNS).contains("REQ-RET-001"));
        assert!(!world.exists("specs/changes/refunds"));
    }

    /// What is put in the change's folder in place of a plain `.gitkeep` file.
    #[derive(Clone, Copy)]
    enum Stranger {
        /// A `.gitkeep` that is a link.
        Link,
        /// A `.gitkeep` that is a folder.
        Folder,
        /// A regular file whose name only starts like it: `.gitkeep.md`.
        Lookalike,
    }

    impl Stranger {
        const ALL: [Self; 3] = [Self::Link, Self::Folder, Self::Lookalike];

        const fn name(self) -> &'static str {
            match self {
                Self::Link | Self::Folder => ".gitkeep",
                Self::Lookalike => ".gitkeep.md",
            }
        }

        fn path(self) -> String {
            format!("repo/specs/changes/refunds/{}", self.name())
        }

        fn add(self, world: &World) -> io::Result<()> {
            match self {
                Self::Link => world.scratch.make_link(self.path(), "deltas.md"),
                Self::Folder => world.scratch.make_dir(self.path()),
                Self::Lookalike => world.scratch.write(self.path(), "not a keep file\n"),
            }
        }

        fn remove(self, world: &World) -> io::Result<()> {
            match self {
                Self::Link | Self::Lookalike => world.scratch.remove_file(self.path()),
                Self::Folder => world.scratch.remove_tree(self.path()),
            }
        }
    }

    /// Spec §9.6 "Archive": only a regular file named `.gitkeep` is ignored in the change's folder.
    /// A `.gitkeep` that is a link, a `.gitkeep` that is a folder and a file named `.gitkeep.md` are
    /// each an entry that was added: refused as changed at its exact path, both by the checks and at
    /// the last check before the move, and nothing is left written.
    #[test]
    fn only_a_regular_gitkeep_is_ignored_in_the_changes_folder() {
        for stranger in Stranger::ALL {
            let world = World::new();
            let plan = world.plan();
            let path = format!("specs/changes/refunds/{}", stranger.name());
            let untouched = world.tree();

            stranger.add(&world).expect("added");
            let with_it = world.tree();
            let specs = locked(&world);
            let refused = lock_and_prepare(&specs, &plan).expect_err("an entry was added");
            assert!(
                matches!(&refused, ArchiveError::Changed { path: at } if *at == path),
                "{path}: {refused:?}"
            );
            assert!(
                world.tree() == with_it,
                "{path}: the checks wrote something"
            );
            stranger.remove(&world).expect("removed");
            assert!(world.tree() == untouched, "{path}: not the tree it was");

            let failure = lock_and_prepare(&specs, &plan)
                .expect("checked")
                .write_with(&mut |step: WriteStep<'_>| match step {
                    WriteStep::BeforeMove => stranger.add(&world),
                    WriteStep::BeforeRename { .. }
                    | WriteStep::AfterFile { .. }
                    | WriteStep::BeforeUndo { .. }
                    | WriteStep::AfterLink { .. } => Ok(()),
                })
                .expect_err("the move is refused");
            assert!(
                matches!(&failure.error, ArchiveError::Changed { path: at } if *at == path),
                "{path}: {:?}",
                failure.error
            );
            assert!(failure.undone.iter().all(Undone::is_undone), "{path}");
            assert_eq!(failure.left, [], "{path}");
            stranger.remove(&world).expect("removed");
            assert!(
                world.tree() == untouched,
                "{path}: a file is written or the archive folder is left"
            );
        }
    }

    /// Spec §9.6 "Archive": a run that stops after its checks removes the archive folder it made,
    /// and a dry run (`check`) neither opens nor makes it: a link or a file in its place is still
    /// refused.
    #[test]
    fn a_run_that_stops_after_its_checks_removes_the_archive_folder_and_a_dry_run_makes_none() {
        let world = World::new();
        let plan = world.plan();
        let before = world.tree();
        let specs = locked(&world);
        let prepared = lock_and_prepare(&specs, &plan).expect("checked");
        assert!(world.exists("specs/archive"));
        prepared.abandon().expect("removed");
        assert_eq!(world.tree(), before);
        drop(specs);

        let folder = world
            .repository
            .open_specs()
            .expect("opens")
            .expect("specs exists");
        folder.check(&plan).expect("a dry run checks");
        assert!(!world.exists("specs/archive"));
        world
            .scratch
            .make_link("repo/specs/archive", "../../outside")
            .expect("linked");
        let refused = folder.check(&plan).expect_err("a link in its place");
        assert!(
            matches!(&refused, ArchiveError::Changed { path } if path == "specs/archive/"),
            "{refused:?}"
        );
    }
}
