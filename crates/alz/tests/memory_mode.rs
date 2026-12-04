//! The memory mode at the command line (spec §7.14 "Memory mode", "Reading the settings files",
//! §10 `alz memory use`, §10.3 `alz doctor` and `alz ls`, decision-52), against
//! `fixtures/41-project-memory/repo-no-client`, whose store is
//! `~/.local/share/agent-layerz/memory/_/billing-api/`. The fixture is copied into a scratch
//! folder for each run, each run has its own `HOME`, and the real `~/.claude*` is never touched.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_io::EnvSnapshot;
    use alz_test_support::{ScratchDir, copy_tree, snapshot};
    // Used only by the tests that need Unix (TASK-175.11).
    #[cfg(unix)]
    use alz_test_support::running_as_root;
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const REPO: &str = "repo-no-client";
    const STORE: &str = "home/.local/share/agent-layerz/memory/_/billing-api";
    const LOCAL: &str = "work/repo-no-client/.claude/settings.local.json";
    const MEMORY_MIGRATE: &str = "[memory-migrate]";
    const ACCOUNT_WARNING: &str = "warning: memory mode is account: Claude keeps this repository's memory in the folder of the account it runs on, so switching accounts starts from that account's notes; alz memory use project";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    fn world_path(scratch: &ScratchDir) -> OsString {
        scratch.join("bin").into_os_string()
    }

    struct World {
        scratch: ScratchDir,
        key: String,
        /// The `PATH` of every run: a folder with no tool, or the real one once `with_git` asks.
        path: std::cell::RefCell<OsString>,
    }

    impl World {
        /// The fixture, built once, so `.claude/settings.json` holds the store.
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/41-project-memory");
            copy_tree(&fixture, &scratch.join("work")).expect("the fixture is copied");
            for folder in ["home", "config", "state", "cache", "bin"] {
                scratch.make_dir(folder).expect("made");
            }
            let real = scratch.real_path().expect("a real path");
            let key = real
                .join("work")
                .join(REPO)
                .to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            let path = std::cell::RefCell::new(world_path(&scratch));
            let world = Self { scratch, key, path };
            assert_eq!(world.alz(&["build"], &[]).code, 0);
            world
        }

        fn repo(&self) -> PathBuf {
            self.scratch.join("work").join(REPO)
        }

        fn local(&self, text: &str) {
            self.scratch
                .make_dirs("work/repo-no-client/.claude")
                .expect("made");
            self.scratch.write(LOCAL, text).expect("written");
        }

        /// Lets the runs find the real `git`; `ALZ_CLAUDE_BIN` keeps doctor from running a real
        /// `claude`.
        fn with_git(&self) {
            *self.path.borrow_mut() = EnvSnapshot::capture()
                .vars()
                .get("PATH")
                .expect("PATH is set")
                .to_owned();
        }

        fn git(&self, arguments: &[&str]) {
            let output = Command::new("git")
                .current_dir(self.repo())
                .env_clear()
                .env("PATH", &*self.path.borrow())
                .env("HOME", self.scratch.join("home"))
                .args(arguments)
                .output()
                .expect("git runs");
            assert!(output.status.success(), "git {arguments:?}");
        }

        fn alz(&self, arguments: &[&str], extra: &[(&str, &str)]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            alz.current_dir(self.repo())
                .env_clear()
                .env("PATH", &*self.path.borrow())
                .env("ALZ_CLAUDE_BIN", self.scratch.join("no-such-claude"))
                .env("HOME", self.scratch.join("home"))
                .env("XDG_CONFIG_HOME", self.scratch.join("config"))
                .env("XDG_STATE_HOME", self.scratch.join("state"))
                .env("XDG_CACHE_HOME", self.scratch.join("cache"))
                .timeout(Duration::from_secs(60))
                .args(arguments);
            for (name, value) in extra {
                alz.env(name, value);
            }
            let output = alz.output().expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }

        fn note(&self, folder: &str, name: &str) {
            self.scratch.make_dirs(folder).expect("made");
            self.scratch
                .write(format!("{folder}/{name}"), "a note\n")
                .expect("written");
        }

        fn account_note(&self, account: &str, name: &str) {
            self.note(
                &format!("home/{account}/projects/{}/memory", self.key),
                name,
            );
        }

        fn mode_line(&self, extra: &[(&str, &str)]) -> String {
            let run = self.alz(&["doctor"], extra);
            run.stdout
                .lines()
                .find(|line| line.starts_with("memory mode: "))
                .unwrap_or("(no memory mode line)")
                .to_owned()
        }
    }

    /// Spec §7.14 "Memory mode": each mode and its source, in `alz doctor` and in the `mode` row
    /// of `alz ls`; an empty local value is account mode, and the environment variable outranks
    /// the keys. The line is no problem: doctor exits 0.
    #[test]
    fn doctor_and_ls_show_each_mode_and_its_source() {
        let world = World::new();
        let listed = world.alz(&["ls"], &[]);
        assert!(
            listed.stdout.ends_with(&format!(
                "memory (2)\n  {:<28} ~/.local/share/agent-layerz/memory/_/billing-api/\n  {:<28} project (memory.id)\n",
                "store", "mode"
            )),
            "{}",
            listed.stdout
        );
        assert_eq!(world.mode_line(&[]), "memory mode: project (memory.id)");
        let cases = [
            (
                r#"{"autoMemoryDirectory": ""}"#,
                "account (.claude/settings.local.json)",
            ),
            (
                r#"{"autoMemoryDirectory": "relative/x"}"#,
                "account (.claude/settings.local.json)",
            ),
            (
                r#"{"autoMemoryDirectory": "~/.claude-work/projects/x/memory/"}"#,
                "other folder ~/.claude-work/projects/x/memory/ (.claude/settings.local.json)",
            ),
            (
                r#"{"autoMemoryDirectory": "~/.local/share/agent-layerz/memory/_/billing-api"}"#,
                "project (.claude/settings.local.json)",
            ),
            (
                r#"{"autoMemoryEnabled": false}"#,
                "off (.claude/settings.local.json)",
            ),
            ("{}", "project (memory.id)"),
        ];
        for (local, expected) in cases {
            world.local(local);
            let doctor = world.alz(&["doctor"], &[]);
            assert_eq!(doctor.code, 0, "{local}: {}", doctor.stdout);
            assert!(
                doctor
                    .stdout
                    .contains(&format!("\nmemory mode: {expected}\n")),
                "{local}: {}",
                doctor.stdout
            );
            let listed = world.alz(&["ls"], &[]);
            assert!(
                listed
                    .stdout
                    .contains(&format!("  {:<28} {expected}\n", "mode")),
                "{local}: {}",
                listed.stdout
            );
        }
        world.local("{}");
        assert_eq!(
            world.mode_line(&[("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1")]),
            "memory mode: off (CLAUDE_CODE_DISABLE_AUTO_MEMORY in this shell)"
        );
        assert_eq!(
            world.mode_line(&[("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "0")]),
            "memory mode: project (memory.id)"
        );
    }

    /// Spec §7.14 "Memory mode": account mode warns that switching accounts starts from that
    /// account's notes, in doctor and in ls; project mode does not.
    #[test]
    fn account_mode_warns_that_switching_accounts_loses_that_memory() {
        let world = World::new();
        assert!(!world.alz(&["doctor"], &[]).stdout.contains(ACCOUNT_WARNING));
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        let doctor = world.alz(&["doctor"], &[]);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert!(
            doctor.stdout.contains(&format!(
                "memory mode: account (.claude/settings.local.json)\n{ACCOUNT_WARNING}\n"
            )),
            "{}",
            doctor.stdout
        );
        let listed = world.alz(&["ls"], &[]);
        assert!(
            listed.stdout.ends_with(&format!("{ACCOUNT_WARNING}\n")),
            "{}",
            listed.stdout
        );
    }

    /// Spec §7.14 "Detecting unmigrated memory" and "Memory mode": in account mode `alz build` and
    /// `alz doctor` do not give `memory-migrate`, because the account folder holds the live memory;
    /// doctor notes the store's notes the active account lacks instead. In project mode both warn.
    #[test]
    fn account_mode_drops_memory_migrate_and_notes_what_the_account_lacks() {
        let world = World::new();
        world.account_note(".claude", "a.md");
        world.note(STORE, "kept.md");
        world.note(STORE, "only-in-store.md");
        world.account_note(".claude", "kept.md");
        let project = world.alz(&["build"], &[]);
        assert!(
            project.stderr.contains(MEMORY_MIGRATE),
            "{}",
            project.stderr
        );
        assert!(
            world.alz(&["doctor"], &[]).stdout.contains(MEMORY_MIGRATE),
            "memory-migrate in project mode"
        );
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        let build = world.alz(&["build"], &[]);
        assert_eq!((build.code, build.stderr.as_str()), (0, ""));
        let doctor = world.alz(&["doctor"], &[]);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert!(!doctor.stdout.contains(MEMORY_MIGRATE), "{}", doctor.stdout);
        assert!(
            doctor.stdout.contains(&format!(
                "note: 1 note in the project store is not in ~/.claude/projects/{}/memory/\n",
                world.key
            )),
            "{}",
            doctor.stdout
        );
        // Nothing missing, nothing to note.
        world.account_note(".claude", "only-in-store.md");
        assert!(
            !world.alz(&["doctor"], &[]).stdout.contains("note: "),
            "no note when the account holds every name"
        );
    }

    /// Spec §7.14 "Memory mode": `alz memory use account` prints the exact line and `alz memory
    /// use project` the key to remove, says whether the file exists and is tracked, and writes
    /// nothing: the whole tree, the home folder and the state folder, is the same afterwards.
    #[test]
    fn memory_use_prints_the_line_and_writes_nothing() {
        let world = World::new();
        world.with_git();
        world.git(&["init", "-q"]);
        let before = snapshot(world.scratch.path()).expect("the tree is read");
        let account = world.alz(&["memory", "use", "account"], &[]);
        assert_eq!(account.code, 0, "{}", account.stderr);
        assert_eq!(account.stderr, "");
        assert!(
            account
                .stdout
                .starts_with("memory use account: alz writes nothing\n"),
            "{}",
            account.stdout
        );
        assert!(
            account
                .stdout
                .contains("file: .claude/settings.local.json (does not exist)\n"),
            "{}",
            account.stdout
        );
        assert!(
            account.stdout.contains(
                "add this line to the top-level JSON object of .claude/settings.local.json:\n  \"autoMemoryDirectory\": \"\"\n"
            ),
            "{}",
            account.stdout
        );
        let project = world.alz(&["memory", "use", "project"], &[]);
        assert_eq!(project.code, 0, "{}", project.stderr);
        assert!(
            project.stdout.contains(
                "remove the key \"autoMemoryDirectory\" from the top-level JSON object of .claude/settings.local.json\n"
            ),
            "{}",
            project.stdout
        );
        assert_eq!(
            snapshot(world.scratch.path()).expect("the tree is read"),
            before
        );
        // With the file there, the same holds and the state of the file is told.
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        let before = snapshot(world.scratch.path()).expect("the tree is read");
        let present = world.alz(&["memory", "use", "project"], &[]);
        assert!(
            present
                .stdout
                .contains("file: .claude/settings.local.json (exists, not tracked by git)\n"),
            "{}",
            present.stdout
        );
        assert!(
            present
                .stdout
                .contains("memory mode: account (.claude/settings.local.json)\n"),
            "{}",
            present.stdout
        );
        assert_eq!(
            snapshot(world.scratch.path()).expect("the tree is read"),
            before
        );
    }

    /// Spec §10 `alz memory use`: without `memory.id` it says that Claude already keeps the memory
    /// per account, prints nothing on standard output and exits 1; a usage error exits 2.
    #[test]
    fn memory_use_refuses_without_memory_id_and_a_usage_error_exits_2() {
        let world = World::new();
        world
            .scratch
            .write(
                "work/repo-no-client/layer.yaml",
                "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\n",
            )
            .expect("written");
        let before = snapshot(world.scratch.path()).expect("the tree is read");
        let run = world.alz(&["memory", "use", "account"], &[]);
        assert_eq!(run.code, 1);
        assert_eq!(run.stdout, "");
        assert!(
            run.stderr.starts_with("error [memory-use] "),
            "{}",
            run.stderr
        );
        assert!(run.stderr.contains("sets no memory.id"), "{}", run.stderr);
        assert_eq!(
            snapshot(world.scratch.path()).expect("the tree is read"),
            before
        );
        let usage = world.alz(&["memory", "use", "both"], &[]);
        assert_eq!(usage.code, 2);
        assert_eq!(usage.stdout, "");
        assert_ne!(usage.stderr, "");
    }

    /// Spec §7.14 "Memory mode": a `.claude/settings.local.json` that git tracks and that sets a
    /// memory key is warned about by doctor and by `alz memory use`; one that is not tracked, or
    /// tracked without a memory key, is not. Neither is a problem.
    #[test]
    fn a_tracked_local_file_that_sets_a_memory_key_warns() {
        let world = World::new();
        world.with_git();
        world.git(&["init", "-q"]);
        let warning = "warning: .claude/settings.local.json is tracked by git, so its memory setting applies to every clone";
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        assert!(!world.alz(&["doctor"], &[]).stdout.contains(warning));
        world.git(&["add", "-f", ".claude/settings.local.json"]);
        let doctor = world.alz(&["doctor"], &[]);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert!(
            doctor.stdout.contains(&format!("{warning}\n")),
            "{}",
            doctor.stdout
        );
        let used = world.alz(&["memory", "use", "project"], &[]);
        assert!(
            used.stdout.contains("(exists, tracked by git)"),
            "{}",
            used.stdout
        );
        assert!(used.stdout.contains(warning), "{}", used.stdout);
        world.local(r#"{"permissions": {"allow": []}}"#);
        assert!(!world.alz(&["doctor"], &[]).stdout.contains(warning));
    }

    /// Spec §9.4 "Git subprocesses" (index-reading calls): the repository's `.git/config` is
    /// untrusted, and git runs `core.fsmonitor` when it reads the index, so the call that asks
    /// whether the local file is tracked turns it off. A hook that writes a marker never runs, in
    /// `alz doctor` or in `alz memory use`, and the answer is still right.
    // Unix only: executable shell scripts (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn asking_whether_the_local_file_is_tracked_never_runs_the_fsmonitor_of_the_repository() {
        let world = World::new();
        world.with_git();
        world.git(&["init", "-q"]);
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        world.git(&["add", "-f", ".claude/settings.local.json"]);
        let marker = world
            .scratch
            .real_path()
            .expect("a real path")
            .join("fsmonitor-ran");
        world
            .scratch
            .write_executable(
                "hook.sh",
                format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display()),
            )
            .expect("written");
        let hook = world
            .scratch
            .real_path()
            .expect("a real path")
            .join("hook.sh");
        world.git(&["config", "core.fsmonitor", &hook.display().to_string()]);
        let warning = "is tracked by git, so its memory setting applies to every clone";
        let doctor = world.alz(&["doctor"], &[]);
        assert!(doctor.stdout.contains(warning), "{}", doctor.stdout);
        let used = world.alz(&["memory", "use", "account"], &[]);
        assert!(
            used.stdout.contains("(exists, tracked by git)"),
            "{}",
            used.stdout
        );
        assert!(
            !world.scratch.exists("fsmonitor-ran"),
            "git ran the fsmonitor hook of the repository"
        );
    }

    /// Spec §7.14 "Reading the settings files": a local file that is not JSON, or that sets a key
    /// with a value of the wrong type, is ignored whole as Claude ignores it: the mode is what the
    /// rest says, doctor and `memory use` say so, and nothing fails.
    #[test]
    fn a_malformed_or_wrongly_typed_settings_file_is_ignored_and_said_so() {
        let world = World::new();
        for (text, why) in [
            ("{\"autoMemoryDirectory\": ", "is not valid JSON"),
            (r#"{"autoMemoryDirectory": "",}"#, "is not valid JSON"),
            ("[]", "is not a JSON object"),
            (
                r#"{"autoMemoryDirectory": 5, "autoMemoryEnabled": false}"#,
                "sets autoMemoryDirectory to something other than a string",
            ),
            (
                r#"{"autoMemoryEnabled": null, "autoMemoryDirectory": ""}"#,
                "sets autoMemoryEnabled to something other than true or false",
            ),
        ] {
            world.local(text);
            let doctor = world.alz(&["doctor"], &[]);
            assert_eq!(doctor.code, 0, "{text}: {}", doctor.stdout);
            assert!(
                doctor.stdout.contains(&format!(
                    "memory mode: project (memory.id)\nnote: .claude/settings.local.json {why}; Claude ignores the whole file"
                )),
                "{text}: {}",
                doctor.stdout
            );
            let used = world.alz(&["memory", "use", "account"], &[]);
            assert_eq!(used.code, 0, "{text}: {}", used.stderr);
            assert!(
                used.stdout
                    .contains(&format!("the file {why}, so Claude ignores it whole")),
                "{text}: {}",
                used.stdout
            );
        }
    }

    /// Spec §7.14 "Reading the settings files": a `.claude/settings.local.json` that is a link is
    /// never followed: the mode is unknown with the reason, the link's target is not applied, and
    /// `alz memory use` still prints the line. A folder or a pipe there is not read either.
    // Unix only: FIFOs (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_link_as_the_local_file_is_never_followed() {
        let world = World::new();
        world
            .scratch
            .write("elsewhere.json", r#"{"autoMemoryDirectory": ""}"#)
            .expect("written");
        world
            .scratch
            .make_dirs("work/repo-no-client/.claude")
            .expect("made");
        world
            .scratch
            .make_link(
                LOCAL,
                world
                    .scratch
                    .real_path()
                    .expect("a real path")
                    .join("elsewhere.json"),
            )
            .expect("linked");
        let doctor = world.alz(&["doctor"], &[]);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert!(
            doctor.stdout.contains(
                "memory mode: unknown (.claude/settings.local.json is a link, which alz does not follow)\n"
            ),
            "{}",
            doctor.stdout
        );
        assert!(!doctor.stdout.contains(ACCOUNT_WARNING));
        // `alz build` does not take the unknown mode for account mode.
        let build = world.alz(&["build"], &[]);
        assert_eq!(build.code, 0, "{}", build.stderr);
        let used = world.alz(&["memory", "use", "account"], &[]);
        assert_eq!(used.code, 0, "{}", used.stderr);
        assert!(
            used.stdout.contains(
                "alz could not check the key: the file is a link, which alz does not follow"
            ),
            "{}",
            used.stdout
        );
        assert!(
            used.stdout.contains("  \"autoMemoryDirectory\": \"\"\n"),
            "{}",
            used.stdout
        );
        world.scratch.remove_file(LOCAL).expect("removed");
        world.scratch.make_dir(LOCAL).expect("a folder");
        assert!(
            world.mode_line(&[]).starts_with(
                "memory mode: unknown (.claude/settings.local.json is not a regular file"
            ),
            "{}",
            world.mode_line(&[])
        );
        world.scratch.remove_tree(LOCAL).expect("removed");
        world.scratch.make_fifo(LOCAL).expect("a pipe");
        assert!(
            world.mode_line(&[]).starts_with(
                "memory mode: unknown (.claude/settings.local.json is not a regular file"
            ),
            "a pipe is not opened"
        );
    }

    /// Spec §7.14 "Reading the settings files": a key repeated in an object makes the local file
    /// unreadable, because alz's strict JSON reading does not choose between the two values.
    #[test]
    fn a_repeated_key_makes_the_local_file_unreadable_and_the_mode_unknown() {
        let world = World::new();
        world.local(r#"{"autoMemoryDirectory": "~/x/", "autoMemoryDirectory": ""}"#);
        assert_eq!(
            world.mode_line(&[]),
            "memory mode: unknown (.claude/settings.local.json repeats a key, which alz does not accept)"
        );
    }

    /// Spec §7.14 "Reading the settings files": a local file longer than 1 MiB is not read.
    #[test]
    fn a_local_file_over_one_mebibyte_is_not_read() {
        let world = World::new();
        let padding = " ".repeat(1024 * 1024);
        world.local(&format!(r#"{{"autoMemoryDirectory": ""{padding}}}"#));
        assert_eq!(
            world.mode_line(&[]),
            "memory mode: unknown (.claude/settings.local.json is larger than 1 MiB)"
        );
    }

    /// Spec §7.14 "Detecting unmigrated memory", §10.3: `alz check` never reads the local file:
    /// with a file that is a link, malformed or setting account mode, its output is the same, and
    /// the Stop hook that runs it stays quiet.
    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn check_never_reads_the_local_file() {
        let world = World::new();
        let baseline = world.alz(&["check"], &[]);
        assert_eq!((baseline.code, baseline.stderr.as_str()), (0, ""));
        for text in [
            "{",
            r#"{"autoMemoryDirectory": ""}"#,
            r#"{"autoMemoryEnabled": false}"#,
        ] {
            world.local(text);
            let run = world.alz(&["check"], &[]);
            assert_eq!(
                (run.code, run.stdout.as_str(), run.stderr.as_str()),
                (baseline.code, baseline.stdout.as_str(), ""),
                "{text}"
            );
            assert!(!run.stdout.contains("memory mode"), "{}", run.stdout);
        }
        world.scratch.remove_file(LOCAL).expect("removed");
        world
            .scratch
            .make_link(LOCAL, world.scratch.join("missing"))
            .expect("a link that leads nowhere");
        let run = world.alz(&["check"], &[]);
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (0, baseline.stdout.as_str(), "")
        );
        // A file nobody may read: doctor cannot read it, `check` does not try and says the same.
        world.scratch.remove_file(LOCAL).expect("removed");
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        world.scratch.set_mode(LOCAL, 0).expect("mode 000");
        if !running_as_root() {
            assert_eq!(
                world.mode_line(&[]),
                "memory mode: unknown (.claude/settings.local.json cannot be read)"
            );
        }
        let run = world.alz(&["check"], &[]);
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (0, baseline.stdout.as_str(), "")
        );
        world.scratch.set_mode(LOCAL, 0o644).expect("mode 644");
    }

    /// Spec §7.14 "Detecting unmigrated memory": `alz build` decides whether `memory-migrate`
    /// applies with the committed `.claude/settings.json` it writes, not with the one on disk
    /// before the write: a stale committed file that says account mode does not silence it.
    #[test]
    fn build_decides_memory_migrate_from_the_settings_it_writes() {
        let world = World::new();
        world.account_note(".claude", "a.md");
        world
            .scratch
            .write(
                "work/repo-no-client/.claude/settings.json",
                "{\n  \"autoMemoryDirectory\": \"\"\n}\n",
            )
            .expect("written");
        // The hand-edited file is a collision, so the build stops; the warning is still given,
        // because the decision is made from the rendered settings.
        let build = world.alz(&["build"], &[]);
        assert!(build.stderr.contains(MEMORY_MIGRATE), "{}", build.stderr);
    }

    /// Spec §7.14 "Reading the settings files": a committed file whose content was not read leaves
    /// the mode unknown (the store is not assumed), and one Claude ignores whole holds nothing.
    #[test]
    fn an_unreadable_or_ignored_committed_file_does_not_assume_the_store() {
        let world = World::new();
        let committed = "work/repo-no-client/.claude/settings.json";
        world.scratch.remove_file(committed).expect("removed");
        world
            .scratch
            .make_link(committed, world.scratch.join("elsewhere.json"))
            .expect("linked");
        assert_eq!(
            world.mode_line(&[]),
            "memory mode: unknown (.claude/settings.json is a link, which alz does not follow)"
        );
        world.scratch.remove_file(committed).expect("removed");
        world.scratch.write(committed, "{").expect("written");
        assert_eq!(
            world.mode_line(&[]),
            "memory mode: account (no autoMemoryDirectory is set)"
        );
    }

    /// Spec §7.14 "Reading the settings files": what JavaScript's `JSON.parse` reads and alz's
    /// strict reading refuses (a lone surrogate, a number out of range, nesting beyond 127, bytes
    /// that are not UTF-8) was not observed to be ignored by Claude, so the mode is unknown, not
    /// the mode of a file that is ignored; plain syntax errors are the ones observed.
    #[test]
    fn what_claude_may_read_and_alz_refuses_leaves_the_mode_unknown() {
        let world = World::new();
        let unknown = "memory mode: unknown (.claude/settings.local.json holds something alz's strict JSON reading refuses and Claude may accept)";
        for text in [
            r#"{"autoMemoryDirectory": "", "x": "\ud800"}"#.to_owned(),
            r#"{"autoMemoryDirectory": "", "x": 1e400}"#.to_owned(),
            format!(
                r#"{{"autoMemoryDirectory": "", "x": {}{}}}"#,
                "[".repeat(128),
                "]".repeat(128)
            ),
        ] {
            world.local(&text);
            assert_eq!(world.mode_line(&[]), unknown, "{text:.60}");
        }
        world
            .scratch
            .write(LOCAL, b"{\"autoMemoryDirectory\": \"\", \"x\": \"\xff\"}")
            .expect("written");
        assert_eq!(world.mode_line(&[]), unknown, "bytes that are not UTF-8");
        world.local("{\"autoMemoryDirectory\": \"\",}");
        assert_eq!(world.mode_line(&[]), "memory mode: project (memory.id)");
    }

    /// Spec §7.14 "Memory mode": in a linked worktree `alz memory use` names the main checkout's
    /// file, not the worktree's, as the one to edit.
    #[test]
    fn memory_use_in_a_linked_worktree_names_the_main_checkouts_file() {
        let world = World::new();
        world
            .scratch
            .write(
                "work/repo-no-client/.git",
                "gitdir: /somewhere/main/.git/worktrees/feature\n",
            )
            .expect("written");
        let used = world.alz(&["memory", "use", "account"], &[]);
        assert_eq!(used.code, 0, "{}", used.stderr);
        assert!(
            used.stdout
                .contains("at the root of the main checkout (not in this worktree"),
            "{}",
            used.stdout
        );
        assert!(
            used.stdout.contains("memory mode: unknown (.claude/settings.local.json is read by Claude at the main checkout's root"),
            "{}",
            used.stdout
        );
    }

    /// Spec §7.14: a repository without `memory.id` has no mode: doctor and ls show none, and a
    /// local file there changes nothing.
    #[test]
    fn without_memory_id_no_mode_is_shown() {
        let world = World::new();
        world
            .scratch
            .write(
                "work/repo-no-client/layer.yaml",
                "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\n",
            )
            .expect("written");
        world.local(r#"{"autoMemoryDirectory": ""}"#);
        let doctor = world.alz(&["doctor"], &[]);
        assert!(!doctor.stdout.contains("memory mode"), "{}", doctor.stdout);
        assert!(!world.alz(&["ls"], &[]).stdout.contains("memory ("));
    }
}
