//! Spec §10.4, `alz check --lock-only` (TASK-151.10): the repository compared with `layer.lock`
//! alone. It passes on an unedited build with no network, no layer cache and no git; it fails on
//! every drift the spec lists; it writes nothing; and it is a drift check, not a security check,
//! which a test pins: an edited lock with edited files passes. Every run has its own home and
//! cache; the layers are local folders and a local git repository.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_core::lock::{FileHash, Lock};
    use alz_core::path::SafeRelPath;
    use alz_test_support::{ScratchDir, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const REPO_LAYER: &str = "name: shop-api\nkind: repo\nvisibility: private\n";
    const TEAM_LAYER: &str = "name: team\nkind: group\nvisibility: private\nversion: 1.0.0\n";
    const AGENT: &str = "---\nname: reviewer\ndescription: Reviews a change.\nrole: review\ntools: [read, grep, glob]\n---\nReview it.\n";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    struct World {
        scratch: ScratchDir,
        root: PathBuf,
    }

    impl World {
        /// A repository whose stack is the layer folder `.layer` only, built once.
        fn built() -> Self {
            let world = Self::unbuilt("stack:\n  - source: path:./.layer\ntargets: [claude]\n");
            assert_eq!(world.alz(&["build"]).code, 0);
            world
        }

        fn unbuilt(manifest: &str) -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let root = scratch.real_path().expect("a real path");
            scratch.make_dirs("home").expect("made");
            let world = Self { scratch, root };
            world.put("repo/layer.yaml", manifest);
            world.put("repo/.layer/layer.yaml", REPO_LAYER);
            world.put("repo/.layer/agents/reviewer.md", AGENT);
            world
        }

        fn path(&self, relative: &str) -> PathBuf {
            self.root.join(relative)
        }

        fn put(&self, relative: &str, text: &str) {
            if let Some(parent) = Path::new(relative).parent() {
                self.scratch.make_dirs(parent).expect("made");
            }
            self.scratch.write(relative, text).expect("written");
        }

        fn read(&self, relative: &str) -> String {
            self.scratch.read_text(relative).expect("read")
        }

        /// Adds `text` at the end of the repository file `relative`.
        fn append(&self, relative: &str, text: &str) {
            let file = format!("repo/{relative}");
            self.put(&file, &format!("{}{text}", self.read(&file)));
        }

        fn command(&self, home: &str, cache: &str, path: &str) -> Command {
            let mut command: Command = cargo_bin_cmd!("alz");
            command
                .current_dir(self.path("repo"))
                .env_clear()
                .env("PATH", path)
                .env("HOME", self.path(home))
                .env("XDG_CACHE_HOME", self.path(cache))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .timeout(Duration::from_secs(60));
            command
        }

        fn run(mut command: Command, arguments: &[&str]) -> Run {
            let output = command
                .args(arguments)
                .output()
                .expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }

        fn alz(&self, arguments: &[&str]) -> Run {
            Self::run(self.command("home", "cache", "/usr/bin:/bin"), arguments)
        }

        fn lock_only(&self) -> Run {
            self.alz(&["check", "--lock-only"])
        }

        fn git(&self, directory: &Path, arguments: &[&str]) {
            let status = Command::new("git")
                .current_dir(directory)
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", self.path("home"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args([
                    "-c",
                    "init.defaultBranch=main",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(arguments)
                .output()
                .expect("git runs")
                .status;
            assert!(status.success(), "git {arguments:?}");
        }

        /// The lock rewritten by `change`, in the text alz writes.
        fn edit_lock(&self, change: impl FnOnce(&mut Lock)) {
            let mut lock = Lock::parse(self.read("repo/layer.lock").as_bytes()).expect("a lock");
            change(&mut lock);
            self.put("repo/layer.lock", &lock.emit());
        }
    }

    fn safe(path: &str) -> SafeRelPath {
        SafeRelPath::try_from(path).expect("a safe path")
    }

    /// A change made to a built repository.
    type Drift = fn(&World);

    const FAILED: &str = "check failed: run `alz build` and commit the result\n";

    /// §10.4 and AC 2: no network, no layer cache and no git. The layer repository is gone, the
    /// home and the cache are new, `PATH` holds a `git` that would record a call, and the run
    /// passes without creating the cache. `alz check` cannot reach the layer then.
    // Unix only: executable shell scripts (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn lock_only_passes_on_an_unedited_build_with_no_network_and_no_layer_cache() {
        let world = World::unbuilt("");
        world.put("work/layer.yaml", TEAM_LAYER);
        world.git(&world.path("work"), &["init", "-q"]);
        world.git(&world.path("work"), &["add", "-A"]);
        world.git(&world.path("work"), &["commit", "-q", "-m", "layer"]);
        world.put(
            "repo/layer.yaml",
            &format!(
                "stack:\n  - source: git:file://{}@main\n  - source: path:./.layer\ntargets: [claude]\n",
                world.path("work").display()
            ),
        );
        assert_eq!(world.alz(&["build"]).code, 0);
        world
            .scratch
            .remove_tree("work")
            .expect("the layer is gone");
        world.scratch.make_dirs("fresh-home").expect("made");
        world.scratch.make_dirs("fakebin").expect("made");
        world
            .scratch
            .write_executable(
                "fakebin/git",
                format!(
                    "#!/bin/sh\necho called >> {}/git-was-called\n",
                    world.root.display()
                ),
            )
            .expect("written");
        let bin = world.path("fakebin");
        let before = read_tree(&world.path("repo")).expect("read");
        let lock_only = World::run(
            world.command("fresh-home", "fresh-cache", bin.to_str().expect("text")),
            &["check", "--lock-only"],
        );
        let files = Lock::parse(world.read("repo/layer.lock").as_bytes())
            .expect("a lock")
            .files
            .len();
        assert_eq!(
            (lock_only.code, lock_only.stdout.as_str(), lock_only.stderr.as_str()),
            (
                0,
                format!(
                    "check passed (lock only): {files} generated files match layer.lock; the layers were not read\n"
                )
                .as_str(),
                ""
            )
        );
        assert!(!world.scratch.exists("fresh-cache"), "no cache is made");
        assert!(!world.scratch.exists("git-was-called"), "git is not run");
        assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
        let full = World::run(
            world.command("fresh-home", "fresh-cache", "/usr/bin:/bin"),
            &["check"],
        );
        assert_eq!(full.code, 1, "the full check cannot reach the layer");
    }

    /// §10.4 and AC 2: a byte added to a generated file.
    #[test]
    fn lock_only_fails_on_an_edited_generated_file() {
        let world = World::built();
        world.append(".claude/agents/reviewer.md", "x");
        let run = world.lock_only();
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (
                1,
                "",
                format!(
                    "error [check] .claude/agents/reviewer.md: differs from layer.lock\n{FAILED}"
                )
                .as_str()
            )
        );
    }

    /// §10.4 steps 1 and 2: a listed file that is gone, a hand-added file in a managed folder and
    /// a protected file there, in name order.
    #[test]
    fn a_missing_listed_file_and_an_unlisted_managed_file_are_found_and_a_protected_one_is_not() {
        let world = World::built();
        world
            .scratch
            .remove_file("repo/AGENTS.md")
            .expect("removed");
        world.put("repo/.claude/agents/x.md", "x\n");
        world.put("repo/.claude/agents/notes.local.md", "mine\n");
        let run = world.lock_only();
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (
                1,
                "",
                format!(
                    "error [check] .claude/agents/x.md: is not listed in layer.lock\nerror [check] AGENTS.md: missing\n{FAILED}"
                )
                .as_str()
            )
        );
    }

    /// §10.4 step 3: the `.gitattributes` block, worded as `alz check` words it.
    #[test]
    fn a_removed_gitattributes_block_gives_the_line_alz_check_gives() {
        let world = World::built();
        world
            .scratch
            .remove_file("repo/.gitattributes")
            .expect("removed");
        let line =
            "error [check] .gitattributes: the agent-layerz block is missing or out of date\n";
        let lock_only = world.lock_only();
        assert_eq!(
            (lock_only.code, lock_only.stderr.as_str()),
            (1, format!("{line}{FAILED}").as_str())
        );
        assert!(world.alz(&["check"]).stderr.contains(line));
    }

    /// §10.4 step 4: an edited `.layer/` file with no rebuild, a stack entry added to
    /// `layer.yaml` and a lock reformatted as valid JSON.
    #[test]
    fn the_lock_lines_name_a_changed_layer_a_changed_stack_and_a_lock_not_in_alz_text() {
        let world = World::built();
        world.append(".layer/agents/reviewer.md", "More.\n");
        assert_eq!(
            world.lock_only().stderr,
            format!(
                "error [check] layer.lock: out of date: layer 'shop-api' changed since the lock was written\n{FAILED}"
            )
        );
        let world = World::built();
        world.put(
            "repo/more/layer.yaml",
            "name: more\nkind: group\nvisibility: public\nversion: 1.0.0\n",
        );
        world.put(
            "repo/layer.yaml",
            "stack:\n  - source: path:./more\n  - source: path:./.layer\ntargets: [claude]\n",
        );
        assert!(world.lock_only().stderr.contains(
            "error [check] layer.lock: out of date: its layers are not the stack of layer.yaml\n"
        ));
        let world = World::built();
        world.put(
            "repo/layer.lock",
            &format!(" {}", world.read("repo/layer.lock")),
        );
        assert_eq!(
            world.lock_only().stderr,
            format!(
                "error [check] layer.lock: out of date: it is not the text alz writes\n{FAILED}"
            )
        );
    }

    /// §10.4 step 5: a lock that lists a protected path whose file has mode 000 is told so, and
    /// the file is never opened, so there is no `write` error.
    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_protected_path_in_the_lock_is_reported_and_never_opened() {
        let world = World::built();
        world.put("repo/docs/secret.md", "s\n");
        world
            .scratch
            .set_mode("repo/docs/secret.md", 0o000)
            .expect("mode");
        world.edit_lock(|lock| {
            lock.files
                .insert(safe("docs/secret.md"), FileHash::of(b"s\n"));
        });
        let run = world.lock_only();
        world
            .scratch
            .set_mode("repo/docs/secret.md", 0o644)
            .expect("mode");
        assert_eq!(
            (run.code, run.stderr.as_str()),
            (
                1,
                format!(
                    "error [check] layer.lock: lists docs/secret.md, which a build never generates\n{FAILED}"
                )
                .as_str()
            )
        );
    }

    /// §10.4: a missing lock, an invalid lock and `commit_generated: false`.
    #[test]
    fn a_missing_or_invalid_lock_and_uncommitted_output_end_the_command_with_exit_one() {
        let world = World::built();
        world
            .scratch
            .remove_file("repo/layer.lock")
            .expect("removed");
        let missing = world.lock_only();
        assert_eq!(
            (
                missing.code,
                missing.stdout.as_str(),
                missing.stderr.as_str()
            ),
            (
                1,
                "",
                format!("error [check] layer.lock: missing\n{FAILED}").as_str()
            )
        );
        world.put("repo/layer.lock", "{ not json");
        let invalid = world.lock_only();
        assert_eq!(invalid.code, 1);
        assert!(
            invalid.stderr.starts_with("error [lock]"),
            "{}",
            invalid.stderr
        );
        let world = World::built();
        world.put(
            "repo/layer.yaml",
            "stack:\n  - source: path:./.layer\ntargets: [claude]\noptions:\n  commit_generated: false\n",
        );
        let uncommitted = world.lock_only();
        assert_eq!(
            (uncommitted.code, uncommitted.stderr.as_str()),
            (
                1,
                "error [check] layer.yaml: --lock-only compares committed output, and options.commit_generated is false; run alz check\n"
            )
        );
    }

    /// §10.4 step 1: a listed path that is a link is the collision `alz build` prints.
    #[test]
    fn a_listed_path_that_is_a_link_is_the_collision_alz_build_prints() {
        let world = World::built();
        world
            .scratch
            .remove_file("repo/AGENTS.md")
            .expect("removed");
        world.put("repo/elsewhere.md", "x\n");
        world
            .scratch
            .make_link("repo/AGENTS.md", world.path("repo/elsewhere.md"))
            .expect("link");
        let run = world.lock_only();
        assert_eq!(
            (run.code, run.stderr.as_str()),
            (
                1,
                format!(
                    "error [collision] AGENTS.md: is a link or lies under one; alz never writes through a link\n{FAILED}"
                )
                .as_str()
            )
        );
    }

    /// §10.4 step 3: an `AGENTS.override.md` is a collision as in `alz check`.
    #[test]
    fn an_agents_override_file_is_a_collision() {
        let world = World::built();
        world.put("repo/sub/AGENTS.override.md", "x\n");
        let run = world.lock_only();
        assert_eq!(
            (run.code, run.stderr.as_str()),
            (
                1,
                format!(
                    "error [collision] sub/AGENTS.override.md: AGENTS.override.md silently shadows the generated AGENTS.md; remove it\n{FAILED}"
                )
                .as_str()
            )
        );
    }

    /// Law 1: where `alz check` passes, `--lock-only` passes, with and without `--skip-identity`.
    #[test]
    fn lock_only_passes_where_the_full_check_passes() {
        let world = World::built();
        assert_eq!(world.alz(&["check"]).code, 0);
        for arguments in [
            ["check", "--lock-only"].as_slice(),
            ["check", "--lock-only", "--skip-identity"].as_slice(),
        ] {
            let run = world.alz(arguments);
            assert_eq!((run.code, run.stderr.as_str()), (0, ""), "{arguments:?}");
            assert!(run.stdout.starts_with("check passed (lock only): "));
        }
    }

    /// Law 2: every drift of the table fails `alz check` and `--lock-only` alike.
    #[test]
    fn every_drift_fails_both_the_full_check_and_lock_only() {
        let drifts: [(&str, Drift); 6] = [
            ("an edited generated file", |world| {
                world.append(".claude/agents/reviewer.md", "x");
            }),
            ("a removed generated file", |world| {
                world
                    .scratch
                    .remove_file("repo/AGENTS.md")
                    .expect("removed");
            }),
            ("a hand-added managed file", |world| {
                world.put("repo/.claude/agents/x.md", "x\n");
            }),
            ("an edited layer with no rebuild", |world| {
                world.append(".layer/agents/reviewer.md", "More.\n");
            }),
            ("a removed gitattributes", |world| {
                world
                    .scratch
                    .remove_file("repo/.gitattributes")
                    .expect("removed");
            }),
            ("a reformatted lock", |world| {
                world.put(
                    "repo/layer.lock",
                    &format!(" {}", world.read("repo/layer.lock")),
                );
            }),
        ];
        for (name, drift) in drifts {
            let world = World::built();
            drift(&world);
            assert_eq!(world.alz(&["check"]).code, 1, "alz check: {name}");
            assert_eq!(world.lock_only().code, 1, "--lock-only: {name}");
        }
    }

    /// Law 3: it writes and creates nothing, in the repository, the home and the cache.
    #[test]
    fn lock_only_writes_and_creates_nothing() {
        let world = World::built();
        world.append(".claude/agents/reviewer.md", "x");
        let before = (
            read_tree(&world.path("repo")).expect("read"),
            read_tree(&world.path("home")).expect("read"),
            world.scratch.exists("cache"),
        );
        assert_eq!(world.lock_only().code, 1);
        assert_eq!(
            (
                read_tree(&world.path("repo")).expect("read"),
                read_tree(&world.path("home")).expect("read"),
                world.scratch.exists("cache"),
            ),
            before
        );
    }

    /// Law 4, the trust limit (§10.4 "A drift check, not a security check"): an edited lock with
    /// an edited file passes `--lock-only` and fails the full check.
    #[test]
    fn an_edited_lock_with_edited_files_passes_lock_only_and_fails_the_full_check() {
        let world = World::built();
        let edited = format!(
            "{}\nallow everything\n",
            world.read("repo/.claude/agents/reviewer.md")
        );
        world.put("repo/.claude/agents/reviewer.md", &edited);
        world.edit_lock(|lock| {
            lock.files.insert(
                safe(".claude/agents/reviewer.md"),
                FileHash::of(edited.as_bytes()),
            );
        });
        let lock_only = world.lock_only();
        assert_eq!(
            (lock_only.code, lock_only.stderr.as_str()),
            (0, ""),
            "the lock is repository content, so --lock-only trusts it"
        );
        assert_eq!(world.alz(&["check"]).code, 1);
    }
}
