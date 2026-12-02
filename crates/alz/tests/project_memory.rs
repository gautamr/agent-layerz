//! The project memory store at the command line (spec §7.14 "The store" and "Wiring each target",
//! §5.2 `memory`, §7.9 generated keys, §10.3 `alz ls` and `alz doctor`), against
//! `fixtures/41-project-memory`. The fixture is copied into a scratch folder for each run; each run
//! has its own `HOME` and `XDG_*` folders and a `PATH` with no tool in it that the build needs.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    use alz_test_support::{ScratchDir, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const CLIENT_STORE: &str = "~/.local/share/agent-layerz/memory/client/billing-api/";
    const NO_CLIENT_STORE: &str = "~/.local/share/agent-layerz/memory/_/billing-api/";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    /// A copy of fixture 41 in an isolated world.
    struct World {
        scratch: ScratchDir,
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
            Self { scratch }
        }

        fn repo(&self, name: &str) -> PathBuf {
            self.scratch.join("work").join(name)
        }

        fn home(&self) -> PathBuf {
            self.scratch.join("home")
        }

        /// Replaces a file below `work/`.
        fn write(&self, path: &str, text: &str) {
            self.scratch
                .write(format!("work/{path}"), text)
                .expect("written");
        }

        fn read(&self, path: &str) -> String {
            self.scratch
                .read_text(format!("work/{path}"))
                .expect("the file is there")
        }

        fn alz(&self, repo: &str, arguments: &[&str], extra: &[(&str, &Path)]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            alz.current_dir(self.repo(repo))
                .env_clear()
                .env("PATH", self.scratch.join("none"))
                .env("HOME", self.home())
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

        fn build(&self, repo: &str) -> Run {
            self.alz(repo, &["build"], &[])
        }
    }

    /// Spec §7.14 "Wiring each target": a repository with `memory.id` gets `autoMemoryDirectory`
    /// in `.claude/settings.json`, written from `~/`, and the one line in `AGENTS.md`.
    #[test]
    fn a_repository_with_memory_id_builds_the_key_and_the_agents_md_line() {
        let world = World::new();
        let run = world.build("repo-client");
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stderr, "");
        assert_eq!(
            world.read("repo-client/.claude/settings.json"),
            format!("{{\n  \"autoMemoryDirectory\": \"{CLIENT_STORE}\"\n}}\n")
        );
        let agents = world.read("repo-client/AGENTS.md");
        assert!(
            agents.contains(&format!(
                "## Project memory\n\nProject memory is kept outside this repository, in `{CLIENT_STORE}`; the latest handoff is `{CLIENT_STORE}handoff/latest.md`.\n"
            )),
            "{agents}"
        );
    }

    /// Spec §7.14 "The store": `<client>` is `_` when the stack has no client layer.
    #[test]
    fn a_stack_without_a_client_layer_uses_an_underscore_for_the_client() {
        let world = World::new();
        assert_eq!(world.build("repo-no-client").code, 0);
        assert!(
            world
                .read("repo-no-client/.claude/settings.json")
                .contains(NO_CLIENT_STORE)
        );
        assert!(
            world
                .read("repo-no-client/AGENTS.md")
                .contains(&format!("`{NO_CLIENT_STORE}handoff/latest.md`"))
        );
    }

    /// Spec §7.14 "The store": the store lies outside every account folder, so two account
    /// folders, and two homes, resolve to the same store: the committed text is the same bytes on
    /// every machine and for every account, and the build writes nothing outside the repository.
    #[test]
    fn two_account_folders_resolve_to_the_same_store() {
        let first = World::new();
        let second = World::new();
        let account_a = first.home().join(".claude-account-a");
        let account_b = second.home().join(".claude-account-b");
        let home_before = read_tree(&first.home()).expect("the home is read");
        let a = first.alz(
            "repo-client",
            &["build"],
            &[("CLAUDE_CONFIG_DIR", &account_a)],
        );
        let b = second.alz(
            "repo-client",
            &["build"],
            &[("CLAUDE_CONFIG_DIR", &account_b)],
        );
        assert_eq!((a.code, b.code), (0, 0), "{} {}", a.stderr, b.stderr);
        for file in ["AGENTS.md", ".claude/settings.json", "layer.lock"] {
            let path = format!("repo-client/{file}");
            assert_eq!(first.read(&path), second.read(&path), "{file}");
        }
        let settings = first.read("repo-client/.claude/settings.json");
        assert!(settings.contains(CLIENT_STORE));
        assert!(!settings.contains("account-a") && !settings.contains("account"));
        let listed = |world: &World, account: &Path| {
            world
                .alz("repo-client", &["ls"], &[("CLAUDE_CONFIG_DIR", account)])
                .stdout
        };
        assert_eq!(listed(&first, &account_a), listed(&second, &account_b));
        // Nothing was written under the home, the store included.
        assert_eq!(
            read_tree(&first.home()).expect("the home is read"),
            home_before
        );
    }

    /// Spec §5.2 `memory`, §7.14: without `memory.id` the build has no key and no section.
    #[test]
    fn without_memory_id_nothing_about_memory_is_written() {
        let world = World::new();
        world.write(
            "repo-client/layer.yaml",
            "stack:\n  - source: path:../personal\n  - source: path:../client\n  - source: path:./.layer\ntargets: [claude]\n",
        );
        assert_eq!(world.build("repo-client").code, 0);
        let agents = world.read("repo-client/AGENTS.md");
        assert!(!agents.contains("memory") && !agents.contains("Project memory"));
        assert!(
            !read_tree(&world.repo("repo-client"))
                .expect("the repository is read")
                .contains_key(".claude/settings.json")
        );
        let listed = world.alz("repo-client", &["ls"], &[]).stdout;
        assert!(!listed.contains("memory"), "{listed}");
        let doctor = world.alz("repo-client", &["doctor"], &[]).stdout;
        assert!(!doctor.contains("memory"), "{doctor}");
    }

    /// Spec §5.2 "Field rules", §7.14 "The store": a `memory.id` that breaks the account name rule
    /// is a `manifest` error that names `memory.id` and never prints the value, and nothing is
    /// written.
    #[test]
    fn a_memory_id_that_is_not_an_account_name_fails_the_build_without_printing_it() {
        for id in ["Billing_API", "../escape", "AKIAIOSFODNN7EXAMPLE"] {
            let world = World::new();
            world.write(
                "repo-client/layer.yaml",
                &format!(
                    "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\nmemory:\n  id: \"{id}\"\n"
                ),
            );
            let before = read_tree(&world.repo("repo-client")).expect("read");
            let run = world.build("repo-client");
            assert_eq!(run.code, 1, "{id}");
            assert!(
                run.stderr
                    .contains("error [manifest] layer.yaml:6:7: memory.id must be an account name"),
                "{}",
                run.stderr
            );
            assert!(!run.stderr.contains(id) && !run.stdout.contains(id));
            assert_eq!(
                read_tree(&world.repo("repo-client")).expect("read"),
                before,
                "{id}"
            );
        }
    }

    /// Spec §7.14 "Wiring each target": `autoMemoryDirectory` is a generated key; a layer that sets
    /// it in `settings.yaml` gets the error of §7.9 that names the layer, with or without
    /// `memory.id`, and the build writes nothing.
    #[test]
    fn a_layer_that_sets_auto_memory_directory_in_settings_yaml_fails_the_build_naming_it() {
        for repo in ["repo-client", "repo-no-client"] {
            let world = World::new();
            world.write(
                &format!("{repo}/.layer/settings.yaml"),
                "claude:\n  autoMemoryDirectory: /elsewhere/\n",
            );
            let before = read_tree(&world.repo(repo)).expect("read");
            let run = world.build(repo);
            assert_eq!(run.code, 1, "{repo}");
            assert!(
                run.stderr.contains(
                    "error [settings] repo:settings.yaml:2:3: 'claude.autoMemoryDirectory' is set through memory.id in the repo manifest"
                ),
                "{}",
                run.stderr
            );
            assert!(!run.stderr.contains("elsewhere"));
            assert_eq!(read_tree(&world.repo(repo)).expect("read"), before);
        }
    }

    /// Spec §7.14 "Wiring each target": a layer that sets the floor `block_reads_outside` together
    /// with `memory` gets a build warning; the build still succeeds and writes the key.
    #[test]
    fn a_layer_that_sets_the_block_reads_floor_with_memory_gets_a_build_warning() {
        let world = World::new();
        world.write("personal/permissions.yaml", "block_reads_outside: true\n");
        let run = world.build("repo-client");
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert!(
            run.stderr
                .starts_with("warning [claude-memory] personal:permissions.yaml: layer 'personal' sets block_reads_outside"),
            "{}",
            run.stderr
        );
        let settings = world.read("repo-client/.claude/settings.json");
        assert!(settings.contains("\"blockReadsOutsideWorkingDirectories\": true"));
        assert!(settings.contains(CLIENT_STORE));
        // Without `memory` the same layer gets no warning.
        let without = World::new();
        without.write("personal/permissions.yaml", "block_reads_outside: true\n");
        without.write(
            "repo-client/layer.yaml",
            "stack:\n  - source: path:../personal\n  - source: path:./.layer\ntargets: [claude]\n",
        );
        let quiet = without.build("repo-client");
        assert_eq!((quiet.code, quiet.stderr.as_str()), (0, ""));
    }

    /// Spec §7.14 "The store": two client layers leave no one client, so the build fails with the
    /// error `memory` naming both and writes nothing.
    #[test]
    fn several_client_layers_fail_the_build_with_the_error_memory() {
        let world = World::new();
        world.scratch.make_dir("work/client-b").expect("made");
        world.write(
            "client-b/layer.yaml",
            "name: client-b\nkind: client\nvisibility: private\nversion: 0.1.0\n",
        );
        world.write(
            "repo-client/layer.yaml",
            "stack:\n  - source: path:../personal\n  - source: path:../client\n  - source: path:../client-b\n  - source: path:./.layer\ntargets: [claude]\nmemory:\n  id: billing-api\n",
        );
        let before = read_tree(&world.repo("repo-client")).expect("read");
        let run = world.build("repo-client");
        assert_eq!(run.code, 1);
        assert!(
            run.stderr.contains(
                "error [memory] layer.yaml: layers 'client', 'client-b' are all client layers that may declare an account, so memory.id has no one client for its store; the stack may have only one"
            ),
            "{}",
            run.stderr
        );
        assert_eq!(read_tree(&world.repo("repo-client")).expect("read"), before);
    }

    /// Spec §7.14, §10.3: `alz ls` shows the store as a seventh section, and `alz doctor` shows its
    /// path and whether the folder exists, as a line that is no problem.
    #[test]
    fn ls_and_doctor_show_the_store() {
        let world = World::new();
        assert_eq!(world.build("repo-client").code, 0);
        let listed = world.alz("repo-client", &["ls"], &[]);
        assert_eq!(listed.code, 0);
        assert!(
            listed.stdout.ends_with(&format!(
                "mcp (0)\nmemory (2)\n  {:<28} {CLIENT_STORE}\n  {:<28} project (memory.id)\n",
                "store", "mode"
            )),
            "{}",
            listed.stdout
        );
        let doctor = world.alz("repo-client", &["doctor"], &[]);
        assert_eq!(doctor.code, 0, "{}", doctor.stdout);
        assert!(
            doctor
                .stdout
                .contains(&format!("memory store: {CLIENT_STORE} (not created yet)\n")),
            "{}",
            doctor.stdout
        );
        world.scratch.make_dir("home/.local").expect("made");
        world.scratch.make_dir("home/.local/share").expect("made");
        for folder in [
            "agent-layerz",
            "agent-layerz/memory",
            "agent-layerz/memory/client",
            "agent-layerz/memory/client/billing-api",
        ] {
            world
                .scratch
                .make_dir(format!("home/.local/share/{folder}"))
                .expect("made");
        }
        let after = world.alz("repo-client", &["doctor"], &[]);
        assert!(
            after
                .stdout
                .contains(&format!("memory store: {CLIENT_STORE} (exists)\n")),
            "{}",
            after.stdout
        );
        assert_eq!(after.code, 0);
    }
}
