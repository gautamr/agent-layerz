//! Line ends on a Windows checkout (spec §4.3 "Line ends" and "The `.gitattributes` block",
//! §13 item 34, TASK-151.2): the block of `-text` lines that keeps git from converting a byte of
//! the files alz reads and writes, tested through the binary and real git. Git for Windows sets
//! `core.autocrlf=true`; the tests set it the same way, in a clone or in a global configuration
//! file of their own. Every run has its own home, cache and git configuration, and the layers are
//! local git repositories and folders, so nothing leaves the machine and nothing reads the real
//! git configuration.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_test_support::{ScratchDir, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const BLOCK_START: &str = "# >>> agent-layerz line ends (do not edit this block)";
    const BLOCK_END: &str = "# <<< agent-layerz line ends";
    const OUT_OF_DATE: &str =
        "error [check] .gitattributes: the agent-layerz block is missing or out of date\n";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    /// One machine: a home, a cache, a layer repository and the repository that is built.
    struct World {
        scratch: ScratchDir,
        root: PathBuf,
    }

    fn fixtures() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
    }

    impl World {
        /// The repository of fixture 08 (`repo-unlocked`) as `repo/`, with `layer/` as its
        /// personal layer, a git repository on `main`; the stack names it as a `git:` source
        /// when `from_git` and as a `path:` folder otherwise.
        fn new(from_git: bool) -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let root = scratch.real_path().expect("a real path");
            scratch.make_dirs("home").expect("made");
            let fixture = fixtures().join("08-locked-hook");
            copy_tree(&fixture.join("repo-unlocked"), &root.join("repo")).expect("copied");
            copy_tree(&fixture.join("personal"), &root.join("layer")).expect("copied");
            let world = Self { scratch, root };
            let source = if from_git {
                // An attribute of the layer's own repository, which a checkout would apply.
                world.put("layer/.gitattributes", "* text=auto\n");
                world.git(&world.path("layer"), &["init", "-q"]);
                world.git(&world.path("layer"), &["add", "-A"]);
                world.git(&world.path("layer"), &["commit", "-q", "-m", "layer"]);
                format!("git:file://{}@main", world.path("layer").display())
            } else {
                "path:../layer".to_owned()
            };
            world.put(
                "repo/layer.yaml",
                &format!(
                    "stack:\n  - source: {source}\n  - source: path:./.layer\ntargets: [claude]\n"
                ),
            );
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

        fn text(&self, relative: &str) -> String {
            self.scratch.read_text(relative).expect("read")
        }

        /// `git` with no system or global configuration, and an identity.
        fn git_command(&self, directory: &Path) -> Command {
            let mut command = Command::new("git");
            command
                .current_dir(directory)
                .env_clear()
                .env("PATH", "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin")
                .env("HOME", self.path("home"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_TERMINAL_PROMPT", "0")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args([
                    "-c",
                    "init.defaultBranch=main",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .timeout(Duration::from_secs(60));
            command
        }

        fn git(&self, directory: &Path, arguments: &[&str]) {
            let output = self
                .git_command(directory)
                .args(arguments)
                .output()
                .expect("git runs");
            assert!(
                output.status.success(),
                "git {arguments:?}: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }

        fn git_output(&self, directory: &Path, arguments: &[&str]) -> Vec<u8> {
            let output = self
                .git_command(directory)
                .args(arguments)
                .output()
                .expect("git runs");
            assert!(output.status.success(), "git {arguments:?}");
            output.stdout
        }

        fn alz_in(&self, directory: &Path, arguments: &[&str]) -> Run {
            self.alz_with(directory, arguments, "cache", "/dev/null")
        }

        /// `alz` with the cache folder `cache` below the root and `global` as the global git
        /// configuration file, which a machine's own settings stand for.
        fn alz_with(&self, directory: &Path, arguments: &[&str], cache: &str, global: &str) -> Run {
            let mut command: Command = cargo_bin_cmd!("alz");
            let output = command
                .current_dir(directory)
                .env_clear()
                .env("PATH", "/usr/bin:/bin:/usr/local/bin:/opt/homebrew/bin")
                .env("HOME", self.path("home"))
                .env("XDG_CACHE_HOME", self.path(cache))
                .env("XDG_STATE_HOME", self.path("state"))
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .env("GIT_CONFIG_GLOBAL", global)
                .timeout(Duration::from_secs(60))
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
            self.alz_in(&self.path("repo"), arguments)
        }

        /// A passthrough file of the repo layer: `targets/claude/<name>` is written to `<name>`.
        fn passthrough(&self, name: &str) {
            self.put(&format!("repo/.layer/targets/claude/{name}"), "x\n");
        }

        /// The files below `directory` that hold a carriage return.
        fn files_with_cr(directory: &Path) -> Vec<String> {
            read_tree(directory)
                .expect("the folder is read")
                .into_iter()
                .filter(|(_, file)| file.bytes.contains(&b'\r'))
                .map(|(path, _)| path)
                .collect()
        }

        /// What `git check-attr text` says of `path`: `set`, `unset` or `unspecified`.
        fn text_attribute(&self, path: &str) -> String {
            let output = self.git_output(
                &self.path("repo"),
                &["check-attr", "-z", "text", "--", path],
            );
            let fields: Vec<&[u8]> = output.split(|byte| *byte == 0).collect();
            String::from_utf8_lossy(fields.get(2).expect("path, attribute and value")).into_owned()
        }
    }

    /// Spec §4.3 "Line ends", §13 item 34, TASK-151.2 AC 2: a `core.autocrlf=true` clone of a
    /// built repository, with a hook script and a `git:` layer, holds no carriage return, and
    /// `alz check --skip-identity` passes on it.
    #[test]
    fn a_clone_with_autocrlf_true_of_a_built_repository_has_no_carriage_return_and_passes_check() {
        let world = World::new(true);
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert!(
            world
                .scratch
                .exists("repo/.claude/hooks/personal/scripts/block-secrets.sh")
        );
        let repo = world.path("repo");
        world.git(&repo, &["init", "-q"]);
        world.git(&repo, &["add", "-A"]);
        world.git(&repo, &["commit", "-q", "-m", "built"]);
        let clone = world.path("clone");
        world.git(
            &world.path("home"),
            &[
                "clone",
                "-q",
                "-c",
                "core.autocrlf=true",
                repo.to_str().expect("text"),
                clone.to_str().expect("text"),
            ],
        );
        assert_eq!(World::files_with_cr(&clone), Vec::<String>::new());
        let checked = world.alz_in(&clone, &["check", "--skip-identity"]);
        assert_eq!(
            (checked.code, checked.stderr.as_str()),
            (0, ""),
            "{}",
            checked.stdout
        );
    }

    /// Guards the test above: the same clone of a repository without the block is converted, and
    /// `alz check` fails on it.
    #[test]
    fn the_same_clone_without_the_block_is_converted_and_fails_check() {
        let world = World::new(true);
        assert_eq!(world.alz(&["build"]).code, 0);
        world
            .scratch
            .remove_file("repo/.gitattributes")
            .expect("removed");
        let repo = world.path("repo");
        world.git(&repo, &["init", "-q"]);
        world.git(&repo, &["add", "-A"]);
        world.git(&repo, &["commit", "-q", "-m", "built"]);
        let clone = world.path("clone");
        world.git(
            &world.path("home"),
            &[
                "clone",
                "-q",
                "-c",
                "core.autocrlf=true",
                repo.to_str().expect("text"),
                clone.to_str().expect("text"),
            ],
        );
        assert!(World::files_with_cr(&clone).contains(&"AGENTS.md".to_owned()));
        let checked = world.alz_in(&clone, &["check", "--skip-identity"]);
        assert_eq!(checked.code, 1);
        assert!(
            checked
                .stderr
                .contains("error [check] AGENTS.md: differs from a fresh build"),
            "{}",
            checked.stderr
        );
    }

    /// Spec §4.3 "The `.gitattributes` block": the block goes at the end, in the stated order,
    /// every byte outside it stays, and a second build changes nothing.
    #[test]
    fn a_build_writes_the_block_at_the_end_in_order_and_keeps_every_byte_outside_it() {
        let world = World::new(false);
        world.put("repo/.gitattributes", "* text=auto\r\n*.png binary");
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let written = world.text("repo/.gitattributes");
        let block = format!(
            "{BLOCK_START}\n/.gitattributes -text\n/layer.lock -text\n/layer.yaml -text\n/.layer/** -text\n/.claude/hooks/personal/scripts/block-secrets.sh -text\n/.claude/settings.json -text\n/AGENTS.md -text\n/CLAUDE.md -text\n{BLOCK_END}\n"
        );
        assert_eq!(written, format!("* text=auto\r\n*.png binary\n{block}"));
        assert!(!built.stdout.contains(".gitattributes"), "{}", built.stdout);
        let before = read_tree(&world.path("repo")).expect("read");
        assert_eq!(world.alz(&["build"]).code, 0);
        assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
        assert_eq!(world.alz(&["check"]).code, 0);
    }

    /// Spec §4.3 "The `.gitattributes` block": a block whose marker lines end in CR LF is found
    /// and replaced whole, in `.gitattributes` and in the `.gitignore` block of the same rule.
    #[test]
    fn a_block_checked_out_with_cr_lf_is_replaced_whole_in_both_files() {
        let world = World::new(false);
        world.put(
            "repo/layer.yaml",
            "stack:\n  - source: path:../layer\n  - source: path:./.layer\ntargets: [claude]\noptions:\n  commit_generated: false\n",
        );
        assert_eq!(world.alz(&["build"]).code, 0);
        for file in [".gitattributes", ".gitignore"] {
            let lf = world.text(&format!("repo/{file}"));
            world.put(
                &format!("repo/{file}"),
                &format!("head\r\n{}tail\r\n", lf.replace('\n', "\r\n")),
            );
        }
        let before_check = world.alz(&["check"]);
        assert_eq!(before_check.code, 1);
        assert!(
            before_check.stderr.contains(OUT_OF_DATE),
            "{}",
            before_check.stderr
        );
        assert_eq!(world.alz(&["build"]).code, 0);
        let attributes = world.text("repo/.gitattributes");
        assert!(attributes.starts_with("head\r\ntail\r\n# >>> agent-layerz line ends"));
        assert_eq!(attributes.matches(BLOCK_START).count(), 1);
        assert_eq!(attributes.matches('\r').count(), 2);
        let ignore = world.text("repo/.gitignore");
        assert!(ignore.starts_with("head\r\ntail\r\n# >>> agent-layerz generated"));
        assert_eq!(ignore.matches('\r').count(), 2);
        assert_eq!(world.alz(&["check"]).code, 0);
    }

    /// Spec §10.3 `alz check`: a block that is missing, or edited, is `error [check]
    /// .gitattributes: the agent-layerz block is missing or out of date`, before the lock, and a
    /// build makes it right again.
    #[test]
    fn check_fails_when_the_block_is_removed_or_edited_and_a_build_repairs_it() {
        let world = World::new(false);
        assert_eq!(world.alz(&["build"]).code, 0);
        let good = world.text("repo/.gitattributes");
        for broken in [
            String::new(),
            good.replace("/AGENTS.md -text", "/AGENTS.md text"),
            good.replace("/layer.yaml -text\n", ""),
        ] {
            world.put("repo/.gitattributes", &broken);
            let checked = world.alz(&["check"]);
            assert_eq!(
                (checked.code, checked.stderr.as_str()),
                (
                    1,
                    format!("{OUT_OF_DATE}check failed: run `alz build` and commit the result\n")
                        .as_str()
                ),
            );
            assert_eq!(world.alz(&["build"]).code, 0);
            assert_eq!(world.text("repo/.gitattributes"), good);
            assert_eq!(world.alz(&["check"]).code, 0);
        }
    }

    /// Spec §4.3 "The `.gitattributes` block": a `.gitattributes` that a protected path covers is
    /// left alone, and `alz check` does not ask for a block. That is the opt-out.
    #[test]
    fn a_protected_gitattributes_gets_no_block_and_check_does_not_ask_for_one() {
        let world = World::new(false);
        let manifest = world.text("repo/layer.yaml");
        world.put(
            "repo/layer.yaml",
            &format!("{manifest}protected_paths: [\".gitattributes\"]\n"),
        );
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert!(!world.scratch.exists("repo/.gitattributes"));
        world.put("repo/.gitattributes", "* text=auto\n");
        assert_eq!(world.alz(&["build"]).code, 0);
        assert_eq!(world.text("repo/.gitattributes"), "* text=auto\n");
        let checked = world.alz(&["check"]);
        assert_eq!((checked.code, checked.stderr.as_str()), (0, ""));
    }

    /// Spec §4.3 "The `.gitattributes` block": paths with a space, `*`, `?`, `[`, a double quote
    /// or a non-ASCII letter are quoted, so git reports `text` unset for exactly those paths and
    /// no look-alike path, and no attribute is injected.
    #[test]
    fn quoted_patterns_unset_text_for_exactly_the_generated_paths() {
        let world = World::new(false);
        let odd = [
            "a b.md",
            "x*y.md",
            "q?.md",
            "[z].md",
            "say\"hi\".md",
            "s p.md",
        ];
        for name in odd {
            world.passthrough(name);
        }
        // A repository layer in a folder with a space and a non-ASCII letter in its name.
        world.put(
            "repo/mid caf\u{e9}/layer.yaml",
            "name: mid\nkind: group\nvisibility: private\n",
        );
        world.put(
            "repo/layer.yaml",
            "stack:\n  - source: path:../layer\n  - source: path:./mid caf\u{e9}\n  - source: path:./.layer\ntargets: [claude]\n",
        );
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let repo = world.path("repo");
        world.git(&repo, &["init", "-q"]);
        for name in odd {
            assert_eq!(world.text_attribute(name), "unset", "{name}");
        }
        for name in [
            "AGENTS.md",
            "CLAUDE.md",
            "layer.lock",
            "layer.yaml",
            ".gitattributes",
            ".layer/layer.yaml",
            ".layer/targets/claude/a b.md",
            ".claude/settings.json",
            "mid caf\u{e9}/layer.yaml",
            "mid caf\u{e9}/deeper/x.md",
        ] {
            assert_eq!(world.text_attribute(name), "unset", "{name}");
        }
        // Lookalikes: a glob character in a name never acts as one, and a space never ends the
        // pattern and sets an attribute of the rest.
        for name in [
            "xay.md",
            "qz.md",
            "z.md",
            "a",
            "s",
            "other.md",
            "docs.md",
            "say.md",
            "mid.md",
            "mid caf.md",
        ] {
            assert_eq!(world.text_attribute(name), "unspecified", "{name}");
        }
        let injected = world.git_output(&repo, &["check-attr", "-z", "-a", "--", "s"]);
        assert_eq!(
            injected,
            Vec::<u8>::new(),
            "an attribute named p.md was set"
        );
    }

    /// Spec §10.3 `alz diff`: the block change comes before `layer.lock`, and `no changes` needs
    /// the block to be current.
    #[test]
    fn diff_shows_the_block_before_the_lock_and_says_no_changes_only_when_it_is_current() {
        let world = World::new(false);
        let first = world.alz(&["diff"]);
        assert_eq!(first.code, 0, "{}", first.stderr);
        let attributes = first
            .stdout
            .find("--- a/.gitattributes")
            .expect("the block");
        let lock = first.stdout.find("--- a/layer.lock").expect("the lock");
        assert!(attributes < lock, "{}", first.stdout);
        assert!(first.stdout.contains(&format!("+{BLOCK_START}\n")));
        assert_eq!(world.alz(&["build"]).code, 0);
        assert_eq!(world.alz(&["diff"]).stdout, "no changes\n");
        world.put("repo/.gitattributes", "");
        let removed = world.alz(&["diff"]);
        assert!(
            removed.stdout.contains("--- a/.gitattributes"),
            "{}",
            removed.stdout
        );
        assert!(
            !removed.stdout.contains("--- a/layer.lock"),
            "{}",
            removed.stdout
        );
        assert!(!removed.stdout.contains("no changes"), "{}", removed.stdout);
    }

    /// Spec §4.3 "The `.gitattributes` block": a layer file that would be written to
    /// `.gitattributes` is the error `passthrough`, and nothing is written.
    #[test]
    fn a_passthrough_file_for_gitattributes_is_the_error_passthrough_and_nothing_is_written() {
        let world = World::new(false);
        world.passthrough(".gitattributes");
        let before = read_tree(&world.path("repo")).expect("read");
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 1);
        assert!(
            built.stderr.contains(
                "error [passthrough] shop-api:targets/claude/.gitattributes: passthrough .gitattributes collides with a generated file\n"
            ),
            "{}",
            built.stderr
        );
        assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
    }

    /// Spec §4.3 "The `.gitattributes` block": a `.gitattributes` that is not UTF-8 text is a
    /// collision, and nothing is written.
    #[test]
    fn a_gitattributes_that_is_not_utf_8_is_a_collision_and_nothing_is_written() {
        let world = World::new(false);
        world
            .scratch
            .write("repo/.gitattributes", [0xff_u8, 0xfe])
            .expect("written");
        let before = read_tree(&world.path("repo")).expect("read");
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 1);
        assert!(
            built
                .stderr
                .contains("error [collision] .gitattributes: is not valid UTF-8 text\n"),
            "{}",
            built.stderr
        );
        assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
    }

    /// Spec §6 "A cached git entry": a `git:` layer is written to `git2-<hash>@<sha>` from its
    /// blobs, with the modes of the tree, no `.git` and no temporary clone left.
    #[test]
    fn a_git_layer_is_written_from_its_blobs_with_the_tree_s_modes_and_no_clone_left() {
        let world = World::new(true);
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let names = world.scratch.list("cache/agent-layerz");
        assert_eq!(names.len(), 1, "{names:?}");
        let entry = names.first().expect("an entry");
        assert!(entry.starts_with("git2-"), "{names:?}");
        let files = read_tree(&world.path("cache/agent-layerz").join(entry)).expect("read");
        assert_eq!(
            files.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                ".gitattributes",
                "hooks/hooks.yaml",
                "hooks/scripts/block-secrets.sh",
                "hooks/scripts/format.sh",
                "layer.yaml"
            ]
        );
        assert!(files["hooks/scripts/block-secrets.sh"].executable);
        assert!(!files["layer.yaml"].executable);
        assert!(
            !world
                .scratch
                .exists(format!("cache/agent-layerz/{entry}/.git"))
        );
    }

    /// Spec §6, TASK-151.2 AC 3: whatever the machine's git configuration says (`core.autocrlf`,
    /// `core.eol` with an in-tree `* text=auto`, a global attributes file with `* text eol=crlf`),
    /// a fresh fetch gives the same entry bytes and the same `layer.lock`.
    #[test]
    fn a_git_layer_fetched_under_any_line_end_setting_gives_the_same_entry_and_the_same_lock() {
        let world = World::new(true);
        world.put("layer/hooks/scripts/format.sh", "#!/bin/sh\necho x\n");
        world.git(&world.path("layer"), &["add", "-A"]);
        world.git(&world.path("layer"), &["commit", "-q", "-m", "more"]);
        let attributes = world.path("crlf-attributes");
        world.put("crlf-attributes", "* text eol=crlf\n");
        let settings = [
            ("none", "[user]\n\tname = x\n".to_owned()),
            ("autocrlf", "[core]\n\tautocrlf = true\n".to_owned()),
            ("eol", "[core]\n\teol = crlf\n".to_owned()),
            (
                "attributes",
                format!("[core]\n\tattributesFile = {}\n", attributes.display()),
            ),
        ];
        copy_tree(&world.path("repo"), &world.path("pristine")).expect("copied");
        let outcomes: Vec<_> = settings
            .iter()
            .map(|(name, config)| {
                let repo = world.path(&format!("run-{name}"));
                copy_tree(&world.path("pristine"), &repo).expect("copied");
                world.put(&format!("global-{name}"), config);
                let cache = format!("cache-{name}");
                let built = world.alz_with(
                    &repo,
                    &["build"],
                    &cache,
                    world
                        .path(&format!("global-{name}"))
                        .to_str()
                        .expect("text"),
                );
                assert_eq!(built.code, 0, "{name}: {}", built.stderr);
                let names = world.scratch.list(format!("{cache}/agent-layerz"));
                let entry = names.first().expect("an entry").clone();
                (
                    name,
                    entry.clone(),
                    read_tree(&world.path(&format!("{cache}/agent-layerz/{entry}"))).expect("read"),
                    world.text(&format!("run-{name}/layer.lock")),
                )
            })
            .collect();
        let (_, first_entry, first_files, first_lock) = outcomes.first().expect("a run");
        assert!(
            first_files
                .values()
                .all(|file| !file.bytes.contains(&b'\r'))
        );
        for (name, entry, files, lock) in &outcomes {
            assert_eq!(entry, first_entry, "{name}");
            assert_eq!(files, first_files, "{name}");
            assert_eq!(lock, first_lock, "{name}");
        }
    }

    /// Spec §6: an entry of the earlier name `git-` is ignored and never removed; the layer is
    /// fetched again under `git2-`.
    #[test]
    fn an_older_git_entry_is_ignored_and_stays_and_the_layer_is_fetched_again() {
        let world = World::new(true);
        let old = format!(
            "cache/agent-layerz/git-{}@{}",
            "0".repeat(64),
            "0".repeat(40)
        );
        world.put(&format!("{old}/layer.yaml"), "name: stale\n");
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert_eq!(world.text(&format!("{old}/layer.yaml")), "name: stale\n");
        let names = world.scratch.list("cache/agent-layerz");
        assert_eq!(
            names
                .iter()
                .filter(|name| name.starts_with("git2-"))
                .count(),
            1
        );
        assert_eq!(
            names.iter().filter(|name| name.starts_with("git-")).count(),
            1
        );
    }

    /// Spec §4.3 "Line ends": a hook script, a skill file and a passthrough file that start with
    /// `#!` and hold a carriage return each give the warning `line-ends`, and are still copied
    /// byte for byte.
    #[test]
    fn a_script_with_a_carriage_return_is_warned_and_copied_byte_for_byte() {
        let world = World::new(false);
        let script = "#!/bin/sh\r\nexit 0\r\n";
        world.put("layer/hooks/scripts/block-secrets.sh", script);
        world.put(
            "repo/.layer/skills/s/SKILL.md",
            "---\nname: s\ndescription: d\n---\nbody\n",
        );
        world.put("repo/.layer/skills/s/scripts/run.sh", script);
        world.put("repo/.layer/targets/claude/tool.sh", script);
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let message = "starts with '#!' and holds a carriage return; a shell reads it as part of each line, so the script fails to run; save it with LF line ends";
        for place in [
            "personal:hooks/scripts/block-secrets.sh",
            "shop-api:skills/s/scripts/run.sh",
            "shop-api:targets/claude/tool.sh",
        ] {
            let line = format!("warning [line-ends] {place}: {message}\n");
            assert!(built.stderr.contains(&line), "{place}: {}", built.stderr);
        }
        for copied in [
            ".claude/hooks/personal/scripts/block-secrets.sh",
            ".claude/skills/s/scripts/run.sh",
            "tool.sh",
        ] {
            assert_eq!(world.text(&format!("repo/{copied}")), script, "{copied}");
        }
        assert_eq!(world.alz(&["check"]).code, 0);
    }

    /// Spec §4.3 "The `.gitignore` block", "The `.gitattributes` block": a start line without its
    /// end line, or the other way round, is a collision that names the file; the file, the whole
    /// repository and the lock stay as they were, build after build, and `alz check` fails.
    #[test]
    fn an_orphan_marker_is_a_collision_and_the_users_lines_are_kept_by_every_build() {
        for (file, start, mine) in [
            (".gitattributes", BLOCK_START, "*.png binary\n"),
            (
                ".gitignore",
                "# >>> agent-layerz generated (do not edit this block)",
                "target/\n",
            ),
        ] {
            let world = World::new(false);
            let manifest = world.text("repo/layer.yaml");
            world.put(
                "repo/layer.yaml",
                &format!("{manifest}options:\n  commit_generated: false\n"),
            );
            world.put(
                &format!("repo/{file}"),
                &format!("{mine}{start}\n/old\n{mine}"),
            );
            let before = read_tree(&world.path("repo")).expect("read");
            let collision = format!(
                "error [collision] {file}: holds an agent-layerz block whose start and end lines do not match (one is missing, repeated or out of order); fix or remove the block by hand, and alz changes nothing in this file\n"
            );
            for _ in 0..2 {
                let built = world.alz(&["build"]);
                assert_eq!(built.code, 1, "{file}: {}", built.stderr);
                assert!(
                    built.stderr.contains(&collision),
                    "{file}: {}",
                    built.stderr
                );
                assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
            }
            assert_eq!(world.alz(&["check"]).code, 1, "{file}");
            assert_eq!(read_tree(&world.path("repo")).expect("read"), before);
        }
    }

    /// Spec §4.3: a comment line that holds the marker text is not a marker, so the block is
    /// still written after it and the comment is kept.
    #[test]
    fn a_comment_holding_the_marker_text_is_kept_and_does_not_stop_the_block() {
        let world = World::new(false);
        let comment = format!("# the block starts at {BLOCK_START} and ends at {BLOCK_END}\n");
        world.put("repo/.gitattributes", &comment);
        let built = world.alz(&["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert!(world.text("repo/.gitattributes").starts_with(&comment));
        assert_eq!(world.alz(&["check"]).code, 0);
    }
}
