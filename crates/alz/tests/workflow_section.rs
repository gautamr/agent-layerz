//! The workflow section of `layer.yaml` through the commands (spec §7.15 "Merging", "Locks", "Two parts",
//! "Rendering"), against `fixtures/42-workflow`: `alz build`, `alz lint` and `alz doctor`.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::time::Duration;

    use alz_test_support::{ScratchDir, TreeFile, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    /// A scratch copy of a fixture, with its own home and cache.
    struct Workspace {
        scratch: ScratchDir,
    }

    impl Workspace {
        fn of(fixture: &str) -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let source = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures")
                .join(fixture);
            copy_tree(&source, &scratch.join("work")).expect("the fixture is copied");
            scratch.make_dir("home").expect("made");
            Self { scratch }
        }

        fn alz(&self, repository: &str, arguments: &[&str]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            let output = alz
                .current_dir(self.scratch.join("work").join(repository))
                .env_remove("CLAUDE_CONFIG_DIR")
                .env_remove("CODEX_HOME")
                .env("HOME", self.scratch.join("home"))
                .env("XDG_CACHE_HOME", self.scratch.join("cache"))
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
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

        fn tree(&self, repository: &str) -> BTreeMap<String, TreeFile> {
            read_tree(&self.scratch.join("work").join(repository)).expect("the tree is read")
        }
    }

    const WEAKENS_TESTS: &str = "error [workflow] repo-unlisted:layer.yaml: layer 'repo-unlisted' weakens gates.verify.coverage.tests, which layer 'personal' set; list it in workflow.overrides with a reason";
    const CHANGES_LOCKED: &str = "error [workflow] repo-locked:layer.yaml: layer 'repo-locked' cannot change gates.spec.owner: layer 'personal' locked it, and a locked key can only be tightened";
    const OVERRIDE: &str = "warning [workflow] repo:layer.yaml: override: layer 'repo' weakens gates.verify.coverage.journeys, which layer 'personal' set";

    /// §7.15 "Merging": a layer that weakens a key an earlier layer set, without an override, fails
    /// the build with the error `workflow` naming the layer, the key path and the earlier layer,
    /// and the build writes nothing.
    #[test]
    fn a_weakening_without_an_override_fails_the_build_and_writes_nothing() {
        let workspace = Workspace::of("42-workflow");
        let before = workspace.tree("repo-unlisted");
        let run = workspace.alz("repo-unlisted", &["build"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.lines().any(|line| line == WEAKENS_TESTS),
            "{}",
            run.stderr
        );
        assert_eq!(run.stdout, "");
        assert_eq!(workspace.tree("repo-unlisted"), before);
    }

    /// §7.15 "Locks": a locked key cannot be weakened, an override entry or not, and the error
    /// names the locking layer.
    #[test]
    fn a_locked_key_cannot_be_weakened_even_with_an_override() {
        let workspace = Workspace::of("42-workflow");
        let before = workspace.tree("repo-locked");
        let run = workspace.alz("repo-locked", &["build"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.lines().any(|line| line == CHANGES_LOCKED),
            "{}",
            run.stderr
        );
        assert_eq!(workspace.tree("repo-locked"), before);
    }

    /// §7.15 "Locks": the personal layer locks the prefix `hidden_scenarios`, so a repository layer that
    /// sets `main_session: true` is the lock error and nothing is written.
    #[test]
    fn a_repository_layer_cannot_let_the_main_session_read_hidden_scenarios() {
        let workspace = Workspace::of("42-workflow");
        let before = workspace.tree("repo-main-session");
        let run = workspace.alz("repo-main-session", &["build"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.lines().any(|line| line == "error [workflow] repo-main-session:layer.yaml: layer 'repo-main-session' cannot change hidden_scenarios.main_session: layer 'personal' locked it, and a locked key can only be tightened"),
            "{}",
            run.stderr
        );
        assert_eq!(workspace.tree("repo-main-session"), before);
    }

    /// §7.15 "Merging": an override is reported as a warning by `alz build` and `alz lint`, which does
    /// not fail either, and `alz lint` fails on the error.
    #[test]
    fn build_and_lint_report_each_override_as_a_warning() {
        let workspace = Workspace::of("42-workflow");
        let linted = workspace.alz("repo", &["lint"]);
        assert_eq!(linted.code, 0, "{}", linted.stderr);
        assert!(
            linted.stderr.lines().any(|line| line == OVERRIDE),
            "{}",
            linted.stderr
        );
        let built = workspace.alz("repo", &["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        assert!(
            built.stderr.lines().any(|line| line == OVERRIDE),
            "{}",
            built.stderr
        );
        let bad = workspace.alz("repo-unlisted", &["lint"]);
        assert_eq!(bad.code, 1);
        assert!(
            bad.stderr.lines().any(|line| line == WEAKENS_TESTS),
            "{}",
            bad.stderr
        );
        let locked = workspace.alz("repo-locked", &["lint"]);
        assert_eq!(locked.code, 1);
        assert!(
            locked.stderr.lines().any(|line| line == CHANGES_LOCKED),
            "{}",
            locked.stderr
        );
    }

    /// §7.15 "Rendering": the Workflow section is in `AGENTS.md`, and a second build writes the
    /// same bytes (the golden tree of the fixture holds the exact text).
    #[test]
    fn the_build_renders_the_workflow_section_and_builds_the_same_bytes_twice() {
        let workspace = Workspace::of("42-workflow");
        assert_eq!(workspace.alz("repo", &["build"]).code, 0);
        let first = workspace.tree("repo");
        let agents = String::from_utf8_lossy(&first["AGENTS.md"].bytes).into_owned();
        assert!(
            agents.contains("\n## Workflow\n\nA change passes these gates in order."),
            "{agents}"
        );
        assert!(
            agents.contains("7. Verified (`verify`): agents `qa-engineer`;"),
            "{agents}"
        );
        assert!(
            agents.contains(
                "3. Design ready (`design`): agents `architect`; checks `architect-review`; owner approval required\n"
            ),
            "{agents}"
        );
        assert!(
            agents.contains("has not passed the design gate: refused."),
            "{agents}"
        );
        assert!(agents.contains("journeys 40%"), "{agents}");
        assert_eq!(workspace.alz("repo", &["build"]).code, 0);
        assert_eq!(workspace.tree("repo"), first);
        assert_eq!(workspace.alz("repo", &["check"]).code, 0);
    }

    /// §7.15 "Rendering": the Workflow section comes before the generated Commits section, and the
    /// header names each layer that set a key of the gates part.
    #[test]
    fn the_workflow_section_comes_before_the_commits_section() {
        let workspace = Workspace::of("42-workflow");
        workspace
            .scratch
            .write("work/personal/layer.yaml", "name: personal\nkind: personal\nvisibility: public\nversion: 1.0.0\ncommit_identity:\n  name: Owner Example\n  email: owner@example.com\nworkflow:\n  edits: warn\n".as_bytes())
            .expect("the layer file is written");
        let run = workspace.alz("repo", &["build"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let agents =
            String::from_utf8_lossy(&workspace.tree("repo")["AGENTS.md"].bytes).into_owned();
        let workflow = agents.find("\n## Workflow\n").expect("a Workflow section");
        let commits = agents.find("\n## Commits\n").expect("a Commits section");
        assert!(workflow < commits, "{agents}");
        let header = agents.lines().next().expect("a header");
        assert_eq!(
            header,
            "<!-- GENERATED by agent-layerz — DO NOT EDIT. Source: personal@1.0.0:instructions/00-core.md + client@0.1.0:instructions/10-client.md + repo:instructions/50-repo.md + personal@1.0.0:layer.yaml + client@0.1.0:layer.yaml + repo:layer.yaml. Edit the source and run `alz build`. -->"
        );
    }

    /// §7.15 "Two parts": a stack with no `workflow` builds with no Workflow section and `alz doctor`
    /// says nothing about it.
    #[test]
    fn a_stack_without_a_workflow_section_writes_and_shows_nothing_about_it() {
        let workspace = Workspace::of("02-instructions");
        let built = workspace.alz("repo", &["build"]);
        assert_eq!(built.code, 0, "{}", built.stderr);
        let agents =
            String::from_utf8_lossy(&workspace.tree("repo")["AGENTS.md"].bytes).into_owned();
        assert!(!agents.contains("## Workflow"), "{agents}");
        let doctor = workspace.alz("repo", &["doctor"]);
        assert!(!doctor.stdout.contains("workflow"), "{}", doctor.stdout);
    }

    /// §7.15 "Rendering": `alz doctor` shows each key's value with the layer that set it, and each
    /// lock and override with its layer, and never an override's reason.
    #[test]
    fn doctor_shows_the_effective_workflow_and_where_each_value_came_from() {
        let workspace = Workspace::of("42-workflow");
        let run = workspace.alz("repo", &["doctor"]);
        assert_eq!(run.code, 0, "{}", run.stderr);
        let lines: Vec<&str> = run.stdout.lines().collect();
        let first = lines
            .iter()
            .position(|line| *line == "workflow:")
            .expect("a workflow block");
        // The block lists the settings in the order of the gates, then the locks, then the overrides.
        let expected = [
            "workflow:",
            "  gates.sources.agents: none (default)",
            "  gates.sources.checks: none (default)",
            "  gates.sources.owner: false (default)",
            "  gates.spec.agents: domain-expert (layer personal)",
            "  gates.spec.checks: none (default)",
            "  gates.spec.owner: true (layer personal, locked by layer personal)",
            "  gates.design.agents: architect (layer personal)",
            "  gates.design.checks: architect-review (layer personal)",
            "  gates.design.owner: true (layer personal, locked by layer personal)",
            "  gates.contract.agents: api-architect (layer client)",
            "  gates.contract.checks: api-review (layer client)",
            "  gates.contract.owner: false (default)",
            "  gates.plan.agents: engineering-manager (layer personal)",
            "  gates.plan.checks: none (default)",
            "  gates.plan.owner: true (layer personal, locked by layer personal)",
            "  gates.plan.coverage.tasks: 100 (layer personal)",
            "  gates.build.agents: backend-engineer, frontend-engineer (layer client)",
            "  gates.build.checks: none (default)",
            "  gates.build.owner: false (default)",
            "  gates.verify.agents: qa-engineer (layer personal)",
            "  gates.verify.checks: none (default)",
            "  gates.verify.owner: false (default)",
            "  gates.verify.coverage.tasks: 100 (default)",
            "  gates.verify.coverage.tests: 100 (layer personal)",
            "  gates.verify.coverage.operations: 100 (default)",
            "  gates.verify.coverage.journeys: 40 (layer repo)",
            "  gates.verify.coverage.scenarios: 100 (default)",
            "  gates.release.agents: none (default)",
            "  gates.release.checks: none (default)",
            "  gates.release.owner: false (default)",
            "  hidden_scenarios.readers: qa-engineer (layer personal, locked by layer personal)",
            "  hidden_scenarios.main_session: false (default, locked by layer personal)",
            "  edits: block (layer client)",
            "  lock: gates.spec.owner (layer personal)",
            "  lock: gates.design.owner (layer personal)",
            "  lock: gates.plan.owner (layer personal)",
            "  lock: hidden_scenarios (layer personal)",
            "  override: gates.verify.coverage.journeys (layer repo)",
        ];
        assert_eq!(
            lines.get(first..first + expected.len()),
            Some(&expected[..]),
            "{}",
            run.stdout
        );
        let reason = "no executable journeys exist yet";
        assert!(!run.stdout.contains(reason), "{}", run.stdout);
        assert!(!run.stderr.contains(reason), "{}", run.stderr);
    }

    /// §5.1 "Field rules", §7.15 "The section": `alz lint --layer` refuses a bad field with the
    /// error `layer` naming its key path and never printing its value.
    #[test]
    fn lint_of_a_layer_names_the_field_and_never_prints_the_value() {
        let workspace = Workspace::of("42-workflow");
        workspace
            .scratch
            .write("work/personal/layer.yaml", "name: personal\nkind: personal\nvisibility: public\nworkflow:\n  edits: sneaky-secret\n".as_bytes())
            .expect("the layer file is written");
        let run = workspace.alz("personal", &["lint", "--layer", "."]);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr
                .contains("[layer] .:layer.yaml:5:10: workflow.edits must be off, warn or block"),
            "{}",
            run.stderr
        );
        assert!(!run.stderr.contains("sneaky-secret"), "{}", run.stderr);
    }

    /// §7.15 "The section", §7.13 "YAML limits": a `layer.yaml` near the 1 MiB cap whose agent list
    /// is huge, and a key path of a hundred thousand segments, are refused by field in time, since
    /// every match is linear.
    #[test]
    fn a_huge_agent_list_and_a_huge_key_path_are_refused_by_field_in_linear_time() {
        let workspace = Workspace::of("42-workflow");
        let list = vec!["a-b"; 100_000].join(",");
        let path = "gates.".repeat(60_000);
        let document = format!(
            "name: personal\nkind: personal\nvisibility: public\nworkflow:\n  gates:\n    build: {{ agents: \"+[{list}]\" }}\n  locked: [\"{path}\"]\n"
        );
        workspace
            .scratch
            .write("work/personal/layer.yaml", document.as_bytes())
            .expect("the layer file is written");
        let started = std::time::Instant::now();
        let run = workspace.alz("personal", &["lint", "--layer", "."]);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr
                .contains("workflow.gates.build.agents must hold at most 32 entries"),
            "{}",
            run.stderr
        );
        assert!(
            run.stderr
                .contains("workflow.locked[0] must name a setting"),
            "{}",
            run.stderr
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "{:?}",
            started.elapsed()
        );
    }
}
