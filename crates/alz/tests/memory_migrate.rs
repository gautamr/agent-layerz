//! `alz memory migrate` (spec §7.14 "Moving existing memory", §9.1 exception, §10, decision-51),
//! against `fixtures/41-project-memory` (`repo-no-client`, whose store is
//! `~/.local/share/agent-layerz/memory/_/billing-api/`). The command runs only for a person at a
//! terminal, so each run is driven through the `pty-run` driver of `alz-test-support`. Every run
//! has its own `HOME` and `XDG_*` folders in a scratch folder, so the real `~/.claude*` is never
//! touched, and the fixture is copied before it is used.

// Unix only: it is driven through a pseudo-terminal (`pty-run`) (TASK-175.11).
#![cfg(unix)]

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
#[expect(
    clippy::disallowed_types,
    clippy::disallowed_methods,
    reason = "the test drives the binary as a child under the pty driver, as the account tests do"
)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};

    use alz_core::account::AgentSessionMarker;
    use alz_test_support::{ScratchDir, copy_tree, pty_run_executable, read_tree, snapshot};
    use assert_cmd::cargo::cargo_bin_cmd;

    const STORE: &str = "home/.local/share/agent-layerz/memory/_/billing-api";
    const SHOWN_STORE: &str = "~/.local/share/agent-layerz/memory/_/billing-api/";
    const REPO: &str = "repo-no-client";
    const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwxyz0123456789";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    struct World {
        scratch: ScratchDir,
        key: String,
        repo: PathBuf,
    }

    impl World {
        /// The fixture in a scratch folder, built once so the layer cache and the lock exist.
        fn new() -> Self {
            Self::in_folder(REPO)
        }

        fn in_folder(repo_folder: &str) -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/41-project-memory");
            copy_tree(&fixture, &scratch.join("work")).expect("the fixture is copied");
            if repo_folder != REPO {
                scratch
                    .rename(format!("work/{REPO}"), format!("work/{repo_folder}"))
                    .expect("renamed");
            }
            for folder in ["home", "config", "state", "cache"] {
                scratch.make_dir(folder).expect("made");
            }
            let root = scratch
                .real_path()
                .expect("a real path")
                .join("work")
                .join(repo_folder);
            let key = root
                .to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let world = Self {
                scratch,
                key,
                repo: root,
            };
            let built = world.plain(&["build"]);
            assert_eq!(built.code, 0, "{}", built.stderr);
            world
        }

        fn unbuilt() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/41-project-memory");
            copy_tree(&fixture, &scratch.join("work")).expect("the fixture is copied");
            for folder in ["home", "config", "state", "cache"] {
                scratch.make_dir(folder).expect("made");
            }
            let repo = scratch
                .real_path()
                .expect("a real path")
                .join("work")
                .join(REPO);
            Self {
                scratch,
                key: String::new(),
                repo,
            }
        }

        fn folder(&self, account: &str) -> String {
            format!("home/{account}/projects/{}/memory", self.key)
        }

        fn note(&self, account: &str, name: &str, text: &str) {
            let folder = self.folder(account);
            self.scratch.make_dirs(&folder).expect("made");
            self.scratch
                .write(format!("{folder}/{name}"), text)
                .expect("written");
        }

        fn store_note(&self, name: &str, text: &str) {
            self.scratch.make_dirs(STORE).expect("made");
            self.scratch
                .write(format!("{STORE}/{name}"), text)
                .expect("written");
        }

        fn command(&self, program: Command, markers: &[(&str, &str)], args: &[&str]) -> Command {
            let mut command = program;
            command
                .args(args)
                .current_dir(&self.repo)
                .env_clear()
                .env("PATH", self.scratch.join("none"))
                .env("HOME", self.scratch.join("home"))
                .env("XDG_CONFIG_HOME", self.scratch.join("config"))
                .env("XDG_STATE_HOME", self.scratch.join("state"))
                .env("XDG_CACHE_HOME", self.scratch.join("cache"));
            command.envs(markers.iter().copied());
            command
        }

        fn finish(command: &mut Command) -> Run {
            let output = command.output().expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }

        /// `alz` with no terminal: standard input is closed.
        fn plain(&self, args: &[&str]) -> Run {
            let alz = Command::new(cargo_bin_cmd!("alz").get_program());
            let mut command = self.command(alz, &[], args);
            command.stdin(Stdio::null());
            Self::finish(&mut command)
        }

        /// `alz` on a pseudo-terminal that is its standard input and its standard error, as a
        /// person's terminal, with the agent-session `markers` set.
        fn on_terminal_with(&self, markers: &[(&str, &str)], args: &[&str]) -> Run {
            let alz = cargo_bin_cmd!("alz");
            let mut driver = Command::new(pty_run_executable().expect("the driver is built"));
            driver
                .args(["--deadline-ms", "60000", "--stderr-on-terminal", "--"])
                .arg(alz.get_program());
            let mut command = self.command(driver, markers, args);
            command.stdin(Stdio::null());
            Self::finish(&mut command)
        }

        fn migrate(&self, args: &[&str]) -> Run {
            let mut all = vec!["memory", "migrate"];
            all.extend_from_slice(args);
            self.on_terminal_with(&[], &all)
        }

        /// Dry run, then apply what it printed.
        fn apply(&self) -> Run {
            let dry = self.migrate(&[]);
            assert!(
                dry.stdout.contains("to apply:"),
                "{}{}",
                dry.stdout,
                dry.stderr
            );
            self.migrate(&["--apply", &digest_of(&dry.stdout)])
        }

        fn everything(&self) -> std::collections::BTreeMap<String, alz_test_support::Entry> {
            snapshot(self.scratch.path()).expect("a snapshot")
        }

        fn account_files(
            &self,
        ) -> Vec<std::collections::BTreeMap<String, alz_test_support::TreeFile>> {
            [".claude", ".claude-work", ".claude-alt"]
                .iter()
                .filter(|account| self.scratch.is_dir(format!("home/{account}")))
                .map(|account| {
                    read_tree(&self.scratch.join(format!("home/{account}"))).expect("read")
                })
                .collect()
        }
    }

    fn digest_of(stdout: &str) -> String {
        stdout
            .lines()
            .find_map(|line| line.strip_prefix("to apply: alz memory migrate --apply "))
            .expect("a line that ends the dry run")
            .to_owned()
    }

    fn from(account: &str, world: &World) -> String {
        format!("~/{account}/projects/{}/memory", world.key)
    }

    /// Spec §7.14 "Who may run it": no terminal, no run, and nothing is looked at: the scratch
    /// folder is the same afterwards and the store is not created.
    #[test]
    fn it_refuses_without_a_terminal_and_changes_nothing() {
        let world = World::new();
        world.note(".claude", "a.md", "a\n");
        let before = world.everything();
        let run = world.plain(&["memory", "migrate"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.contains("must be run by a person at a terminal")
                && run.stderr.contains("standard input is not a terminal"),
            "{}",
            run.stderr
        );
        assert_eq!(run.stdout, "");
        assert_eq!(world.everything(), before);
        assert!(!world.scratch.exists(STORE));
    }

    /// Spec §7.14 "Who may run it": each of the six markers refuses, the dry run included.
    #[test]
    fn it_refuses_inside_an_agent_session_for_each_marker() {
        let world = World::new();
        world.note(".claude", "a.md", "a\n");
        let before = world.everything();
        for marker in AgentSessionMarker::ALL {
            let run = world.on_terminal_with(&[(marker.name(), "")], &["memory", "migrate"]);
            assert_eq!(run.code, 1, "{}: {}", marker.name(), run.stderr);
            assert!(
                run.stderr.contains("an agent session is running here")
                    && run.stderr.contains(marker.name()),
                "{}: {}",
                marker.name(),
                run.stderr
            );
            assert_eq!(run.stdout, "", "{}", marker.name());
        }
        assert_eq!(world.everything(), before);
    }

    /// Spec §10: there is no `--yes`, and the argument of `--apply` is 12 hex digits.
    #[test]
    fn a_usage_error_exits_2_for_yes_and_for_a_bad_digest() {
        let world = World::new();
        for args in [
            vec!["memory", "migrate", "--yes"],
            vec!["memory", "migrate", "--apply", "xyz"],
            vec!["memory", "migrate", "--apply"],
        ] {
            let run = world.on_terminal_with(&[], &args);
            assert_eq!(run.code, 2, "{args:?}: {}", run.stderr);
            assert_eq!(run.stdout, "", "{args:?}");
            assert!(!run.stderr.is_empty(), "{args:?}");
        }
    }

    /// Spec §7.14 "Dry run, then apply": the dry run prints the key, each source folder and every
    /// entry with its action, ends with the command to apply, and writes nothing: the whole
    /// scratch folder, with modes and links, is the same afterwards.
    #[test]
    fn the_dry_run_lists_everything_and_writes_nothing() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.note(".claude", "MEMORY.md", "- [a](a.md)\n");
        world.note(".claude", "notes.txt", "not a note\n");
        world.note(".claude-work", "a.md", "alpha\n");
        world.note(".claude-work", "b.md", "beta\n");
        world.store_note("b.md", "other beta\n");
        let before = world.everything();
        let run = world.migrate(&[]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let digest = digest_of(&run.stdout);
        let lines: Vec<&str> = run.stdout.lines().collect();
        let claude = from(".claude", &world);
        let work = from(".claude-work", &world);
        assert_eq!(
            lines.first(),
            Some(&format!("memory migrate: {SHOWN_STORE} (dry run)").as_str())
        );
        assert_eq!(
            lines.get(1),
            Some(&format!("key: \"{}\"", world.key).as_str())
        );
        for expected in [
            format!("source: {claude}"),
            format!("source: {work}"),
            format!("copy \"a.md\" (from {claude})"),
            format!("skip \"notes.txt\" (from {claude}): not a note name"),
            format!("same \"a.md\" (from {work})"),
            "merge MEMORY.md: 2 lines added".to_owned(),
        ] {
            assert!(
                lines.contains(&expected.as_str()),
                "{expected}\n{}",
                run.stdout
            );
        }
        assert!(
            lines
                .iter()
                .any(|line| line.starts_with("keep both \"b.md\" as \"b.alz-")
                    && line.ends_with(&format!("(from {work})"))),
            "{}",
            run.stdout
        );
        assert_eq!(
            lines.last(),
            Some(&format!("to apply: alz memory migrate --apply {digest}").as_str())
        );
        assert_eq!(world.everything(), before);
    }

    /// Spec §7.14 "Dry run, then apply": a plan that is not the one printed is refused, the new
    /// plan is printed, and nothing changes.
    #[test]
    fn apply_with_a_wrong_digest_refuses_prints_the_new_plan_and_changes_nothing() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        let before = world.everything();
        let run = world.migrate(&["--apply", "000000000000"]);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr.contains("changed since the plan was printed"),
            "{}",
            run.stderr
        );
        assert!(
            run.stdout.contains("to apply: alz memory migrate --apply"),
            "{}",
            run.stdout
        );
        assert_eq!(world.everything(), before);
    }

    /// Spec §7.14: an applied run copies the notes with their provenance, merges the index under
    /// the store's lines, creates the store with mode 0700 and the files with mode 0600, and
    /// keeps a backup of the old index and a ledger of the files it added.
    #[test]
    fn apply_copies_merges_the_index_and_keeps_the_backup_and_the_ledger() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.note(".claude", "MEMORY.md", "- [a](a.md)\n- [b](b.md)\n");
        world.note(".claude-work", "b.md", "beta\n");
        world.store_note("MEMORY.md", "- [mine](mine.md)\n");
        world.store_note("mine.md", "mine\n");
        let run = world.apply();
        assert_eq!(run.code, 0, "{}", run.stderr);
        let claude = from(".claude", &world);
        assert!(
            run.stdout
                .contains(&format!("copy \"a.md\" (from {claude})")),
            "{}",
            run.stdout
        );
        assert!(run.stdout.contains("created 2 files"), "{}", run.stdout);
        let copied = world
            .scratch
            .read_text(format!("{STORE}/a.md"))
            .expect("read");
        assert!(copied.starts_with("---\nalz_migrated_from: '"), "{copied}");
        assert!(copied.contains("alz_source_sha256: "), "{copied}");
        assert!(copied.ends_with("alpha\n"), "{copied}");
        assert_eq!(
            world
                .scratch
                .read_text(format!("{STORE}/MEMORY.md"))
                .expect("read"),
            "- [mine](mine.md)\n- [a](a.md)\n- [b](b.md)\n"
        );
        assert_eq!(
            world
                .scratch
                .read_text(format!("{STORE}/mine.md"))
                .expect("read"),
            "mine\n"
        );
        assert_eq!(
            world.scratch.mode(format!("{STORE}/a.md")).expect("mode") & 0o777,
            0o600
        );
        assert_eq!(
            world.scratch.mode(format!("{STORE}/.alz")).expect("mode") & 0o777,
            0o700
        );
        let backups = world.scratch.list(format!("{STORE}/.alz/backup"));
        assert_eq!(backups.len(), 1, "{backups:?}");
        let backup = format!("{STORE}/.alz/backup/{}", backups[0]);
        assert_eq!(
            world
                .scratch
                .read_text(format!("{backup}/MEMORY.md"))
                .expect("read"),
            "- [mine](mine.md)\n"
        );
        let ledger = world
            .scratch
            .read_text(format!("{backup}/ledger.txt"))
            .expect("read");
        assert_eq!(
            ledger
                .lines()
                .map(|line| line.split('\t').next().unwrap_or(""))
                .collect::<Vec<_>>(),
            ["a.md", "b.md"]
        );
        assert!(ledger.contains(&format!("a.md\t{claude}/a.md")), "{ledger}");
        assert!(
            run.stdout
                .contains(&format!("backup: {SHOWN_STORE}.alz/backup/")),
            "{}",
            run.stdout
        );
        assert!(!world.scratch.exists(format!("{STORE}/.alz/lock")));
        assert!(
            run.stdout
                .lines()
                .last()
                .is_some_and(|line| line.starts_with("backup: "))
        );
    }

    /// Spec §7.14 "Dry run, then apply": a store that does not exist is created with its missing
    /// parent folders with mode 0700, and its files with mode 0600.
    #[test]
    fn a_missing_store_is_created_with_private_modes() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        assert_eq!(world.apply().code, 0);
        for folder in [
            "home/.local",
            "home/.local/share",
            "home/.local/share/agent-layerz",
            "home/.local/share/agent-layerz/memory",
            STORE,
            &format!("{STORE}/.alz/backup"),
        ] {
            assert_eq!(
                world.scratch.mode(folder).expect("mode") & 0o777,
                0o700,
                "{folder}"
            );
        }
        assert_eq!(
            world.scratch.mode(format!("{STORE}/a.md")).expect("mode") & 0o777,
            0o600
        );
    }

    /// Spec §7.14 "The plan": a name the store holds with other content is never overwritten; the
    /// note is kept under `<stem>.alz-<h>.md` and the index gets a line for it.
    #[test]
    fn a_name_clash_keeps_both_and_overwrites_nothing() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.store_note("a.md", "the store's own\n");
        let run = world.apply();
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            world
                .scratch
                .read_text(format!("{STORE}/a.md"))
                .expect("read"),
            "the store's own\n"
        );
        let kept: Vec<String> = world
            .scratch
            .list(STORE)
            .into_iter()
            .filter(|name| name.starts_with("a.alz-"))
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        let index = world
            .scratch
            .read_text(format!("{STORE}/MEMORY.md"))
            .expect("read");
        assert!(index.contains("(migrated copy)"), "{index}");
    }

    /// Spec §7.14 "The plan": names are compared as a file system that ignores case sees them, so
    /// `foo.md` clashes with a store's `Foo.md` and is kept under another name.
    #[test]
    fn a_case_variant_of_a_store_name_is_a_clash_and_nothing_is_overwritten() {
        let world = World::new();
        world.note(".claude", "foo.md", "lower\n");
        world.store_note("Foo.md", "upper\n");
        let run = world.apply();
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            world
                .scratch
                .read_text(format!("{STORE}/Foo.md"))
                .expect("read"),
            "upper\n"
        );
        assert!(
            world
                .scratch
                .list(STORE)
                .iter()
                .any(|name| name.starts_with("foo.alz-")),
            "{:?}",
            world.scratch.list(STORE)
        );
    }

    /// Spec §7.14 "Dry run, then apply": a file that appeared in the store since the plan was made
    /// is never overwritten. The store is changed between a dry run and `--apply`, which then
    /// plans again and refuses because the digest differs, writing nothing.
    #[test]
    fn a_file_that_appears_after_the_dry_run_stops_the_apply_and_is_kept() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        let dry = world.migrate(&[]);
        world.store_note("a.md", "appeared later\n");
        let before = world.everything();
        let run = world.migrate(&["--apply", &digest_of(&dry.stdout)]);
        assert_eq!(run.code, 1);
        assert_eq!(world.everything(), before);
        assert_eq!(
            world
                .scratch
                .read_text(format!("{STORE}/a.md"))
                .expect("read"),
            "appeared later\n"
        );
    }

    /// Spec §7.14 "Sources": folders with one real path are read once, under the first name, so a
    /// linked `projects/` is counted once.
    #[test]
    fn a_linked_projects_folder_is_counted_once() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.scratch.make_dirs("home/.claude-alt").expect("made");
        world
            .scratch
            .make_link("home/.claude-alt/projects", "../.claude/projects")
            .expect("linked");
        let run = world.migrate(&[]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stdout.matches("source: ").count(), 1, "{}", run.stdout);
        assert_eq!(
            run.stdout.matches("copy \"a.md\"").count(),
            1,
            "{}",
            run.stdout
        );
    }

    /// Spec §7.14 "Sources": a link in the memory folder is listed as skipped and never followed:
    /// what it points at never reaches the store.
    #[test]
    fn a_link_in_the_memory_folder_is_skipped_and_never_followed() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world
            .scratch
            .write("outside.md", "LINK-TARGET-MARKER\n")
            .expect("written");
        world
            .scratch
            .make_link(
                format!("{}/linked.md", world.folder(".claude")),
                world.scratch.join("outside.md"),
            )
            .expect("linked");
        let dry = world.migrate(&[]);
        assert!(dry.stdout.contains("skip \"linked.md\""), "{}", dry.stdout);
        assert!(dry.stdout.contains("a link"), "{}", dry.stdout);
        let run = world.migrate(&["--apply", &digest_of(&dry.stdout)]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(!world.scratch.exists(format!("{STORE}/linked.md")));
        let stored = read_tree(&world.scratch.join(STORE)).expect("read");
        assert!(
            stored
                .values()
                .all(|file| !String::from_utf8_lossy(&file.bytes).contains("LINK-TARGET-MARKER")),
            "the link's target reached the store"
        );
    }

    /// Spec §7.14 "Secrets": a note with a finding is skipped, named by the scan's rule and never
    /// its text, the rest is migrated, and the run exits 1, in the dry run and in the apply.
    #[test]
    fn a_secret_note_is_skipped_by_rule_without_its_text_and_the_run_exits_1() {
        let world = World::new();
        world.note(".claude", "good.md", "fine\n");
        world.note(".claude", "leak.md", &format!("token {TOKEN}\n"));
        let dry = world.migrate(&[]);
        assert_eq!(dry.code, 1, "{}", dry.stderr);
        assert!(dry.stdout.contains("skip \"leak.md\""), "{}", dry.stdout);
        assert!(dry.stdout.contains("secret finding: "), "{}", dry.stdout);
        let run = world.migrate(&["--apply", &digest_of(&dry.stdout)]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        for text in [&dry.stdout, &dry.stderr, &run.stdout, &run.stderr] {
            assert!(!text.contains(TOKEN), "the secret was printed");
        }
        assert!(world.scratch.exists(format!("{STORE}/good.md")));
        assert!(!world.scratch.exists(format!("{STORE}/leak.md")));
        let stored = read_tree(&world.scratch.join(STORE)).expect("read");
        assert!(
            stored
                .values()
                .all(|file| !String::from_utf8_lossy(&file.bytes).contains(TOKEN))
        );
    }

    /// Spec §7.14 "Dry run, then apply": a second run plans nothing, writes nothing and takes no
    /// backup, whether it is a dry run or an apply.
    #[test]
    fn a_second_run_writes_nothing_and_takes_no_backup() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.note(".claude", "MEMORY.md", "- [a](a.md)\n");
        assert_eq!(world.apply().code, 0);
        let before = world.everything();
        let files = read_tree(&world.scratch.join(STORE)).expect("read");
        let again = world.migrate(&[]);
        assert_eq!(again.code, 0, "{}", again.stderr);
        assert!(
            again.stdout.contains("nothing to migrate"),
            "{}",
            again.stdout
        );
        assert!(!again.stdout.contains("to apply:"), "{}", again.stdout);
        assert_eq!(world.everything(), before);
        assert_eq!(read_tree(&world.scratch.join(STORE)).expect("read"), files);
        assert_eq!(world.scratch.list(format!("{STORE}/.alz/backup")).len(), 1);
    }

    /// Spec §7.14: no `memory.id`, no store: the command refuses and changes nothing.
    #[test]
    fn without_memory_id_it_refuses() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world
            .scratch
            .write(
                format!("work/{REPO}/layer.yaml"),
                "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\n",
            )
            .expect("written");
        let before = world.everything();
        let run = world.migrate(&[]);
        assert_eq!(run.code, 1);
        assert!(run.stderr.contains("memory.id"), "{}", run.stderr);
        assert_eq!(run.stdout, "");
        assert_eq!(world.everything(), before);
    }

    /// Spec §7.13 "No fetch on resolve": the stack is read from the cache alone, so a repository
    /// that was never built says to run `alz build`.
    #[test]
    fn a_cache_miss_says_to_run_alz_build() {
        let world = World::unbuilt();
        let run = world.migrate(&[]);
        assert_eq!(run.code, 1);
        assert!(run.stderr.contains("run alz build"), "{}", run.stderr);
    }

    /// Spec §7.14 "Sources": a key alz cannot name refuses and names the manual procedure.
    #[test]
    fn a_key_that_cannot_be_named_refuses_and_names_the_manual_procedure() {
        let world = World::in_folder(&"x".repeat(210));
        let run = world.migrate(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.contains("by hand") && run.stderr.contains("README"),
            "{}",
            run.stderr
        );
        assert_eq!(run.stdout, "");
    }

    /// Spec §9.1: a store whose real path lies in an account folder is refused before anything is
    /// written.
    #[test]
    fn a_store_inside_an_account_folder_is_refused() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world
            .scratch
            .make_dirs("home/.claude-work/dotlocal")
            .expect("made");
        world
            .scratch
            .make_link("home/.local", ".claude-work/dotlocal")
            .expect("linked");
        let before = world.everything();
        let dry = world.migrate(&[]);
        assert_eq!(dry.code, 1, "{}", dry.stderr);
        assert!(
            dry.stderr.contains("inside an account folder"),
            "{}",
            dry.stderr
        );
        assert_eq!(world.everything(), before);
    }

    /// Spec §7.14 "Sources", §9.1: a folder named like an account that links to the blocked folder
    /// is no account folder, so the command lists no source there and copies nothing from it.
    #[test]
    fn a_link_to_the_blocked_folder_is_not_a_source() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.note(".claude-alz-blocked", "blocked.md", "blocked\n");
        world
            .scratch
            .make_link("home/.claude-x", ".claude-alz-blocked")
            .expect("linked");
        let dry = world.migrate(&[]);
        assert_eq!(dry.code, 0, "{}", dry.stderr);
        assert_eq!(dry.stdout.matches("source: ").count(), 1, "{}", dry.stdout);
        assert!(
            !dry.stdout.contains("claude-x") && !dry.stdout.contains("blocked"),
            "{}",
            dry.stdout
        );
        assert_eq!(world.migrate(&["--apply", &digest_of(&dry.stdout)]).code, 0);
        assert!(!world.scratch.exists(format!("{STORE}/blocked.md")));
    }

    /// Spec §7.14 "Sources" (N9): with mise active, a `CLAUDE_CONFIG_DIR` inside the repository is
    /// not an account folder the command reads: it refuses, and the store is not created. The
    /// `XDG_*` variables are the defaults here, so the refusal is the repository's own.
    #[test]
    fn a_config_dir_inside_the_repository_under_mise_is_refused_and_creates_no_store() {
        let world = World::new();
        let fake = world.repo.join("fake");
        let memory = fake.join(format!("projects/{}/memory", world.key));
        std::fs::create_dir_all(&memory).expect("made");
        std::fs::write(memory.join("a.md"), "alpha\n").expect("written");
        copy_tree(
            &world.scratch.join("cache"),
            &world.scratch.join("home/.cache"),
        )
        .expect("the cache is copied to where it is looked for by default");
        let home = world.scratch.join("home");
        let [config, state, cache] = [".config", ".local/state", ".cache"]
            .map(|folder| home.join(folder).to_string_lossy().into_owned());
        let fake = fake.to_string_lossy().into_owned();
        let before = world.everything();
        let run = world.on_terminal_with(
            &[
                ("__MISE_DIFF", "x"),
                ("CLAUDE_CONFIG_DIR", fake.as_str()),
                ("XDG_CONFIG_HOME", config.as_str()),
                ("XDG_STATE_HOME", state.as_str()),
                ("XDG_CACHE_HOME", cache.as_str()),
            ],
            &["memory", "migrate"],
        );
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.contains("lies inside an account folder"),
            "{}",
            run.stderr
        );
        assert_eq!(run.stdout, "");
        assert!(!world.scratch.exists(STORE));
        assert_eq!(world.everything(), before);
    }

    /// Spec §7.14 "The key" (N5): a `CLAUDE_CODE_PROJECT_DIR_NAME` with an invisible format
    /// character is not one path component, so the command refuses and names the manual steps.
    #[test]
    fn a_key_override_with_a_format_character_is_refused() {
        let world = World::new();
        let run = world.on_terminal_with(
            &[("CLAUDE_CODE_PROJECT_DIR_NAME", "a\u{200b}b")],
            &["memory", "migrate"],
        );
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(run.stderr.contains("by hand"), "{}", run.stderr);
        assert_eq!(run.stdout, "");
    }

    /// Spec §7.14, §9.1: nothing in an account folder is changed by a dry run or an apply: every
    /// file keeps its bytes and its mode, and no file or folder is added or removed.
    #[test]
    fn nothing_in_an_account_folder_is_changed() {
        let world = World::new();
        world.note(".claude", "a.md", "alpha\n");
        world.note(".claude-work", "b.md", "beta\n");
        let accounts = || {
            [".claude", ".claude-work"].map(|account| {
                snapshot(&world.scratch.join(format!("home/{account}"))).expect("snapshot")
            })
        };
        let before = (accounts(), world.account_files());
        assert_eq!(world.apply().code, 0);
        assert_eq!((accounts(), world.account_files()), before);
    }
}
