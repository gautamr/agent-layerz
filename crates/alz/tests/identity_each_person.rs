//! `commit_identity: each-person` through the binary with real git (spec §7.12 "Each person's own
//! identity", §9.4, acceptance test 33, TASK-151.3): `alz init`, `alz build`, `alz build --adopt`
//! and `alz check` start no git command and write no identity into the clone of a person who is
//! not the named one, and `AGENTS.md` does not tell their agent to refuse to commit. Every run has
//! its own `HOME`; the global git config holds another identity, which no output may print.

// Unix only: the stand-in `git` is a shell script (TASK-175.11).
#![cfg(unix)]

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_io::EnvSnapshot;
    use alz_test_support::{ScratchDir, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    /// A teammate's own identity in the global config of the machine.
    const TEAMMATE_NAME: &str = "Teammate Example";
    const TEAMMATE_EMAIL: &str = "teammate@example.com";
    /// The identity that the first layer of the fixture names: not the teammate's.
    const NAMED_NAME: &str = "Owner Example";
    const NAMED_EMAIL: &str = "owner@example.com";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    impl Run {
        fn never_names_an_identity(&self) {
            for text in [&self.stdout, &self.stderr] {
                for value in [NAMED_NAME, NAMED_EMAIL, TEAMMATE_NAME, TEAMMATE_EMAIL] {
                    assert!(!text.contains(value), "{value}: {text}");
                }
                assert!(!text.contains("[identity]"), "{text}");
                assert!(!text.contains("set user."), "{text}");
            }
        }
    }

    /// Fixture 40 copied into a scratch folder: `work/{personal,client,repo-client,repo-own}`,
    /// with the two repositories and a `fresh` and a `named` folder made git repositories.
    struct Workspace {
        scratch: ScratchDir,
        work: PathBuf,
    }

    fn real_path() -> std::ffi::OsString {
        EnvSnapshot::capture()
            .vars()
            .get("PATH")
            .expect("PATH is set")
            .to_owned()
    }

    impl Workspace {
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let work = scratch.join("work");
            copy_tree(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/40-commit-each-person"),
                &work,
            )
            .expect("the fixture is copied");
            for folder in ["home", "bin", "work/fresh", "work/named"] {
                scratch.make_dir(folder).expect("made");
            }
            scratch
                .write(
                    "home/gitconfig",
                    format!("[user]\n\tname = {TEAMMATE_NAME}\n\temail = {TEAMMATE_EMAIL}\n"),
                )
                .expect("the global config is written");
            let workspace = Self { scratch, work };
            for repository in ["repo-client", "repo-own", "fresh", "named"] {
                workspace.git(repository, &["init", "--quiet", "--initial-branch=main"]);
            }
            workspace.record_git_calls();
            workspace
        }

        fn dir(&self, name: &str) -> PathBuf {
            self.work.join(name)
        }

        fn env(&self) -> Vec<(&'static str, std::ffi::OsString)> {
            let mut path = self.scratch.join("bin").into_os_string();
            path.push(":");
            path.push(real_path());
            vec![
                ("PATH", path),
                ("HOME", self.scratch.join("home").into_os_string()),
                (
                    "XDG_CACHE_HOME",
                    self.scratch.join("cache").into_os_string(),
                ),
                (
                    "GIT_CONFIG_GLOBAL",
                    self.scratch.join("home/gitconfig").into_os_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ]
        }

        /// The real git, which the stand-in on `PATH` does not see.
        fn git(&self, directory: &str, args: &[&str]) -> String {
            let output = Command::new("git")
                .args(args)
                .current_dir(self.dir(directory))
                .env_clear()
                .envs(self.env().into_iter().filter(|(name, _)| *name != "PATH"))
                .env("PATH", real_path())
                .output()
                .expect("git runs");
            assert!(
                output.status.success(),
                "git {args:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }

        fn alz(&self, directory: &str, args: &[&str]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            let output = alz
                .current_dir(self.dir(directory))
                .env_clear()
                .envs(self.env())
                .args(args)
                .timeout(Duration::from_secs(60))
                .output()
                .expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }

        /// A `git` first on `PATH` that records every call in `bin/calls`, then runs the real one.
        fn record_git_calls(&self) {
            let real = Command::new("sh")
                .args(["-c", "command -v git"])
                .env("PATH", real_path())
                .output()
                .expect("sh runs");
            let real = String::from_utf8_lossy(&real.stdout).trim().to_owned();
            let calls = self.scratch.join("bin/calls");
            let script = format!(
                "#!/bin/sh\nREAL='{real}'\necho \"$@\" >> '{}'\nexec \"$REAL\" \"$@\"\n",
                calls.display()
            );
            self.scratch
                .write_executable("bin/git", script)
                .expect("the stand-in is written");
        }

        fn git_calls(&self) -> String {
            self.scratch.read_text("bin/calls").unwrap_or_default()
        }

        fn local_config(&self, repository: &str) -> String {
            self.scratch
                .read_text(format!("work/{repository}/.git/config"))
                .expect("the local config is read")
        }

        fn rewrite(&self, layer_yaml: &str, from: &str, to: &str) {
            let text = self.scratch.read_text(layer_yaml).expect("read");
            assert!(text.contains(from), "{layer_yaml} holds {from}");
            self.scratch
                .write(layer_yaml, text.replace(from, to))
                .expect("written");
        }
    }

    fn holds_no_identity(config: &str) -> bool {
        !config.contains("user.") && !config.contains("name =") && !config.contains("email =")
    }

    // --- AC #2 ----------------------------------------------------------------------------------

    #[test]
    fn with_each_person_init_and_build_adopt_write_no_identity_and_start_no_git_for_it() {
        let workspace = Workspace::new();
        let before = workspace.local_config("fresh");
        let init = workspace.alz(
            "fresh",
            &["init", "--stack", "../personal", "--stack", "../client"],
        );
        assert_eq!(init.code, 0, "{}", init.stderr);
        init.never_names_an_identity();
        let adopt = workspace.alz("fresh", &["build", "--adopt"]);
        assert_eq!(adopt.code, 0, "{}", adopt.stderr);
        adopt.never_names_an_identity();
        assert_eq!(workspace.local_config("fresh"), before);
        assert!(holds_no_identity(&workspace.local_config("fresh")));
        for repository in ["repo-client", "repo-own"] {
            let before = workspace.local_config(repository);
            let run = workspace.alz(repository, &["build", "--adopt"]);
            assert_eq!(run.code, 0, "{repository}: {}", run.stderr);
            run.never_names_an_identity();
            assert_eq!(workspace.local_config(repository), before, "{repository}");
            assert!(holds_no_identity(&workspace.local_config(repository)));
        }
        assert_eq!(workspace.git_calls(), "", "no git command started for it");
    }

    #[test]
    fn without_each_person_the_same_stack_still_writes_the_named_identity() {
        // The control of the test above: the first layer alone names an identity, and `init` then
        // writes it, so a run that wrote nothing above did so because of `each-person`.
        let workspace = Workspace::new();
        let run = workspace.alz("named", &["init", "--stack", "../personal"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stdout.contains("set user.email in .git/config"),
            "{}",
            run.stdout
        );
        assert!(workspace.local_config("named").contains(NAMED_EMAIL));
        assert_ne!(workspace.git_calls(), "");
    }

    #[test]
    fn with_each_person_build_and_check_run_no_git_and_pass_without_skip_identity() {
        let workspace = Workspace::new();
        for repository in ["repo-client", "repo-own"] {
            let build = workspace.alz(repository, &["build"]);
            assert_eq!(build.code, 0, "{repository}: {}", build.stderr);
            build.never_names_an_identity();
            let check = workspace.alz(repository, &["check"]);
            assert_eq!(check.code, 0, "{repository}: {}", check.stderr);
            check.never_names_an_identity();
        }
        assert_eq!(workspace.git_calls(), "", "no git command started for it");
    }

    #[test]
    fn skip_identity_changes_nothing_with_each_person() {
        let workspace = Workspace::new();
        assert_eq!(workspace.alz("repo-client", &["build"]).code, 0);
        let plain = workspace.alz("repo-client", &["check"]);
        let skipped = workspace.alz("repo-client", &["check", "--skip-identity"]);
        assert_eq!(
            (plain.code, &plain.stdout, &plain.stderr),
            (skipped.code, &skipped.stdout, &skipped.stderr)
        );
        assert_eq!(plain.code, 0, "{}", plain.stderr);
    }

    #[test]
    fn a_build_with_each_person_leaves_the_clone_with_nothing_but_the_generated_files() {
        let workspace = Workspace::new();
        let before = read_tree(&workspace.dir("repo-own")).expect("read");
        assert_eq!(workspace.alz("repo-own", &["build", "--adopt"]).code, 0);
        let after = read_tree(&workspace.dir("repo-own")).expect("read");
        let created: Vec<&String> = after
            .keys()
            .filter(|path| !before.contains_key(*path) && !path.starts_with(".git/"))
            .collect();
        assert_eq!(
            created,
            [".gitattributes", "AGENTS.md", "CLAUDE.md", "layer.lock"]
        );
        let config = |tree: &std::collections::BTreeMap<String, alz_test_support::TreeFile>| {
            tree.get(".git/config").map(|file| file.bytes.clone())
        };
        assert_eq!(config(&before), config(&after));
    }

    // --- AC #1: what the agent is told --------------------------------------------------------------

    #[test]
    fn the_agents_md_of_a_build_with_each_person_does_not_tell_a_teammates_agent_to_refuse() {
        let workspace = Workspace::new();
        for repository in ["repo-client", "repo-own"] {
            assert_eq!(workspace.alz(repository, &["build"]).code, 0);
            let text = workspace
                .scratch
                .read_text(format!("work/{repository}/AGENTS.md"))
                .expect("AGENTS.md is written");
            for forbidden in ["GIT_AUTHOR_IDENT", "do not commit", NAMED_NAME, NAMED_EMAIL] {
                assert!(!text.contains(forbidden), "{repository}: {forbidden}");
            }
            assert!(
                text.contains("each under their own git identity"),
                "{repository}"
            );
        }
    }

    // --- §13.33: who may declare it, and what is refused ----------------------------------------

    #[test]
    fn each_person_in_a_group_layer_and_in_a_public_layer_builds_alike() {
        for (kind, visibility) in [("group", "private"), ("group", "public")] {
            let rewritten = Workspace::new();
            rewritten.rewrite(
                "work/client/layer.yaml",
                "kind: client\nvisibility: private",
                &format!("kind: {kind}\nvisibility: {visibility}"),
            );
            let run = rewritten.alz("repo-client", &["build"]);
            assert_eq!(run.code, 0, "{kind} {visibility}: {}", run.stderr);
            let text = rewritten
                .scratch
                .read_text("work/repo-client/AGENTS.md")
                .expect("written");
            assert!(text.contains("(declared by layer `client`)"), "{text}");
        }
    }

    #[test]
    fn a_named_identity_that_a_layer_may_not_declare_is_still_a_build_error_next_to_each_person() {
        let workspace = Workspace::new();
        workspace.rewrite(
            "work/repo-client/.layer/layer.yaml",
            "visibility: private",
            "visibility: private\ncommit_identity:\n  name: Other Example\n  email: other@example.com",
        );
        let run = workspace.alz("repo-client", &["build"]);
        assert_eq!(run.code, 1, "{}", run.stdout);
        assert!(
            run.stderr
                .contains("error [identity] repo-client:layer.yaml"),
            "{}",
            run.stderr
        );
        assert!(!run.stderr.contains("Other Example"), "{}", run.stderr);
    }

    #[test]
    fn a_commit_identity_text_other_than_each_person_is_the_error_layer_without_the_value() {
        for value in ["Each-Person", "true", "7", "[zq-secret]", "zq-secret"] {
            let workspace = Workspace::new();
            workspace.rewrite(
                "work/client/layer.yaml",
                "commit_identity: each-person",
                &format!("commit_identity: {value}"),
            );
            let run = workspace.alz("repo-client", &["build"]);
            assert_eq!(run.code, 1, "{value}: {}", run.stdout);
            assert!(
                run.stderr
                    .contains("error [layer] path:../client:layer.yaml:5:")
                    && run.stderr.contains("commit_identity must be a mapping"),
                "{value}: {}",
                run.stderr
            );
            for text in [&run.stdout, &run.stderr] {
                assert!(
                    !text.contains("zq-secret") && !text.contains("Each-Person"),
                    "{text}"
                );
            }
        }
    }

    #[test]
    fn a_stack_that_declares_only_a_named_identity_builds_the_bytes_it_built_before() {
        let workspace = Workspace::new();
        workspace.rewrite(
            "work/repo-client/layer.yaml",
            "  - source: path:../client\n",
            "",
        );
        let run = workspace.alz("repo-client", &["build"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let text = workspace
            .scratch
            .read_text("work/repo-client/AGENTS.md")
            .expect("written");
        assert!(text.contains(
            "- Author and committer of every commit made in a local clone: `Owner Example <owner@example.com>` (declared by layer `personal`)."
        ));
        assert!(text.contains("do not commit"));
    }
}
