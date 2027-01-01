//! The history read of `alz spec archive` (spec §9.6 "Archive", "The history is read through the
//! git runner"; target-facts §22): one `git cat-file blob` for each pair of a file and a commit
//! after one preflight, with the environment of the identity calls and no replace object, lazy
//! fetch or transport, ended once its output passes 1 MiB, and all within a budget. Git is the real
//! one, in temporary repositories with an isolated `HOME`, `GIT_CONFIG_GLOBAL` and
//! `GIT_CONFIG_NOSYSTEM`; a stand-in `git` first on `PATH` records what it is given, sleeps or
//! writes too much. These tests live in the `alz` crate because the runner starts git through the
//! `alz` binary.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one; an integration test crate is compiled with `cfg(test)` already.
#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use alz_core::env::EnvVars;
    use alz_core::spec::{
        AtCommit, CommitId, ContextName, History, HistoryFailure, LivingFile, LivingKind, Why,
    };
    use alz_io::{Deadlines, EnvSnapshot, GitRunner, Launcher, SpecHistory};
    use alz_test_support::{ScratchDir, process_is_gone_within};
    use assert_cmd::Command;

    const SPEC: &str =
        "# orders spec\n\n## Requirements\n\n### REQ-ORD-001 Order total\nThe text.\n";

    /// `base/repo` (a repository made by git), `base/home`, `base/bin` and `base/outside`.
    struct Place {
        scratch: ScratchDir,
        base: PathBuf,
    }

    fn launcher() -> Launcher {
        Launcher::at(env!("CARGO_BIN_EXE_alz"))
    }

    fn real_path() -> OsString {
        EnvSnapshot::capture()
            .vars()
            .get("PATH")
            .expect("PATH is set")
            .to_owned()
    }

    fn spec_file() -> LivingFile {
        LivingFile::new(
            ContextName::try_from("orders").expect("a context"),
            LivingKind::Spec,
        )
    }

    fn commit(hex: &str) -> CommitId {
        CommitId::try_from(hex).expect("a commit id")
    }

    impl Place {
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let base = scratch.real_path().expect("a real path");
            for name in ["repo", "home", "bin", "outside"] {
                scratch.make_dir(name).expect("made");
            }
            let place = Self { scratch, base };
            place.git(&place.repo(), &["init", "--quiet"]);
            place
        }

        fn repo(&self) -> PathBuf {
            self.base.join("repo")
        }

        fn pairs(&self) -> Vec<(OsString, OsString)> {
            [
                ("HOME", self.base.join("home").into_os_string()),
                (
                    "GIT_CONFIG_GLOBAL",
                    self.base.join("home").join("gitconfig").into_os_string(),
                ),
                ("GIT_CONFIG_NOSYSTEM", OsString::from("1")),
                ("GIT_AUTHOR_NAME", OsString::from("Someone")),
                ("GIT_AUTHOR_EMAIL", OsString::from("someone@example.com")),
                ("GIT_COMMITTER_NAME", OsString::from("Someone")),
                ("GIT_COMMITTER_EMAIL", OsString::from("someone@example.com")),
                ("GIT_AUTHOR_DATE", OsString::from("2020-01-01T00:00:00Z")),
                ("GIT_COMMITTER_DATE", OsString::from("2020-01-01T00:00:00Z")),
            ]
            .into_iter()
            .map(|(name, value)| (OsString::from(name), value))
            .collect()
        }

        /// Runs the real git in `directory` with the isolated environment and nothing else.
        fn git(&self, directory: &Path, args: &[&str]) -> String {
            let output = Command::new("git")
                .args(args)
                .current_dir(directory)
                .env_clear()
                .env("PATH", real_path())
                .envs(self.pairs())
                .timeout(Duration::from_secs(60))
                .output()
                .expect("git runs");
            assert!(
                output.status.success(),
                "git {args:?} failed: {}",
                String::from_utf8_lossy(&output.stderr)
            );
            String::from_utf8_lossy(&output.stdout).trim().to_owned()
        }

        fn write(&self, path: impl AsRef<Path>, contents: impl AsRef<[u8]>) {
            if let Some(parent) = path.as_ref().parent() {
                self.scratch.make_dirs(parent).expect("made");
            }
            self.scratch.write(path, contents).expect("written");
        }

        /// Commits everything in `directory` (the repository's top level) and gives the commit.
        fn commit_all(&self, directory: &Path) -> CommitId {
            self.git(directory, &["add", "-A"]);
            self.git(directory, &["commit", "--quiet", "-m", "x"]);
            commit(&self.git(directory, &["rev-parse", "HEAD"]))
        }

        /// A runner over the isolated environment and the given `PATH` and extra variables.
        fn runner(
            &self,
            path: &OsStr,
            extra: &[(&str, &OsStr)],
            deadlines: Deadlines,
        ) -> GitRunner {
            let vars: EnvVars = self
                .pairs()
                .into_iter()
                .chain([(OsString::from("PATH"), path.to_owned())])
                .chain(
                    extra
                        .iter()
                        .map(|(name, value)| (OsString::from(name), (*value).to_owned())),
                )
                .collect();
            GitRunner::with_launcher(launcher(), &EnvSnapshot::from_vars(vars), deadlines)
                .expect("a runner")
        }

        fn plain_runner(&self) -> GitRunner {
            self.runner(&real_path(), &[], Deadlines::STANDARD)
        }

        /// A `git` in `base/bin` that runs `before`, a shell script, with the arguments as
        /// `$@`, and then the real git.
        fn stand_in(&self, before: &str) -> OsString {
            let real = Command::new("sh")
                .args(["-c", "command -v git"])
                .env("PATH", real_path())
                .output()
                .expect("sh runs");
            let real = String::from_utf8_lossy(&real.stdout).trim().to_owned();
            self.scratch
                .write_executable(
                    "bin/git",
                    format!("#!/bin/sh\n{before}\nexec {real} \"$@\"\n"),
                )
                .expect("written");
            let mut path = self.base.join("bin").into_os_string();
            path.push(":");
            path.push(real_path());
            path
        }
    }

    fn read(runner: &GitRunner, root: &Path, at: &CommitId) -> Result<AtCommit, HistoryFailure> {
        SpecHistory::new(runner, root).file_at(at, &spec_file())
    }

    /// Spec §9.6 "Archive" 3: the living file as it was at a commit, not as it is now.
    #[test]
    fn the_blob_at_the_commit_is_read_and_not_the_file_now() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let first = place.commit_all(&place.repo());
        place.write("repo/specs/orders/spec.md", "changed\n");
        let runner = place.plain_runner();
        assert_eq!(
            read(&runner, &place.repo(), &first),
            Ok(AtCommit::Text(SPEC.to_owned()))
        );
    }

    /// Spec §9.6 "Archive" 3 (SPEC302): what git cannot give is unavailable, not an error of the
    /// run: an unknown commit, a path the commit lacks, a path that is a folder there, a file over
    /// 1 MiB and a file that is not UTF-8.
    #[test]
    fn what_git_cannot_give_is_unavailable_with_the_reason() {
        let place = Place::new();
        place.write("repo/specs/other/spec.md", SPEC);
        let without = place.commit_all(&place.repo());
        place.write("repo/specs/orders/spec.md/inner.md", "a folder\n");
        let folder = place.commit_all(&place.repo());
        place
            .scratch
            .remove_tree("repo/specs/orders")
            .expect("removed");
        place.write("repo/specs/orders/spec.md", vec![b'a'; 1_048_577]);
        let large = place.commit_all(&place.repo());
        place.write("repo/specs/orders/spec.md", vec![0xff_u8, 0xfe, b'\n']);
        let binary = place.commit_all(&place.repo());
        place.write("repo/specs/orders/spec.md", vec![b'a'; 1_048_576]);
        let exact = place.commit_all(&place.repo());
        let runner = place.plain_runner();
        let unknown = commit("0123456789abcdef0123456789abcdef01234567");
        for (at, expected) in [
            (&unknown, AtCommit::Unavailable(Why::ExitedWithError)),
            (&without, AtCommit::Unavailable(Why::ExitedWithError)),
            (&folder, AtCommit::Unavailable(Why::ExitedWithError)),
            (&large, AtCommit::Unavailable(Why::TooLarge)),
            (&binary, AtCommit::Unavailable(Why::NotUtf8)),
            (&exact, AtCommit::Text("a".repeat(1_048_576))),
        ] {
            assert_eq!(read(&runner, &place.repo(), at), Ok(expected), "{at:?}");
        }
    }

    /// Spec §9.6 "Archive": the `./` of the path reads a repository that is a folder of a larger
    /// work tree at its own path.
    #[test]
    fn a_store_in_a_subfolder_of_the_work_tree_is_read_at_its_own_path() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", "the top level\n");
        place.write("repo/sub/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        let runner = place.plain_runner();
        assert_eq!(
            read(&runner, &place.repo().join("sub"), &at),
            Ok(AtCommit::Text(SPEC.to_owned()))
        );
    }

    /// Spec §9.4 (the identity-call environment): `GIT_DIR` and `GIT_INDEX_FILE` of alz's own
    /// environment do not redirect the call to another repository.
    #[test]
    fn git_dir_and_git_index_file_in_the_environment_do_not_redirect_the_call() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        place.scratch.make_dir("outside/other").expect("made");
        place.git(&place.base.join("outside/other"), &["init", "--quiet"]);
        let other = place.base.join("outside/other/.git");
        let runner = place.runner(
            &real_path(),
            &[
                ("GIT_DIR", other.as_os_str()),
                ("GIT_INDEX_FILE", other.join("index").as_os_str()),
            ],
            Deadlines::STANDARD,
        );
        assert_eq!(
            read(&runner, &place.repo(), &at),
            Ok(AtCommit::Text(SPEC.to_owned()))
        );
    }

    /// Spec §9.6 "Archive": a folder that git does not take as a repository is the error git, and
    /// no block gets SPEC302.
    #[test]
    fn a_folder_that_is_no_repository_is_not_a_missing_file() {
        let place = Place::new();
        let runner = place.plain_runner();
        let outcome = read(
            &runner,
            &place.base.join("outside"),
            &commit("0123456789abcdef0123456789abcdef01234567"),
        );
        assert_eq!(outcome, Err(HistoryFailure::NotARepository));
    }

    /// Spec §9.6 "Archive" 3: a shallow clone does not hold the older commit, and a partial clone
    /// does not hold the blob: each is unavailable, and nothing is fetched, so the blob is still
    /// missing afterwards.
    #[test]
    fn a_shallow_and_a_partial_clone_give_unavailable_and_fetch_nothing() {
        let place = Place::new();
        let origin = place.repo();
        place.write("repo/specs/orders/spec.md", SPEC);
        let old = place.commit_all(&origin);
        place.write("repo/specs/orders/spec.md", "newer\n");
        place.commit_all(&origin);
        place.git(&origin, &["config", "uploadpack.allowFilter", "true"]);
        place.git(
            &origin,
            &["config", "uploadpack.allowAnySHA1InWant", "true"],
        );
        let url = format!("file://{}", origin.display());
        let runner = place.plain_runner();

        let shallow = place.base.join("outside/shallow");
        place.git(
            &place.base.join("outside"),
            &["clone", "--quiet", "--depth", "1", &url, "shallow"],
        );
        assert_eq!(
            read(&runner, &shallow, &old),
            Ok(AtCommit::Unavailable(Why::ExitedWithError))
        );

        let partial = place.base.join("outside/partial");
        place.git(
            &place.base.join("outside"),
            &[
                "clone",
                "--quiet",
                "--no-checkout",
                "--filter=blob:none",
                &url,
                "partial",
            ],
        );
        let blob = place.git(
            &partial,
            &[
                "rev-parse",
                &format!("{}:specs/orders/spec.md", old.as_str()),
            ],
        );
        assert_eq!(
            read(&runner, &partial, &old),
            Ok(AtCommit::Unavailable(Why::ExitedWithError))
        );
        // The blob is still not in the clone: the read fetched nothing.
        let missing = Command::new("git")
            .args(["cat-file", "-e", &blob])
            .current_dir(&partial)
            .env_clear()
            .env("PATH", real_path())
            .envs(place.pairs())
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .timeout(Duration::from_secs(60))
            .output()
            .expect("git runs");
        assert!(!missing.status.success(), "the blob was fetched");
    }

    /// Spec §9.6 "Archive": the environment of the call holds `GIT_NO_REPLACE_OBJECTS=1`,
    /// `GIT_NO_LAZY_FETCH=1` and an empty `GIT_ALLOW_PROTOCOL`, and the arguments are the fixed
    /// ones: `-c core.fsmonitor=false cat-file blob --end-of-options <commit>:./specs/...`.
    #[test]
    fn the_call_has_the_fixed_arguments_and_the_guarded_environment() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        let record = place.base.join("outside/record");
        let path = place.stand_in(&format!(
            "if [ \"$1\" = -c ]; then printf '%s\\n' \"$@\" > {record}.args; env > {record}.env; fi",
            record = record.display()
        ));
        let runner = place.runner(
            &path,
            &[
                ("GIT_NO_LAZY_FETCH", OsStr::new("0")),
                ("GIT_ALLOW_PROTOCOL", OsStr::new("https:ssh")),
            ],
            Deadlines::STANDARD,
        );
        assert_eq!(
            read(&runner, &place.repo(), &at),
            Ok(AtCommit::Text(SPEC.to_owned()))
        );
        let args = place
            .scratch
            .read_text("outside/record.args")
            .expect("recorded");
        assert_eq!(
            args,
            format!(
                "-c\ncore.fsmonitor=false\ncat-file\nblob\n--end-of-options\n{}:./specs/orders/spec.md\n",
                at.as_str()
            )
        );
        let env = place
            .scratch
            .read_text("outside/record.env")
            .expect("recorded");
        let lines: Vec<&str> = env.lines().collect();
        for wanted in [
            "GIT_NO_REPLACE_OBJECTS=1",
            "GIT_NO_LAZY_FETCH=1",
            "GIT_ALLOW_PROTOCOL=",
            "GIT_TERMINAL_PROMPT=0",
        ] {
            assert!(lines.contains(&wanted), "{wanted} in {lines:?}");
        }
    }

    /// Spec §9.6 "Archive": the call runs no program of the repository's own configuration: not
    /// `core.fsmonitor`, `core.hooksPath`, `core.pager`, a filter or a textconv, whatever
    /// `.gitattributes` names.
    #[test]
    fn no_program_of_the_repositorys_config_runs() {
        let place = Place::new();
        let marker = place.base.join("outside/marker");
        let script = place.base.join("outside/run.sh");
        place
            .scratch
            .write_executable(
                "outside/run.sh",
                format!("#!/bin/sh\necho ran >> {}\ncat\n", marker.display()),
            )
            .expect("written");
        place.scratch.make_dir("outside/hooks").expect("made");
        place
            .scratch
            .write_executable(
                "outside/hooks/reference-transaction",
                format!("#!/bin/sh\necho hook >> {}\n", marker.display()),
            )
            .expect("written");
        place.write("repo/specs/orders/spec.md", SPEC);
        place.write("repo/.gitattributes", "* filter=evil diff=evil\n");
        let at = place.commit_all(&place.repo());
        let hooks = place.base.join("outside/hooks");
        for (key, value) in [
            ("core.fsmonitor", script.display().to_string()),
            ("core.hooksPath", hooks.display().to_string()),
            ("core.pager", script.display().to_string()),
            ("filter.evil.smudge", script.display().to_string()),
            ("filter.evil.clean", script.display().to_string()),
            ("diff.evil.textconv", script.display().to_string()),
            ("core.sshCommand", script.display().to_string()),
            ("core.editor", script.display().to_string()),
        ] {
            place.git(&place.repo(), &["config", key, &value]);
        }
        let runner = place.plain_runner();
        assert_eq!(
            read(&runner, &place.repo(), &at),
            Ok(AtCommit::Text(SPEC.to_owned()))
        );
        assert!(!place.scratch.exists("outside/marker"), "a program ran");
    }

    /// Spec §9.6 "Archive", "Limits" (security S1): once the output passes 1 MiB the runner ends
    /// git's whole process group and does not read on: a git that writes 2 MB and then sleeps 60
    /// seconds is ended within seconds, and what it started is gone.
    #[test]
    fn git_is_ended_once_its_output_passes_one_mebibyte() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        let pids = place.base.join("outside/pid");
        let path = place.scratch.join("bin");
        place
            .scratch
            .write_executable(
                "bin/git",
                format!(
                    "#!/bin/sh\ncase \"$*\" in\n*cat-file*) echo $$ > {pids}; yes | head -c 2000000; exec sleep 60;;\n*) exec {real} \"$@\";;\nesac\n",
                    pids = pids.display(),
                    real = real_git(),
                ),
            )
            .expect("written");
        let mut search = path.into_os_string();
        search.push(":");
        search.push(real_path());
        let runner = place.runner(&search, &[], Deadlines::STANDARD);
        let started = Instant::now();
        let outcome = read(&runner, &place.repo(), &at);
        let took = started.elapsed();
        assert_eq!(outcome, Ok(AtCommit::Unavailable(Why::TooLarge)));
        // Waiting for the 60 seconds, or for the 120 second deadline, would take longer by far.
        assert!(took < Duration::from_secs(30), "took {took:?}");
        let pid: u32 = place
            .scratch
            .read_text("outside/pid")
            .expect("recorded")
            .trim()
            .parse()
            .expect("a process id");
        assert!(
            process_is_gone_within(pid, Duration::from_secs(10)),
            "the group was not ended"
        );
    }

    /// Spec §9.6 "Archive": a file of 64 MiB at the commit is unavailable, whatever git makes of
    /// it, and is never held in memory.
    #[test]
    fn a_blob_of_sixty_four_mebibytes_is_unavailable() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", vec![b'a'; 64 * 1024 * 1024]);
        let at = place.commit_all(&place.repo());
        let runner = place.plain_runner();
        let started = Instant::now();
        assert_eq!(
            read(&runner, &place.repo(), &at),
            Ok(AtCommit::Unavailable(Why::TooLarge))
        );
        assert!(started.elapsed() < Duration::from_secs(60));
    }

    /// Spec §9.6 "Archive": a read that outlives its deadline is the error git naming the file and
    /// the commit, a preflight that does is the error git naming no file, and the messages are the
    /// ones of the spec.
    #[test]
    fn a_read_and_a_preflight_that_outlive_their_deadline_are_errors_with_their_own_messages() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        // Each call may take four seconds.
        let deadlines = Deadlines {
            clone: Duration::from_secs(60),
            other: Duration::from_secs(4),
        };
        let slow_read = place.stand_in("case \"$*\" in *cat-file*) sleep 30;; esac");
        let runner = place.runner(&slow_read, &[], deadlines);
        let outcome = read(&runner, &place.repo(), &at);
        assert_eq!(
            outcome,
            Err(HistoryFailure::TimedOut {
                file: spec_file(),
                commit: at.clone()
            })
        );
        assert_eq!(
            outcome.expect_err("an error").to_string(),
            format!(
                "cannot read specs/orders/spec.md at {at}: git did not finish within 120 seconds",
                at = at.as_str()
            )
        );
        let slow_preflight = place.stand_in("case \"$1\" in rev-parse) sleep 30;; esac");
        let runner = place.runner(&slow_preflight, &[], deadlines);
        let outcome = read(&runner, &place.repo(), &at);
        assert_eq!(outcome, Err(HistoryFailure::PreflightTimedOut));
        assert_eq!(
            outcome.expect_err("an error").to_string(),
            "cannot read the history of specs/: git did not finish within 120 seconds"
        );
    }

    /// Spec §9.6 "Archive": all the calls of the history reads, the preflight included, share a
    /// budget of 300 seconds; a run that uses it up is the error git with the budget's message.
    #[test]
    fn a_spent_budget_is_the_error_git_with_the_budget_message() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        let path = place.stand_in("case \"$1\" in rev-parse) sleep 30;; esac");
        // The budget is shorter than a call may take, and is spent first.
        let runner = place.runner(&path, &[], Deadlines::STANDARD);
        let started = Instant::now();
        let outcome = SpecHistory::new(&runner, &place.repo())
            .with_budget(Duration::from_secs(1))
            .file_at(&at, &spec_file());
        assert_eq!(outcome, Err(HistoryFailure::BudgetSpent));
        assert_eq!(
            outcome.expect_err("an error").to_string(),
            "cannot read the history of specs/: git did not finish within 300 seconds"
        );
        assert!(started.elapsed() < Duration::from_secs(20));
    }

    /// Spec §9.6 "Archive": the version check of §6 is one call of its own with its own deadline,
    /// made before the budget of the reads starts: a git that hangs on it is the error of §6 after
    /// that deadline, and the budget of 300 seconds is not what ends it.
    #[test]
    fn the_version_check_has_its_own_deadline_outside_the_history_budget() {
        let place = Place::new();
        let path = place.stand_in("case \"$1\" in --version|version) sleep 30;; esac");
        let deadlines = Deadlines {
            clone: Duration::from_secs(60),
            other: Duration::from_secs(2),
        };
        let started = Instant::now();
        let vars: EnvVars = place
            .pairs()
            .into_iter()
            .chain([(OsString::from("PATH"), path)])
            .collect();
        let refused =
            GitRunner::with_launcher(launcher(), &EnvSnapshot::from_vars(vars), deadlines)
                .expect_err("a git that hangs is refused");
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );
        assert!(
            refused.diagnostic().to_string().starts_with("error [git] "),
            "{}",
            refused.diagnostic()
        );
    }

    /// Spec §9.6 "Archive": output that did not end after git did (a descendant holds the pipe) may
    /// be a part of the file, so it is an error of the read, not a short blob; the same for the
    /// preflight.
    #[test]
    fn output_that_does_not_end_after_git_is_an_error_and_not_a_short_file() {
        let place = Place::new();
        place.write("repo/specs/orders/spec.md", SPEC);
        let at = place.commit_all(&place.repo());
        let held_read = place.stand_in("case \"$*\" in *cat-file*) sleep 6 & ;; esac");
        let outcome = read(
            &place.runner(&held_read, &[], Deadlines::STANDARD),
            &place.repo(),
            &at,
        );
        assert_eq!(
            outcome,
            Err(HistoryFailure::Unreadable {
                file: spec_file(),
                commit: at.clone()
            })
        );
        assert_eq!(
            outcome.expect_err("an error").to_string(),
            format!(
                "cannot read specs/orders/spec.md at {at}: the output of git could not be read",
                at = at.as_str()
            )
        );
        let held_preflight = place.stand_in("case \"$1\" in rev-parse) sleep 6 & ;; esac");
        let outcome = read(
            &place.runner(&held_preflight, &[], Deadlines::STANDARD),
            &place.repo(),
            &at,
        );
        assert_eq!(outcome, Err(HistoryFailure::PreflightUnreadable));
    }

    fn real_git() -> String {
        let real = Command::new("sh")
            .args(["-c", "command -v git"])
            .env("PATH", real_path())
            .output()
            .expect("sh runs");
        String::from_utf8_lossy(&real.stdout).trim().to_owned()
    }
}
