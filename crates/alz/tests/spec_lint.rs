//! `alz spec lint` at the command line (spec §9.6 "Spec rules", §10, §10.1), against
//! `fixtures/spec-lint/clean`, a store with no finding. The fixture is copied into a scratch folder
//! for each run, each run has its own `HOME`, and the real `~/.claude*` is never touched.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use alz_core::workflow::Gate;
    #[cfg(unix)]
    use alz_test_support::running_as_root;
    use alz_test_support::{ScratchDir, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    struct World {
        scratch: ScratchDir,
    }

    impl World {
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let fixture =
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/spec-lint/clean");
            copy_tree(&fixture, &scratch.join("repo")).expect("the fixture is copied");
            for folder in ["home", "config", "state", "cache"] {
                scratch.make_dir(folder).expect("made");
            }
            Self { scratch }
        }

        fn put(&self, path: &str, text: &str) -> &Self {
            let path = format!("repo/{path}");
            if let Some(parent) = Path::new(&path).parent() {
                self.scratch.make_dirs(parent).expect("made");
            }
            self.scratch.write(path, text).expect("written");
            self
        }

        fn edit(&self, path: &str, from: &str, to: &str) -> &Self {
            let text = self
                .scratch
                .read_text(format!("repo/{path}"))
                .expect("the file is there");
            assert!(text.contains(from), "{path} holds {from:?}");
            self.put(path, &text.replace(from, to))
        }

        fn lint(&self, arguments: &[&str]) -> Run {
            let mut alz: Command = cargo_bin_cmd!("alz");
            let output = alz
                .current_dir(self.scratch.join("repo"))
                .env_clear()
                .env("PATH", "/usr/bin:/bin")
                .env("HOME", self.scratch.join("home"))
                .env("XDG_CONFIG_HOME", self.scratch.join("config"))
                .env("XDG_STATE_HOME", self.scratch.join("state"))
                .env("XDG_CACHE_HOME", self.scratch.join("cache"))
                .timeout(Duration::from_secs(60))
                .args(["spec", "lint"])
                .args(arguments)
                .output()
                .expect("alz runs and ends in time");
            Run {
                code: output.status.code().expect("an exit code"),
                stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            }
        }
    }

    const CLEAN: &str = "spec lint: 9 files read, 0 findings, 1 open clarification marker\n  specs/orders/screens/order-detail.md: 1 open clarification marker\n";

    /// Spec §9.6 "Findings", §10.1: a store with no finding exits 0, prints no diagnostic and
    /// says how much it read and how many open clarification markers it saw.
    #[test]
    fn a_store_with_no_finding_exits_zero_with_the_summary_on_standard_output() {
        let run = World::new().lint(&[]);
        assert_eq!(
            (run.code, run.stdout.as_str(), run.stderr.as_str()),
            (0, CLEAN, "")
        );
    }

    /// Spec §9.6 "Findings": each finding is `error [spec] <path>:<line>: <RULE> <message>` on
    /// standard error, in the order of path, line and rule, and any finding exits 1.
    #[test]
    fn each_finding_is_a_line_with_its_path_line_and_rule_on_standard_error_and_exits_one() {
        let world = World::new();
        world
            .edit(
                "specs/payments/spec.md",
                "### REQ-PAY-001 Card charge\nWhen the customer pays, the system shall charge the card.",
                "### REQ-PAY-001 Card charge\nThe system shall be fast.",
            )
            .edit("specs/orders/spec.md", "shall send a receipt", "shall be fast");
        let run = world.lint(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        let lines: Vec<&str> = run.stderr.lines().collect();
        assert!(
            lines
                .iter()
                .all(|line| line.starts_with("error [spec] specs/") && line.contains(": SPEC")),
            "{}",
            run.stderr
        );
        let mut sorted = lines.clone();
        sorted.sort_unstable();
        assert_eq!(lines, sorted, "the order of the report");
        assert!(
            run.stderr
                .contains("error [spec] specs/payments/spec.md:6: SPEC115"),
            "{}",
            run.stderr
        );
        assert!(
            run.stdout.starts_with(&format!(
                "spec lint: 9 files read, {} findings, ",
                lines.len()
            )),
            "{}",
            run.stdout
        );
    }

    /// Spec §9.6 "Findings": the same store gives the same bytes on both streams every time.
    #[test]
    fn two_runs_over_the_same_store_print_the_same_bytes() {
        let world = World::new();
        world.edit(
            "specs/orders/spec.md",
            "shall send a receipt",
            "shall be fast",
        );
        let first = world.lint(&["--scenarios"]);
        let second = world.lint(&["--scenarios"]);
        assert_eq!(first.code, 1);
        assert_eq!(
            (first.code, first.stdout, first.stderr),
            (second.code, second.stdout, second.stderr)
        );
    }

    /// Spec §9.6 "Read limits", "Hidden scenarios": without `--scenarios` no file of
    /// `specs/scenarios/` is listed or read, so nothing about one is printed; with the option the
    /// files are read and the findings about them are printed.
    #[test]
    fn hidden_scenarios_are_read_only_with_the_scenarios_option() {
        let world = World::new();
        world.put(
            "specs/scenarios/orders/refund-limit.md",
            "# refund-limit\nRuns against: staging\n",
        );
        let without = world.lint(&[]);
        assert_eq!((without.code, without.stdout.as_str()), (0, CLEAN));
        assert!(!without.stderr.contains("scenarios"), "{}", without.stderr);
        let with = world.lint(&["--scenarios"]);
        assert_eq!(with.code, 1);
        assert!(
            with.stderr
                .contains("error [spec] specs/scenarios/orders/refund-limit.md:"),
            "{}",
            with.stderr
        );
        assert!(with.stderr.contains("SPEC160"), "{}", with.stderr);
    }

    /// Spec §9.6 "Findings" and §10: `--change` limits the findings to one open change.
    #[test]
    fn change_limits_the_run_to_one_open_change() {
        let world = World::new();
        world
            .edit(
                "specs/orders/spec.md",
                "shall send a receipt",
                "shall be fast",
            )
            .edit(
                "specs/changes/refunds/deltas.md",
                "shall refund the order total",
                "shall be fast",
            );
        let all = world.lint(&[]);
        let one = world.lint(&["--change", "refunds"]);
        assert_eq!((all.code, one.code), (1, 1));
        assert!(
            all.stderr.contains("specs/orders/spec.md"),
            "{}",
            all.stderr
        );
        assert!(
            !one.stderr.contains("specs/orders/spec.md"),
            "{}",
            one.stderr
        );
        assert!(
            one.stderr.contains("specs/changes/refunds/deltas.md"),
            "{}",
            one.stderr
        );
    }

    /// Spec §10 and §10.1: a usage error exits 2 and prints on standard error only: a `--gate`
    /// without `--change`, a gate that is none, a change id that is no kebab name, a change that
    /// is not open, and an unknown option.
    #[test]
    fn a_usage_error_exits_two_with_nothing_on_standard_output() {
        let world = World::new();
        for arguments in [
            &["--gate", "spec"][..],
            &["--change", "refunds", "--gate", "nonsense"],
            &["--change", "refunds", "--gate", "Design"],
            &["--change", "Not_Kebab"],
            &["--change", "no-such-change"],
            &["--bogus"],
        ] {
            let run = world.lint(arguments);
            assert_eq!(
                (run.code, run.stdout.as_str()),
                (2, ""),
                "{arguments:?}: {}",
                run.stderr
            );
            assert!(
                run.stderr.starts_with("error"),
                "{arguments:?}: {}",
                run.stderr
            );
        }
    }

    /// Spec §9.6 "Gates", §7.15 "Gates": `--gate` takes exactly the ids of the eight gates, one
    /// type for the workflow section, spec lint and the command, and the usage error for any other
    /// text lists all eight.
    #[test]
    fn gate_takes_exactly_the_eight_gates_of_the_workflow_and_a_usage_error_lists_them() {
        let world = World::new();
        for gate in Gate::ALL {
            let run = world.lint(&["--change", "refunds", "--gate", gate.id()]);
            assert_eq!(run.code, 0, "{}: {}", gate.id(), run.stderr);
        }
        let refused = world.lint(&["--change", "refunds", "--gate", "deploy"]);
        assert_eq!((refused.code, refused.stdout.as_str()), (2, ""));
        let help = world.lint(&["--help"]);
        assert_eq!(help.code, 0, "{}", help.stderr);
        let gate_help = help
            .stdout
            .lines()
            .skip_while(|line| !line.contains("--gate"))
            .collect::<Vec<_>>()
            .join("\n");
        for gate in Gate::ALL {
            assert!(
                gate_help.contains(gate.id()),
                "{}: {}",
                gate.id(),
                help.stdout
            );
        }
        let listed = Gate::ALL.map(Gate::id).join(", ");
        assert!(refused.stderr.contains(&listed), "{}", refused.stderr);
        assert!(refused.stderr.contains("design"), "{}", refused.stderr);
    }

    /// Spec §9.6 "Untrusted content": a link in the store is reported (SPEC901) and never
    /// followed, so what it points to is not read, and nothing outside the store is touched.
    #[cfg(unix)]
    #[test]
    fn a_link_in_the_store_is_a_finding_and_is_never_followed() {
        let world = World::new();
        world.scratch.make_dirs("outside").expect("made");
        world
            .scratch
            .write("outside/spec.md", "# Outside\n\n## Requirements\n")
            .expect("written");
        world
            .scratch
            .remove_tree("repo/specs/payments")
            .expect("removed");
        world
            .scratch
            .make_link("repo/specs/payments", "../../outside")
            .expect("linked");
        let run = world.lint(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(run.stderr.contains("SPEC901"), "{}", run.stderr);
        assert!(!run.stderr.contains("outside"), "{}", run.stderr);
    }

    /// Spec §9.6 "Untrusted content": the command writes nothing, whatever it finds.
    #[test]
    fn the_command_writes_nothing() {
        let world = World::new();
        world.edit(
            "specs/orders/spec.md",
            "shall send a receipt",
            "shall be fast",
        );
        let before = read_tree(&world.scratch.join("")).expect("read");
        for arguments in [
            &[][..],
            &["--scenarios"],
            &["--change", "refunds", "--gate", "release"],
        ] {
            let _ = world.lint(arguments);
        }
        assert_eq!(read_tree(&world.scratch.join("")).expect("read"), before);
    }

    /// Spec §9.6 "Read limits": a file over 1 MiB is a finding (SPEC902) and is not read.
    #[test]
    fn a_file_over_one_mebibyte_is_a_finding_and_is_not_read() {
        let world = World::new();
        world.put("specs/orders/sources/S-9.md", &"x".repeat(1_048_577));
        let run = world.lint(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr
                .contains("error [spec] specs/orders/sources/S-9.md: SPEC902"),
            "{}",
            run.stderr
        );
    }

    /// Spec §10.1: a repository with no `specs/` is a finding (SPEC101), not a crash.
    #[test]
    fn a_repository_with_no_spec_store_is_a_finding() {
        let world = World::new();
        world.scratch.remove_tree("repo/specs").expect("removed");
        let run = world.lint(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr
                .starts_with("error [spec] specs/README.md: SPEC101"),
            "{}",
            run.stderr
        );
    }

    /// Spec §10.1: a store the operating system refuses to list exits 1 with a `spec` error that
    /// names the path and no rule.
    #[cfg(unix)]
    #[test]
    fn a_store_that_cannot_be_read_exits_one_with_an_error_and_no_rule() {
        if running_as_root() {
            return;
        }
        let world = World::new();
        world
            .scratch
            .set_mode("repo/specs/orders", 0o000)
            .expect("mode");
        let run = world.lint(&[]);
        world
            .scratch
            .set_mode("repo/specs/orders", 0o755)
            .expect("mode");
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(
            run.stderr.starts_with("error [spec] specs/orders"),
            "{}",
            run.stderr
        );
        assert!(!run.stderr.contains("SPEC"), "{}", run.stderr);
    }

    /// Spec §9.6 "Design", "Gates": the design gate needs the change's `design.md`; the finding is
    /// `error [spec] <path>: SPEC170 ...` on standard error, and a run before that gate passes.
    #[test]
    fn the_design_gate_needs_design_md_and_an_earlier_gate_does_not() {
        let world = World::new();
        world
            .scratch
            .remove_file("repo/specs/changes/refunds/design.md")
            .expect("removed");
        let earlier = world.lint(&["--change", "refunds", "--gate", "spec"]);
        assert_eq!((earlier.code, earlier.stderr.as_str()), (0, ""));
        let run = world.lint(&["--change", "refunds", "--gate", "design"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            run.stderr,
            "error [spec] specs/changes/refunds/design.md: SPEC170 the design gate needs design.md\n"
        );
    }

    /// Spec §9.6 "Design": an added requirement that no `Addresses:` line names is SPEC173 at the
    /// design gate, and a requirement id that breaks the grammar in such a line is SPEC110 at any run.
    #[test]
    fn design_md_must_name_each_added_requirement_and_its_addresses_lines_hold_ids() {
        let world = World::new();
        world.edit(
            "specs/changes/refunds/design.md",
            "Addresses: REQ-ORD-001, REQ-ORD-002",
            "Addresses: REQ-ORD-001",
        );
        world.edit(
            "specs/changes/refunds/design.md",
            "The refund total is proved by one test at the service level.\nAddresses: REQ-ORD-002",
            "The refund total is proved by one test at the service level.",
        );
        let plain = world.lint(&["--change", "refunds"]);
        assert_eq!((plain.code, plain.stderr.as_str()), (0, ""));
        let run = world.lint(&["--change", "refunds", "--gate", "design"]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            run.stderr,
            "error [spec] specs/changes/refunds/deltas.md:5: SPEC173 REQ-ORD-002 is not addressed by design.md\n"
        );
        world.edit(
            "specs/changes/refunds/design.md",
            "Addresses: REQ-ORD-001",
            "Addresses: REQ-ORD-1",
        );
        let broken = world.lint(&[]);
        assert_eq!(broken.code, 1, "{}", broken.stderr);
        assert!(
            broken
                .stderr
                .contains("error [spec] specs/changes/refunds/design.md:14: SPEC110 "),
            "{}",
            broken.stderr
        );
    }

    /// Spec §9.6 "Untrusted content", "Findings": a finding names only ids, paths and lines, so the
    /// text of `design.md` never reaches the output.
    #[test]
    fn a_finding_about_design_md_prints_no_text_of_the_file() {
        let world = World::new();
        world.edit(
            "specs/changes/refunds/design.md",
            "The ledger records each refund against its order.",
            "SECRET-WORDS-FROM-A-SOURCE",
        );
        world.edit(
            "specs/changes/refunds/design.md",
            "### ARC-ORD-002 Refund ledger",
            "### ARC-ORD-002",
        );
        let run = world.lint(&[]);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert!(run.stderr.contains("SPEC180"), "{}", run.stderr);
        assert!(
            !run.stderr.contains("SECRET"),
            "{}{}",
            run.stderr,
            run.stdout
        );
    }
}
