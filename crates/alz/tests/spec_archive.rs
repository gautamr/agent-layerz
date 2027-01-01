//! `alz spec archive` at the command line (spec §9.6 "Archive", §10, §10.1), against
//! `fixtures/spec-lint/clean` in a real git repository. The fixture is copied into a scratch folder
//! for each run, each run has its own `HOME` and git configuration, every process has a timeout, and
//! the real `~/.claude*` is never touched. What did not happen is shown by the whole tree of
//! `specs/` (paths, bytes, modes) before and after.
//!
//! The laws of the write protocol itself (the lock, the checks, the undo) are proved in
//! `crates/alz-io/tests/spec_archive_write.rs`; here the command is shown to use them, and to print
//! what the spec says on the streams it says, with the exit codes it says. Nothing here needs Linux:
//! the lock test holds the lock with a slow stand-in `git`, which works on macOS too.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::collections::BTreeMap;
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_test_support::{Entry, ScratchDir, TreeFile, copy_tree, read_tree, snapshot};
    use assert_cmd::Command;
    use assert_cmd::cargo::cargo_bin_cmd;

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    type Tree = (BTreeMap<String, TreeFile>, BTreeMap<String, Entry>);

    struct World {
        scratch: ScratchDir,
        base: PathBuf,
    }

    fn real_path() -> OsString {
        alz_io::EnvSnapshot::capture()
            .vars()
            .get("PATH")
            .expect("PATH is set")
            .to_owned()
    }

    const REWORD_DELTAS: &str = "# reword deltas\n\n## MODIFIED\n\n### REQ-ORD-001 Order total\nBased on: {commit}\n\nWhen the customer pays, the system shall send a receipt and an invoice.\n\nWas: When the customer pays, the system shall send a receipt.\n\nScenario: Pay an order           (REQ-ORD-001)\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n";

    impl World {
        /// The clean store as a git repository with one commit, in `base/repo`.
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let base = scratch.real_path().expect("a real path");
            for folder in ["home", "bin", "outside"] {
                scratch.make_dir(folder).expect("made");
            }
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec-lint/clean");
            copy_tree(&fixture, &base.join("repo")).expect("the fixture is copied");
            let world = Self { scratch, base };
            world.git(&["init", "--quiet"]);
            world.commit("first");
            world
        }

        fn repo(&self) -> PathBuf {
            self.base.join("repo")
        }

        fn environment(&self, path: &std::ffi::OsStr) -> Vec<(&'static str, OsString)> {
            vec![
                ("PATH", path.to_owned()),
                ("HOME", self.base.join("home").into_os_string()),
                (
                    "GIT_CONFIG_GLOBAL",
                    self.base.join("home/gitconfig").into_os_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM", OsString::from("1")),
                ("GIT_AUTHOR_NAME", OsString::from("Someone")),
                ("GIT_AUTHOR_EMAIL", OsString::from("someone@example.com")),
                ("GIT_COMMITTER_NAME", OsString::from("Someone")),
                ("GIT_COMMITTER_EMAIL", OsString::from("someone@example.com")),
            ]
        }

        fn git(&self, args: &[&str]) -> String {
            let output = Command::new("git")
                .args(args)
                .current_dir(self.repo())
                .env_clear()
                .envs(self.environment(&real_path()))
                .timeout(Duration::from_secs(60))
                .output()
                .expect("git runs");
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }

        /// Commits everything, and gives the commit.
        fn commit(&self, message: &str) -> String {
            self.git(&["add", "-A"]);
            self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn put(&self, path: &str, text: &str) -> &Self {
            let path = format!("repo/{path}");
            if let Some(parent) = Path::new(&path).parent() {
                self.scratch.make_dirs(parent).expect("made");
            }
            self.scratch.write(path, text).expect("written");
            self
        }

        fn text(&self, path: &str) -> String {
            self.scratch
                .read_text(format!("repo/{path}"))
                .expect("the file is there")
        }

        fn edit(&self, path: &str, from: &str, to: &str) -> &Self {
            let text = self.text(path);
            assert!(text.contains(from), "{path} holds {from:?}");
            self.put(path, &text.replace(from, to))
        }

        fn exists(&self, path: &str) -> bool {
            self.scratch.exists(format!("repo/{path}"))
        }

        /// A second open change, `reword`, that modifies REQ-ORD-001 on top of `commit`.
        fn reword_on(&self, commit: &str) -> &Self {
            self.put(
                "specs/changes/reword/proposal.md",
                "# reword Reword\nBoard: TASK-2. Contexts: ORD.\n\n## Why\nThe receipt names the invoice.\n",
            )
            .put(
                "specs/changes/reword/deltas.md",
                &REWORD_DELTAS.replace("{commit}", commit),
            )
            .put(
                "specs/changes/reword/design.md",
                "# reword design\n\n## Test strategy\nThe wording is proved by one test at the service level.\nAddresses: REQ-ORD-001\n",
            )
        }

        fn tree(&self) -> Tree {
            // The whole repository, so that a stray file anywhere shows; git's own folder is the one
            // thing left out, because git, not alz, keeps it.
            let repository = self.repo();
            (
                read_tree(&repository).expect("a tree"),
                snapshot(&repository)
                    .expect("a snapshot")
                    .into_iter()
                    .filter(|(path, _)| path != ".git" && !path.starts_with(".git/"))
                    .collect(),
            )
        }

        fn alz_in(&self, path: &std::ffi::OsStr, arguments: &[&str]) -> Command {
            let mut alz: Command = cargo_bin_cmd!("alz");
            alz.current_dir(self.repo())
                .env_clear()
                .envs(self.environment(path))
                .timeout(Duration::from_secs(60))
                .args(["spec", "archive"])
                .args(arguments);
            alz
        }

        fn run_with(&self, path: &std::ffi::OsStr, arguments: &[&str]) -> Run {
            let output = self
                .alz_in(path, arguments)
                .output()
                .expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }

        fn run(&self, arguments: &[&str]) -> Run {
            self.run_with(&real_path(), arguments)
        }
    }

    /// The date of the archive folder that a run printed.
    fn day_of(run: &Run) -> String {
        let (_, after) = run
            .stdout
            .split_once("rename to specs/archive/")
            .expect("a rename line");
        after.chars().take(10).collect()
    }

    /// Spec §9.6 "Archive": a change that only adds is archived with no git at all: the diff of the
    /// two files and the rename, then the summary, on standard output; nothing on standard error;
    /// the living files merged and the change's folder under the archive, byte for byte.
    #[test]
    fn a_change_that_only_adds_is_archived_without_git_and_prints_its_diff() {
        let world = World::new();
        let moved = ["deltas.md", "design.md", "proposal.md"]
            .map(|name| (name, world.text(&format!("specs/changes/refunds/{name}"))));
        // No git on PATH and no repository: an add-only change asks for none.
        world.scratch.remove_tree("repo/.git").expect("removed");
        let run = world.run_with(std::ffi::OsStr::new("/nonexistent"), &["refunds"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stderr, "");
        let day = day_of(&run);
        assert!(
            run.stdout
                .contains("+### REQ-ORD-002 Refund total\n")
                && run.stdout.contains("+### ARC-ORD-002 Refund ledger\n")
                && run.stdout.contains(&format!(
                    "rename from specs/changes/refunds/\nrename to specs/archive/{day}-refunds/\nspec archive: refunds archived to specs/archive/{day}-refunds/; 2 files changed\n"
                )),
            "{}",
            run.stdout
        );
        assert!(
            world
                .text("specs/orders/spec.md")
                .contains("### REQ-ORD-002 Refund total")
        );
        assert!(!world.exists("specs/changes/refunds"));
        for (name, text) in moved {
            assert_eq!(
                world.text(&format!("specs/archive/{day}-refunds/{name}")),
                text,
                "{name}"
            );
        }
    }

    /// Spec §4.5: `protected_paths:` entries limit the build only, so a manifest that protects the
    /// living files does not stop `alz spec archive` from writing what §9.6 "Archive" allows.
    #[test]
    fn protected_paths_of_the_manifest_do_not_limit_the_archive() {
        let world = World::new();
        world.put(
            "layer.yaml",
            "protected_paths:\n  - specs/orders/spec.md\n  - specs/**\n",
        );
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            world
                .text("specs/orders/spec.md")
                .contains("### REQ-ORD-002 Refund total")
        );
    }

    /// Spec §9.6 "Links", "Archive" 1 and 6: a relative link that names a file outside `specs/` is
    /// checked by whether the file is there, both in a living spec (step 1) and in a merged block
    /// (step 6, after the rewrite), and a link that names the `specs/` folder itself (`../` from a
    /// context, `./` in `specs/README.md`, `../../` from a change) is present, as it is for lint; the
    /// store is lint-clean, so archive does not refuse it, with or without `--dry-run`.
    #[test]
    fn a_link_to_a_file_outside_specs_is_found_in_a_living_spec_and_in_a_merged_block() {
        let world = World::new();
        world
            .put("docs/api.md", "# The contract\n")
            .edit(
                "specs/orders/spec.md",
                "- Stories: S-1.",
                "- Stories: S-1. See [the contract](../../docs/api.md) and [the store](../).",
            )
            .edit(
                "specs/README.md",
                "Open questions go to: Q-register.",
                "Open questions go to: Q-register. The [contexts](./) are below.",
            )
            .edit(
                "specs/changes/refunds/deltas.md",
                "the system shall refund the order total.",
                "the system shall refund the order total, as [the contract](../../../docs/api.md) and [the store](../../) says.",
            );
        let lint = Command::new(env!("CARGO_BIN_EXE_alz"))
            .args(["spec", "lint"])
            .current_dir(world.repo())
            .env_clear()
            .envs(world.environment(&real_path()))
            .timeout(Duration::from_secs(60))
            .output()
            .expect("lint runs");
        assert_eq!(
            lint.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&lint.stderr)
        );
        let before = world.tree();
        let dry = world.run(&["refunds", "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.stderr);
        assert!(
            dry.stdout
                .contains("as [the contract](../../docs/api.md) and [the store](../) says.\n"),
            "{}",
            dry.stdout
        );
        assert_eq!(world.tree(), before);
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stderr, "");
        assert!(
            world
                .text("specs/orders/spec.md")
                .contains("as [the contract](../../docs/api.md) and [the store](../) says.")
        );
    }

    /// Spec §9.6 "Archive" 1: a regular `.gitkeep` in the change folder, which lint ignores, does not
    /// refuse the change, and it moves with the folder.
    #[test]
    fn a_gitkeep_in_the_change_folder_is_ignored_and_moves_with_the_folder() {
        let world = World::new();
        world.put("specs/changes/refunds/.gitkeep", "");
        let before = world.tree();
        let dry = world.run(&["refunds", "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.stderr);
        assert_eq!(world.tree(), before);
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(!world.exists("specs/changes/refunds"));
        let day = day_of(&run);
        assert!(world.exists(&format!("specs/archive/{day}-refunds/.gitkeep")));
        assert_eq!(
            world.text(&format!("specs/archive/{day}-refunds/.gitkeep")),
            ""
        );
    }

    /// Spec §9.6 "Archive": a write that fails is undone and the change is still open. With a
    /// `specs/archive/` that exists and is read-only, the files are written and the move then fails:
    /// the diff and rename lines are on standard output, the error and a line for each file written
    /// are on standard error, `not archived; the change is still open` ends standard output, the
    /// exit code is 1, and the whole tree is as it was.
    #[test]
    fn a_failed_write_prints_the_diff_the_error_and_the_notes_and_leaves_the_tree_as_it_was() {
        let world = World::new();
        world.scratch.make_dir("repo/specs/archive").expect("made");
        world
            .scratch
            .set_mode("repo/specs/archive", 0o555)
            .expect("made read-only");
        // A user who can create files in a read-only folder (root) cannot make this write fail.
        let is_root = world.scratch.write("repo/specs/archive/.probe", "").is_ok();
        world
            .scratch
            .set_mode("repo/specs/archive", 0o755)
            .expect("writable again");
        if is_root {
            world
                .scratch
                .remove_file("repo/specs/archive/.probe")
                .expect("removed");
            // On a machine of a person the test is skipped; in CI it has to run, so it fails.
            assert!(
                alz_io::EnvSnapshot::capture().vars().get("CI").is_none(),
                "this test must run in CI, and cannot: the user can write to a read-only folder"
            );
            eprintln!("skipped: the user can write to a read-only folder");
            return;
        }
        // The tree as the run finds it is the tree of a writable folder; only the mode differs
        // while the run is on, and it is put back before the tree is compared.
        let before = world.tree();
        world
            .scratch
            .set_mode("repo/specs/archive", 0o555)
            .expect("made read-only");
        let run = world.run(&["refunds"]);
        // The folder is made writable again before anything can fail, so the scratch directory is
        // removed whatever the assertions say.
        world
            .scratch
            .set_mode("repo/specs/archive", 0o755)
            .expect("permissions restored");
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stdout
                .starts_with("--- a/specs/orders/architecture.md\n"),
            "{}",
            run.stdout
        );
        assert!(
            run.stdout
                .contains("\nrename from specs/changes/refunds/\nrename to specs/archive/"),
            "{}",
            run.stdout
        );
        assert!(
            run.stdout
                .ends_with("spec archive: refunds not archived; the change is still open\n"),
            "{}",
            run.stdout
        );
        let lines: Vec<&str> = run.stderr.lines().collect();
        assert_eq!(lines.len(), 3, "{}", run.stderr);
        assert!(
            lines
                .first()
                .is_some_and(|line| line.starts_with("error [spec] specs/")
                    && line.contains(": cannot be written: ")),
            "{}",
            run.stderr
        );
        assert_eq!(
            lines.get(1..),
            Some(
                [
                    "note [spec] specs/orders/architecture.md: restored",
                    "note [spec] specs/orders/spec.md: restored",
                ]
                .as_slice()
            ),
            "{}",
            run.stderr
        );
        assert!(world.tree() == before, "the tree changed");
        assert!(world.exists("specs/changes/refunds/deltas.md"));
    }

    /// Spec §9.6 "Archive": `--dry-run` prints the same diff, says nothing was written, and leaves
    /// the whole tree of `specs/` as it was, paths, bytes and modes.
    #[test]
    fn a_dry_run_prints_the_diff_and_changes_nothing() {
        let world = World::new();
        let before = world.tree();
        let dry = world.run(&["refunds", "--dry-run"]);
        assert_eq!(dry.code, 0, "{}", dry.stderr);
        assert_eq!(dry.stderr, "");
        let day = day_of(&dry);
        assert!(
            dry.stdout.ends_with(&format!(
                "spec archive: dry run; refunds would be archived to specs/archive/{day}-refunds/ and 2 files would change; nothing written\n"
            )),
            "{}",
            dry.stdout
        );
        assert_eq!(world.tree(), before);
        // The real run prints the same diff.
        let real = world.run(&["refunds"]);
        assert_eq!(real.code, 0, "{}", real.stderr);
        let diff = |run: &Run| run.stdout.split("spec archive:").next().map(str::to_owned);
        assert_eq!(diff(&dry), diff(&real));
    }

    /// Spec §9.6 "Archive": an id that is not a kebab-case name, or that names no open change, is a
    /// usage error: exit 2, nothing on standard output, and nothing read or written; so is a missing
    /// argument and a missing `specs/`.
    #[test]
    fn an_id_that_names_no_open_change_is_a_usage_error_and_changes_nothing() {
        let world = World::new();
        let before = world.tree();
        for arguments in [
            &["nope"][..],
            &["Not_Kebab"],
            &["nope", "--dry-run"],
            &[],
            &["refunds", "extra"],
        ] {
            let run = world.run(arguments);
            assert_eq!(run.code, 2, "{arguments:?}: {}", run.stderr);
            assert_eq!(run.stdout, "", "{arguments:?}");
            assert!(run.stderr.starts_with("error: "), "{}", run.stderr);
        }
        assert!(
            world
                .run(&["nope"])
                .stderr
                .contains("no open change nope in specs/changes/")
        );
        assert_eq!(world.tree(), before);
        world.scratch.remove_tree("repo/specs").expect("removed");
        let missing = world.run(&["refunds"]);
        assert_eq!(
            (missing.code, missing.stdout.as_str()),
            (2, ""),
            "{}",
            missing.stderr
        );
    }

    /// Spec §9.6 "Archive": a second run after a success is the usage error and changes nothing;
    /// a change whose folder is put back after its blocks were merged (a killed run) refuses with
    /// SPEC112, because the living files hold the blocks already.
    #[test]
    fn a_second_run_is_a_usage_error_and_a_run_after_a_killed_run_refuses() {
        let world = World::new();
        let before_folder = world.tree();
        let first = world.run(&["refunds"]);
        assert_eq!(first.code, 0, "{}", first.stderr);
        let day = day_of(&first);
        let after = world.tree();
        let second = world.run(&["refunds"]);
        assert_eq!(
            (second.code, second.stdout.as_str()),
            (2, ""),
            "{}",
            second.stderr
        );
        assert_eq!(world.tree(), after);
        // The folder comes back, as after a run killed before it moved the folder.
        world
            .scratch
            .rename(
                format!("repo/specs/archive/{day}-refunds"),
                "repo/specs/changes/refunds",
            )
            .expect("moved back");
        let killed = world.run(&["refunds"]);
        assert_eq!(killed.code, 1, "{}", killed.stderr);
        assert!(killed.stderr.contains("SPEC112"), "{}", killed.stderr);
        assert!(
            killed
                .stdout
                .starts_with("spec archive: refunds refused with ")
                && killed.stdout.ends_with("; nothing written\n"),
            "{}",
            killed.stdout
        );
        assert_ne!(before_folder, after);
    }

    /// Spec §9.6 "Archive", "Findings": a refusal prints each finding on standard error as lint does
    /// and the count on standard output, exits 1 and changes no file.
    #[test]
    fn a_refusal_prints_the_findings_on_standard_error_and_changes_no_file() {
        let world = World::new();
        world.edit(
            "specs/changes/refunds/deltas.md",
            "### REQ-ORD-002 Refund total",
            "### REQ-ORD-001 Refund total",
        );
        let before = world.tree();
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr
                .lines()
                .all(|line| line.starts_with("error [spec] specs/")),
            "{}",
            run.stderr
        );
        assert!(run.stderr.contains("SPEC112"), "{}", run.stderr);
        let count = run.stderr.lines().count();
        assert_eq!(
            run.stdout,
            format!(
                "spec archive: refunds refused with {count} finding{}; nothing written\n",
                if count == 1 { "" } else { "s" }
            )
        );
        assert_eq!(world.tree(), before);
        // The dry run refuses the same way.
        let dry = world.run(&["refunds", "--dry-run"]);
        assert_eq!((dry.code, dry.stderr.as_str()), (1, run.stderr.as_str()));
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive" 2: a folder of the archive that exists already is SPEC303, and nothing is
    /// written.
    #[test]
    fn spec303_an_existing_archive_folder_refuses() {
        let world = World::new();
        let day = day_of(&world.run(&["refunds", "--dry-run"]));
        world
            .scratch
            .make_dirs(format!("repo/specs/archive/{day}-refunds"))
            .expect("made");
        let before = world.tree();
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(run.stderr.contains("SPEC303"), "{}", run.stderr);
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive" 3: a MODIFIED block is read from git at its `Based on` commit, and the
    /// merge replaces it in place; the real git is asked, in the repository root.
    #[test]
    fn a_modified_block_is_merged_after_git_gives_its_old_text() {
        let world = World::new();
        let commit = world.git(&["rev-parse", "HEAD"]);
        world.reword_on(&commit);
        let run = world.run(&["reword"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stdout.contains(
                "+When the customer pays, the system shall send a receipt and an invoice.\n"
            ),
            "{}",
            run.stdout
        );
        assert!(
            world
                .text("specs/orders/spec.md")
                .contains("send a receipt and an invoice.")
        );
        assert!(!world.exists("specs/changes/reword"));
    }

    /// Spec §9.6 "Archive" 3 (SPEC301): another change modified the block after the commit the
    /// delta is based on, so the archive refuses at the delta and writes nothing.
    #[test]
    fn spec301_a_block_changed_after_its_based_on_commit_refuses() {
        let world = World::new();
        let based_on = world.git(&["rev-parse", "HEAD"]);
        world.edit(
            "specs/orders/spec.md",
            "shall send a receipt.",
            "shall send a receipt by mail.",
        );
        world.commit("someone changed the block");
        world.reword_on(&based_on);
        let before = world.tree();
        let run = world.run(&["reword"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.contains("specs/changes/reword/deltas.md:5: SPEC301 REQ-ORD-001 changed in specs/orders/spec.md after its Based on commit; rebase the delta"),
            "{}",
            run.stderr
        );
        assert!(
            run.stdout
                .ends_with("refused with 1 finding; nothing written\n"),
            "{}",
            run.stdout
        );
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive" 3 (SPEC302): a commit the clone does not hold makes the file unavailable,
    /// at the `Based on:` line.
    #[test]
    fn spec302_a_commit_the_clone_lacks_refuses_at_the_based_on_line() {
        let world = World::new();
        world.reword_on("0123456789abcdef0123456789abcdef01234567");
        let before = world.tree();
        let run = world.run(&["reword"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr
                .contains("specs/changes/reword/deltas.md:6: SPEC302"),
            "{}",
            run.stderr
        );
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive": a folder that git does not take as a repository is the error `git`, not
    /// SPEC302, and a git that is not there is the error `git` of §6; both before anything is
    /// written, with nothing on standard output.
    #[test]
    fn a_folder_that_is_no_repository_and_a_missing_git_are_the_error_git() {
        let world = World::new();
        let commit = world.git(&["rev-parse", "HEAD"]);
        world.reword_on(&commit);
        let before = world.tree();
        let no_git = world.run_with(std::ffi::OsStr::new("/nonexistent"), &["reword"]);
        assert_eq!(
            (no_git.code, no_git.stdout.as_str()),
            (1, ""),
            "{}",
            no_git.stderr
        );
        assert_eq!(
            no_git.stderr,
            "error [git] alz needs git 2.30 or later; found none\n"
        );
        assert_eq!(world.tree(), before);

        world.scratch.remove_tree("repo/.git").expect("removed");
        let run = world.run(&["reword"]);
        assert_eq!((run.code, run.stdout.as_str()), (1, ""), "{}", run.stderr);
        assert_eq!(
            run.stderr,
            "error [git] cannot read the history of specs/: git does not take this folder as a repository\n"
        );
        assert!(!run.stderr.contains("SPEC302"));
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive" 5: a relative link of a merged block is rewritten to name the same path
    /// from `specs/orders/`, and the diff shows the rewritten line.
    #[test]
    fn a_relative_link_of_a_merged_block_is_rewritten_in_the_diff() {
        let world = World::new();
        world.edit(
            "specs/changes/refunds/deltas.md",
            "the system shall refund the order total.",
            "the system shall refund the order total, as [the index](../../README.md) says.",
        );
        let run = world.run(&["refunds", "--dry-run"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stdout
                .contains("+When a refund is approved, the system shall refund the order total, as [the index](../README.md) says.\n"),
            "{}",
            run.stdout
        );
    }

    /// Spec §9.6 "Archive": in the diff each control and format character is written `\u{XXXX}` and
    /// each backslash `\\`, so no escape sequence reaches the terminal.
    #[test]
    fn the_diff_writes_control_and_format_characters_out() {
        let world = World::new();
        world.edit(
            "specs/changes/refunds/deltas.md",
            "refund the order total.",
            "refund the order total \\ \u{7}now.",
        );
        let before = world.tree();
        let run = world.run(&["refunds", "--dry-run"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            !run.stdout.contains('\u{7}')
                && !run.stdout.contains('\u{1b}')
                && !run.stdout.contains('\r'),
            "{:?}",
            run.stdout
        );
        assert!(
            run.stdout.lines().any(|line| line
                == "+When a refund is approved, the system shall refund the order total \\\\ \\u{0007}now."),
            "{:?}",
            run.stdout
        );
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive": `specs/` that is a link is refused, and each run says what it was doing:
    /// a run that writes says it cannot lock `specs/`, and a dry run, which takes no lock, says it
    /// cannot open it. Neither writes anything.
    #[test]
    fn specs_that_is_a_link_is_refused_and_the_message_names_what_the_run_was_doing() {
        let world = World::new();
        world
            .scratch
            .rename("repo/specs", "repo/real-specs")
            .expect("moved");
        world
            .scratch
            .make_link("repo/specs", "real-specs")
            .expect("linked");
        let before = world.tree();
        let real = world.run(&["refunds"]);
        assert_eq!(
            (real.code, real.stdout.as_str()),
            (1, ""),
            "{}",
            real.stderr
        );
        assert!(
            real.stderr
                .starts_with("error [spec] specs/: cannot lock specs/: "),
            "{}",
            real.stderr
        );
        let dry = world.run(&["refunds", "--dry-run"]);
        assert_eq!((dry.code, dry.stdout.as_str()), (1, ""), "{}", dry.stderr);
        assert!(
            dry.stderr
                .starts_with("error [spec] specs/: cannot open specs/: "),
            "{}",
            dry.stderr
        );
        assert_eq!(world.tree(), before);
    }

    /// Spec §9.6 "Archive": a rewritten file keeps its permission bits, so a private file stays
    /// private; a file it creates is `0644` less the umask.
    #[test]
    fn a_rewritten_file_keeps_its_mode_and_a_created_one_is_not_more_open_than_0644() {
        let world = World::new();
        world
            .scratch
            .set_mode("repo/specs/orders/spec.md", 0o600)
            .expect("mode");
        let run = world.run(&["refunds"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let mode = |path: &str| world.scratch.mode(format!("repo/{path}")).expect("a mode");
        assert_eq!(mode("specs/orders/spec.md"), 0o600);
        assert_eq!(mode("specs/orders/architecture.md"), 0o644);
    }

    /// Spec §9.6 "Archive": a file of a second hard link is not rewritten: the error `spec` at the
    /// path, exit 1, nothing on standard output, and the whole tree as it was. The dry run says the
    /// same.
    #[test]
    fn a_file_with_a_second_link_is_refused_and_nothing_is_written() {
        let world = World::new();
        world
            .scratch
            .make_hard_link("outside/other-name", "repo/specs/orders/spec.md")
            .expect("linked");
        let before = world.tree();
        for arguments in [&["refunds"][..], &["refunds", "--dry-run"]] {
            let run = world.run(arguments);
            assert_eq!((run.code, run.stdout.as_str()), (1, ""), "{}", run.stderr);
            assert_eq!(
                run.stderr,
                "error [spec] specs/orders/spec.md: has more than one link; archive rewrites only a file with one\n"
            );
            assert_eq!(world.tree(), before);
        }
    }

    /// Spec §9.6 "Archive": a run that writes holds the lock on `specs/` from before its first read,
    /// so a second run is the error `spec` at `specs/`, `another alz spec archive is running`, with
    /// nothing on standard output and nothing written; a dry run takes no lock. The first run is held
    /// by a `git` that sleeps on its first call.
    #[test]
    fn a_second_run_while_one_holds_the_lock_is_refused_and_a_dry_run_is_not() {
        let world = World::new();
        let commit = world.git(&["rev-parse", "HEAD"]);
        world.reword_on(&commit);
        let real = Command::new("sh")
            .args(["-c", "command -v git"])
            .env("PATH", real_path())
            .output()
            .expect("sh runs");
        let real = String::from_utf8_lossy(&real.stdout).trim().to_owned();
        let marker = world.base.join("outside/running");
        world
            .scratch
            .write_executable(
                "bin/git",
                format!(
                    "#!/bin/sh\ntouch {marker}\nsleep 4\nexec {real} \"$@\"\n",
                    marker = marker.display()
                ),
            )
            .expect("written");
        let mut path = world.base.join("bin").into_os_string();
        path.push(":");
        path.push(real_path());
        std::thread::scope(|scope| {
            let first = scope.spawn(|| world.run_with(&path, &["reword"]));
            let patience = std::time::Instant::now();
            while !world.scratch.exists("outside/running") {
                assert!(
                    patience.elapsed() < Duration::from_secs(30),
                    "the first run never asked git"
                );
                std::thread::sleep(Duration::from_millis(20));
            }
            let second = world.run(&["reword"]);
            assert_eq!(
                (second.code, second.stdout.as_str()),
                (1, ""),
                "{}",
                second.stderr
            );
            assert_eq!(
                second.stderr,
                "error [spec] specs/: another alz spec archive is running\n"
            );
            let dry = world.run(&["reword", "--dry-run"]);
            assert_eq!(dry.code, 0, "{}", dry.stderr);
            let first = first.join().expect("the first run ends");
            assert_eq!(first.code, 0, "{}", first.stderr);
        });
        assert!(!world.exists("specs/changes/reword"));
    }

    /// Spec §9.6 "Archive": the history read runs no program the repository names: a hostile
    /// `core.fsmonitor`, `core.pager`, `core.hooksPath` and `core.sshCommand` leave no marker.
    #[test]
    fn a_hostile_repository_configuration_runs_nothing() {
        let world = World::new();
        let commit = world.git(&["rev-parse", "HEAD"]);
        world.reword_on(&commit);
        let marker = world.base.join("outside/ran");
        let touch = format!("touch {}", marker.display());
        for (key, value) in [
            ("core.fsmonitor", touch.clone()),
            ("core.pager", touch.clone()),
            ("core.sshCommand", touch.clone()),
            (
                "core.hooksPath",
                world.base.join("outside").display().to_string(),
            ),
        ] {
            world.git(&["config", key, &value]);
        }
        let run = world.run(&["reword"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            !world.scratch.exists("outside/ran"),
            "a program from the repository ran"
        );
    }

    /// Spec §9.6 "Archive": the same files on the same day give byte-identical output: two copies
    /// of one repository print the same bytes and leave the same `specs/`. The day comes from the
    /// clock, so a run that straddles midnight is compared with its own day.
    #[test]
    fn two_copies_of_one_repository_give_byte_identical_output_and_trees() {
        let first = World::new();
        let second = World::new();
        let (a, b) = (first.run(&["refunds"]), second.run(&["refunds"]));
        assert_eq!((a.code, b.code), (0, 0));
        let (day_a, day_b) = (day_of(&a), day_of(&b));
        assert_eq!(
            a.stdout.replace(&day_a, "DAY"),
            b.stdout.replace(&day_b, "DAY")
        );
        let tree = |world: &World, day: &str| {
            let (files, _modes) = world.tree();
            files
                .into_iter()
                .map(|(path, file)| (path.replace(day, "DAY"), file))
                .collect::<BTreeMap<_, _>>()
        };
        assert_eq!(tree(&first, &day_a), tree(&second, &day_b));
    }
}
