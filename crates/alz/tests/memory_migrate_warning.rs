//! The warning `memory-migrate` of `alz build` and `alz doctor` (spec §7.14 "Detecting unmigrated
//! memory", §10.1, §10.3, §9.1), against `fixtures/41-project-memory` (`repo-no-client`, whose
//! store is `~/.local/share/agent-layerz/memory/_/billing-api/`). The fixture is copied into a
//! scratch folder for each run; each run has its own `HOME` and `XDG_*` folders, and the real
//! `~/.claude*` is never touched.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_test_support::{ScratchDir, copy_tree};
    // Used only by the tests that need Unix (TASK-175.11).
    #[cfg(unix)]
    use alz_test_support::{running_as_root, snapshot};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const STORE: &str = "home/.local/share/agent-layerz/memory/_/billing-api";
    const REPO: &str = "repo-no-client";
    const WARNING: &str = "warning [memory-migrate] layer.yaml:";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    struct World {
        scratch: ScratchDir,
        key: String,
    }

    impl World {
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/41-project-memory");
            copy_tree(&fixture, &scratch.join("work")).expect("the fixture is copied");
            for folder in ["home", "config", "state", "cache"] {
                scratch.make_dir(folder).expect("made");
            }
            let root = scratch
                .real_path()
                .expect("a real path")
                .join("work")
                .join(REPO);
            let key = root
                .to_string_lossy()
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
                .collect();
            Self { scratch, key }
        }

        fn note(&self, account: &str, name: &str) {
            let folder = format!("home/{account}/projects/{}/memory", self.key);
            self.scratch.make_dirs(&folder).expect("made");
            self.scratch
                .write(format!("{folder}/{name}"), "a note\n")
                .expect("written");
        }

        fn store_note(&self, name: &str) {
            self.scratch.make_dirs(STORE).expect("made");
            self.scratch
                .write(format!("{STORE}/{name}"), "a note\n")
                .expect("written");
        }

        fn repo(&self) -> PathBuf {
            self.scratch.join("work").join(REPO)
        }

        fn alz(&self, arguments: &[&str]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            alz.current_dir(self.repo())
                .env_clear()
                .env("PATH", self.scratch.join("none"))
                .env("HOME", self.scratch.join("home"))
                .env("XDG_CONFIG_HOME", self.scratch.join("config"))
                .env("XDG_STATE_HOME", self.scratch.join("state"))
                .env("XDG_CACHE_HOME", self.scratch.join("cache"))
                .timeout(Duration::from_secs(60))
                .args(arguments);
            let output = alz.output().expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }
    }

    fn warnings(text: &str) -> Vec<&str> {
        text.lines()
            .filter(|line| line.trim_start().starts_with(WARNING))
            .collect()
    }

    /// Spec §7.14 "Detecting unmigrated memory": a build warns once for each account folder that
    /// holds notes the store lacks, with the count, the folder from `~/` and the command; it is a
    /// warning, so the exit code is 0.
    #[test]
    fn build_warns_once_per_account_folder_with_notes_the_store_lacks() {
        let world = World::new();
        world.note(".claude", "a.md");
        world.note(".claude", "b.md");
        world.note(".claude", "kept.md");
        world.note(".claude-work", "c.md");
        world.store_note("kept.md");
        let run = world.alz(&["build"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            warnings(&run.stderr),
            [
                "warning [memory-migrate] layer.yaml: 2 memory notes in ~/.claude are not in the project store; run alz memory migrate",
                "warning [memory-migrate] layer.yaml: 1 memory note in ~/.claude-work is not in the project store; run alz memory migrate",
            ]
        );
        assert!(warnings(&run.stdout).is_empty(), "{}", run.stdout);
    }

    /// Spec §7.14: `alz doctor` shows the warning with the build's diagnostics, and it is not a
    /// doctor problem.
    #[test]
    fn doctor_shows_the_warning_and_it_is_not_a_problem() {
        let world = World::new();
        world.note(".claude", "a.md");
        let run = world.alz(&["doctor"]);
        assert_eq!(run.code, 0, "{}", run.stdout);
        assert_eq!(warnings(&run.stdout).len(), 1, "{}", run.stdout);
        assert!(run.stdout.contains("doctor: ok"), "{}", run.stdout);
    }

    /// Spec §7.14: `alz check` never looks, so the Stop hook that runs it stays quiet.
    #[test]
    fn check_never_warns() {
        let world = World::new();
        world.note(".claude", "a.md");
        assert_eq!(warnings(&world.alz(&["build"]).stderr).len(), 1);
        let run = world.alz(&["check"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stderr, "");
        assert!(warnings(&run.stdout).is_empty(), "{}", run.stdout);
    }

    /// Spec §7.14: no warning when the store holds every name.
    #[test]
    fn no_warning_when_the_store_holds_every_name() {
        let world = World::new();
        world.note(".claude", "a.md");
        world.store_note("a.md");
        let run = world.alz(&["build"]);
        assert_eq!((run.code, run.stderr.as_str()), (0, ""));
        assert_eq!(warnings(&world.alz(&["doctor"]).stdout).len(), 0);
    }

    /// Spec §7.14 "The plan": names are compared as a file system that ignores case sees them.
    #[test]
    fn a_case_variant_in_the_store_counts_as_present() {
        let world = World::new();
        world.note(".claude", "Feedback.md");
        world.store_note("feedback.md");
        let run = world.alz(&["build"]);
        assert_eq!((run.code, run.stderr.as_str()), (0, ""));
    }

    /// Spec §7.14: a memory folder reached through two account folders is reported once.
    #[test]
    fn a_linked_projects_folder_is_counted_once_under_the_first_account_folder() {
        let world = World::new();
        world.note(".claude", "a.md");
        world.scratch.make_dirs("home/.claude-alt").expect("made");
        world
            .scratch
            .make_link(
                "home/.claude-alt/projects",
                world
                    .scratch
                    .real_path()
                    .expect("a real path")
                    .join("home/.claude/projects"),
            )
            .expect("linked");
        let run = world.alz(&["build"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            warnings(&run.stderr),
            [
                "warning [memory-migrate] layer.yaml: 1 memory note in ~/.claude is not in the project store; run alz memory migrate"
            ]
        );
    }

    /// Spec §7.14: the warning applies only when the manifest sets `memory.id`.
    #[test]
    fn without_memory_id_there_is_no_warning() {
        let world = World::new();
        world.note(".claude", "a.md");
        world
            .scratch
            .write(
                format!("work/{REPO}/layer.yaml"),
                "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\n",
            )
            .expect("written");
        let run = world.alz(&["build"]);
        assert_eq!((run.code, run.stderr.as_str()), (0, ""));
        assert_eq!(warnings(&world.alz(&["doctor"]).stdout).len(), 0);
    }

    /// Spec §9.1: only names are read, so notes that cannot be opened still give the warning and
    /// no error, and neither command changes anything in the account folder or the store.
    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn build_and_doctor_open_no_note_and_change_nothing_outside_the_repository() {
        if running_as_root() {
            return;
        }
        let world = World::new();
        world.note(".claude", "secret.md");
        world.note(".claude", "kept.md");
        world.store_note("kept.md");
        let files = [
            format!("home/.claude/projects/{}/memory/secret.md", world.key),
            format!("home/.claude/projects/{}/memory/kept.md", world.key),
            format!("{STORE}/kept.md"),
        ];
        let home_before = snapshot(&world.scratch.join("home")).expect("a snapshot");
        for file in &files {
            world.scratch.set_mode(file, 0o000).expect("mode");
        }
        let built = world.alz(&["build"]);
        let doctor = world.alz(&["doctor"]);
        for file in &files {
            world.scratch.set_mode(file, 0o644).expect("restored");
        }
        // Every entry of HOME, folders and links included, with its kind, mode and target.
        let home_after = snapshot(&world.scratch.join("home")).expect("a snapshot");
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert_eq!(warnings(&built.stderr).len(), 1, "{}", built.stderr);
        assert!(!built.stderr.contains("error"), "{}", built.stderr);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert_eq!(warnings(&doctor.stdout).len(), 1, "{}", doctor.stdout);
        assert_eq!(home_before, home_after);
    }

    /// Spec §7.14 "Detecting unmigrated memory": a memory folder that cannot be listed gives no
    /// warning and no error, and nothing changes in HOME.
    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_memory_folder_with_mode_000_gives_no_warning_and_no_error() {
        if running_as_root() {
            return;
        }
        let world = World::new();
        world.note(".claude", "a.md");
        let folder = format!("home/.claude/projects/{}/memory", world.key);
        let before = snapshot(&world.scratch.join("home")).expect("a snapshot");
        world.scratch.set_mode(&folder, 0o000).expect("mode");
        let built = world.alz(&["build"]);
        let doctor = world.alz(&["doctor"]);
        world.scratch.set_mode(&folder, 0o755).expect("restored");
        assert_eq!((built.code, built.stderr.as_str()), (0, ""));
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert_eq!(warnings(&doctor.stdout).len(), 0, "{}", doctor.stdout);
        assert_eq!(
            snapshot(&world.scratch.join("home")).expect("a snapshot"),
            before
        );
    }
}
