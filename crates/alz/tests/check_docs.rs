//! `alz check docs` through the binary (spec §9.5, §10.3, TASK-180.3): each rule of the repo role
//! on a bad fixture and on a clean one, the finding line and its order, the exit codes, the
//! allow-list, and a link that is reported and never followed. Each fixture of
//! `fixtures/docs-check` is copied into a scratch repository with an isolated `HOME`.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use alz_test_support::{ScratchDir, copy_tree, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    /// A scratch folder with the fixture as `repo/` and an isolated home, config, state and cache.
    fn repository(fixture: &str) -> ScratchDir {
        let scratch = ScratchDir::new().expect("a scratch directory");
        for folder in ["home", "config", "state", "cache", "outside"] {
            scratch.make_dirs(folder).expect("made");
        }
        copy_tree(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/docs-check")
                .join(fixture),
            &scratch.join("repo"),
        )
        .expect("the fixture is copied");
        scratch
    }

    fn alz(scratch: &ScratchDir, arguments: &[&str]) -> Run {
        let mut alz: Command = cargo_bin_cmd!("alz");
        let output = alz
            .current_dir(scratch.join("repo"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", scratch.join("home"))
            .env("XDG_CONFIG_HOME", scratch.join("config"))
            .env("XDG_STATE_HOME", scratch.join("state"))
            .env("XDG_CACHE_HOME", scratch.join("cache"))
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

    fn check_docs(scratch: &ScratchDir) -> Run {
        alz(scratch, &["check", "docs"])
    }

    fn stderr_lines(run: &Run) -> Vec<&str> {
        run.stderr.lines().collect()
    }

    fn assert_passes(run: &Run, files: usize) {
        assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
        assert_eq!(run.stderr, "");
        assert_eq!(
            run.stdout,
            format!("docs check passed: role repo, {files} files read\n")
        );
    }

    // ---- AC1: each rule, on a bad fixture and on a clean one ----

    /// Spec §9.5: a repository that follows the rules passes, and says what it read.
    #[test]
    fn a_clean_repository_passes_and_counts_the_docs_it_read() {
        assert_passes(&check_docs(&repository("clean")), 2);
    }

    #[test]
    fn doc101_a_backlog_folder_in_the_root_fails_with_one_finding_for_the_folder_and_not_its_files()
    {
        let run = check_docs(&repository("bad-doc101-task-board"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] backlog/: DOC101 a task board belongs on the hub",
                "docs check failed: 1 finding"
            ]
        );
        assert_eq!(run.stdout, "");
    }

    #[test]
    fn doc101_a_backlog_config_file_in_the_root_fails() {
        let scratch = repository("clean");
        scratch
            .write("repo/backlog.config.yml", "project_name: shop\n")
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] backlog.config.yml: DOC101 a task board belongs on the hub",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc102_a_line_that_names_a_task_by_its_id_fails_with_path_and_line() {
        let run = check_docs(&repository("bad-doc102-task-id"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:10: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc103_a_line_that_narrates_a_move_fails_with_path_and_line() {
        let run = check_docs(&repository("bad-doc103-narration"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:9: DOC103 narrates a move or a review; that history belongs on the hub",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc104_a_changelog_or_history_heading_fails_with_path_and_line() {
        let run = check_docs(&repository("bad-doc104-history-heading"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:11: DOC104 a changelog or history section; that history belongs on the hub",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc105_an_evidence_folder_in_a_doc_folder_fails_and_names_the_folder() {
        let run = check_docs(&repository("bad-doc105-evidence-folder"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub",
                "docs check failed: 1 finding"
            ]
        );
    }

    /// The raw sources are written by the test, so no PDF or image is committed.
    #[test]
    fn doc106_raw_sources_by_name_or_first_bytes_fail_and_a_diagram_in_svg_passes() {
        let scratch = repository("clean");
        scratch
            .write("repo/docs/kickoff.pdf", "%PDF-1.4 a stand-in")
            .expect("written");
        scratch
            .write(
                "repo/docs/shot",
                [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0],
            )
            .expect("written");
        scratch.write("repo/call.VTT", "WEBVTT").expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] call.VTT: DOC106 a raw source (transcript or mail); keep it in the ignored sources folder or on the hub",
                "error [docs] docs/kickoff.pdf: DOC106 a raw source (PDF); keep it in the ignored sources folder or on the hub",
                "error [docs] docs/shot: DOC106 a raw source (image); keep it in the ignored sources folder or on the hub",
                "docs check failed: 3 findings"
            ]
        );
    }

    #[test]
    fn doc107_a_doc_in_a_doc_folder_without_front_matter_fails_and_a_root_doc_needs_none() {
        let run = check_docs(&repository("bad-doc107-no-front-matter"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:1: DOC107 no front matter; add created, last-reviewed and owner",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc108_invalid_front_matter_fails_at_the_line_of_the_key_and_prints_no_value() {
        let run = check_docs(&repository("bad-doc108-invalid-front-matter"));
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:3: DOC108 last-reviewed is not a date written YYYY-MM-DD",
                "error [docs] docs/payments.md:4: DOC108 owner is not a role or a board handle",
                "docs check failed: 2 findings"
            ]
        );
        assert!(!run.stderr.contains("Jane"), "{}", run.stderr);
    }

    /// Every problem of one doc's front matter prints, in the order created, last-reviewed, owner,
    /// also when they are all on line 1.
    #[test]
    fn doc108_every_missing_key_prints_in_the_order_created_last_reviewed_owner() {
        let scratch = repository("clean");
        scratch
            .write("repo/docs/payments.md", "---\nteam: x\n---\n# Payments\n")
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:1: DOC108 created is missing",
                "error [docs] docs/payments.md:1: DOC108 last-reviewed is missing",
                "error [docs] docs/payments.md:1: DOC108 owner is missing",
                "docs check failed: 3 findings"
            ]
        );
    }

    /// Spec §9.5 "What the check does when the rules are silent": a doc folder the system will not
    /// open is DOC904, whether it lies in the root or below a folder, and no `allow` entry
    /// covers it.
    #[cfg(unix)]
    #[test]
    fn doc904_a_doc_folder_that_cannot_be_opened_is_reported_and_no_allow_entry_covers_it() {
        if alz_test_support::running_as_root() {
            return;
        }
        let scratch = repository("clean");
        let manifest = scratch.read_text("repo/layer.yaml").expect("read");
        scratch
            .write(
                "repo/layer.yaml",
                format!(
                    "{manifest}  allow:\n    - path: docs\n      rules: [DOC904, DOC102]\n      reason: it cannot be allowed\n"
                ),
            )
            .expect("written");
        scratch.set_mode("repo/docs", 0o000).expect("mode");
        let run = check_docs(&scratch);
        scratch.set_mode("repo/docs", 0o755).expect("mode");
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs: DOC904 cannot be read",
                "warning [docs] layer.yaml: docs.allow[0] matches no finding; remove it",
                "docs check failed: 1 finding"
            ]
        );
    }

    /// Spec §9.5 "Findings": a doc with very many findings, deep in the tree, prints one line for
    /// each, in line order, and the summary counts them.
    #[test]
    fn a_doc_with_very_many_findings_deep_in_the_tree_prints_them_all_in_order() {
        let scratch = repository("clean");
        let folder = format!("repo/docs/{}", "deep/".repeat(60));
        scratch.make_dirs(&folder).expect("made");
        let front = "---\ncreated: 2026-01-15\nlast-reviewed: 2026-02-01\nowner: architect\n---\n";
        scratch
            .write(
                format!("{folder}big.md"),
                format!("{front}{}", "Moved by hand\n".repeat(30_000)),
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1);
        let lines = stderr_lines(&run);
        assert_eq!(lines.len(), 30_001);
        let path = format!("docs/{}big.md", "deep/".repeat(60));
        assert_eq!(
            lines.first().copied(),
            Some(
                format!(
                    "error [docs] {path}:6: DOC103 narrates a move or a review; that history belongs on the hub"
                )
                .as_str()
            )
        );
        assert_eq!(
            lines.last().copied(),
            Some("docs check failed: 30000 findings")
        );
    }

    // ---- links and limits ----

    /// Spec §9.5 "What the check reads", §4.3 "Links": a link is DOC901, never followed, and what
    /// lies behind it is not read.
    #[cfg(unix)]
    #[test]
    fn doc901_a_link_out_of_the_repository_is_reported_and_never_followed() {
        let scratch = repository("clean");
        scratch.make_dirs("outside/secret").expect("made");
        scratch
            .write("outside/secret/notes.md", "Done in task-1\n")
            .expect("written");
        scratch
            .write("outside/page.md", "Done in task-2\n")
            .expect("written");
        let link = |name: &str, target: &str| {
            scratch
                .make_link(name, scratch.join(target))
                .expect("linked");
        };
        link("repo/docs/out", "outside/secret");
        link("repo/docs/page.md", "outside/page.md");
        link("repo/AGENTS.md", "outside/page.md");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] AGENTS.md: DOC901 a link; the docs check does not follow links",
                "error [docs] docs/out: DOC901 a link; the docs check does not follow links",
                "error [docs] docs/page.md: DOC901 a link; the docs check does not follow links",
                "docs check failed: 3 findings"
            ]
        );
    }

    #[cfg(unix)]
    #[test]
    fn doc901_a_doc_folder_that_is_a_link_is_reported_and_not_entered() {
        let scratch = repository("clean");
        scratch.remove_tree("repo/docs").expect("removed");
        scratch.make_dirs("outside/docs").expect("made");
        scratch
            .write("outside/docs/a.md", "task-1\n")
            .expect("written");
        scratch
            .make_link("repo/docs", scratch.join("outside/docs"))
            .expect("linked");
        let run = check_docs(&scratch);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs: DOC901 a link; the docs check does not follow links",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn doc902_and_doc903_a_doc_over_1_mib_or_not_utf8_is_reported_and_not_read() {
        let scratch = repository("clean");
        scratch
            .write("repo/docs/export.md", vec![b'a'; 1_048_577])
            .expect("written");
        scratch
            .write("repo/docs/notes.md", [b'a', 0xFF, b'b'])
            .expect("written");
        // A doc of exactly 1 MiB is read: it passes.
        let head = "---\ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: architect\n---\n";
        scratch
            .write(
                "repo/docs/edge.md",
                format!("{head}{}", "a".repeat(1_048_576 - head.len())),
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/export.md: DOC902 larger than 1 MiB; not read",
                "error [docs] docs/notes.md: DOC903 not valid UTF-8; not read",
                "docs check failed: 2 findings"
            ]
        );
    }

    // ---- AC2: a pointer is not narration ----

    /// Spec §9.5 "Pointers, not narration": a line that names one decision by its id passes,
    /// unless `decision-<n>` is a history id template.
    #[test]
    fn a_pointer_to_one_decision_by_its_id_is_not_narration() {
        let scratch = repository("clean");
        scratch
            .write(
                "repo/README.md",
                "# Shop API\n\nSee decision-12.\nServes story-3 (see decision-4).\n",
            )
            .expect("written");
        assert_passes(&check_docs(&scratch), 2);
        let manifest = scratch.read_text("repo/layer.yaml").expect("read");
        scratch
            .write(
                "repo/layer.yaml",
                format!("{manifest}  history_ids: [\"decision-<n>\"]\n"),
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr
                .contains("README.md:3: DOC102 names a task by the history id decision-<n>"),
            "{}",
            run.stderr
        );
    }

    // ---- AC3: the finding line, the order and the exit codes ----

    #[test]
    fn findings_come_sorted_by_path_then_line_and_the_same_bytes_every_run() {
        let scratch = repository("bad-all-in-one");
        let first = check_docs(&scratch);
        assert_eq!(first.code, 1, "{}", first.stderr);
        assert_eq!(
            stderr_lines(&first),
            vec![
                "error [docs] backlog/: DOC101 a task board belongs on the hub",
                "error [docs] docs/evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub",
                "error [docs] docs/payments.md:1: DOC107 no front matter; add created, last-reviewed and owner",
                "error [docs] docs/payments.md:3: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
                "error [docs] docs/payments.md:4: DOC103 narrates a move or a review; that history belongs on the hub",
                "error [docs] docs/payments.md:6: DOC104 a changelog or history section; that history belongs on the hub",
                "docs check failed: 6 findings"
            ]
        );
        for _ in 0..3 {
            let again = check_docs(&scratch);
            assert_eq!(
                (again.code, again.stdout.as_bytes(), again.stderr.as_bytes()),
                (first.code, first.stdout.as_bytes(), first.stderr.as_bytes())
            );
        }
    }

    #[test]
    fn the_exit_code_is_1_for_any_finding_and_0_for_none() {
        assert_eq!(check_docs(&repository("clean")).code, 0);
        assert_eq!(
            check_docs(&repository("bad-doc104-history-heading")).code,
            1
        );
    }

    /// Spec §10.3: no `docs` section is the error `docs` at `layer.yaml` and exit 1.
    #[test]
    fn a_manifest_without_a_docs_section_is_an_error_and_exit_1() {
        let scratch = repository("clean");
        scratch
            .write(
                "repo/layer.yaml",
                "stack:\n  - source: path:./.layer\ntargets: [claude]\n",
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1);
        assert_eq!(run.stdout, "");
        assert_eq!(
            run.stderr,
            "error [docs] layer.yaml: no docs section; add docs.role to check the docs (§9.5)\n"
        );
    }

    /// Decision-26: a usage error exits 2 with empty stdout. `alz check docs` takes no option and
    /// no argument.
    #[test]
    fn an_option_or_an_argument_after_check_docs_is_a_usage_error() {
        let scratch = repository("clean");
        for arguments in [
            vec!["check", "docs", "--lock-only"],
            vec!["check", "docs", "--skip-identity"],
            vec!["check", "docs", "extra"],
            vec!["check", "--lock-only", "docs"],
        ] {
            let run = alz(&scratch, &arguments);
            assert_eq!(run.code, 2, "{arguments:?}: {}", run.stderr);
            assert_eq!(run.stdout, "");
            assert_ne!(run.stderr, "");
        }
    }

    /// An invalid manifest stops the command with its own error, as in every command.
    #[test]
    fn an_invalid_docs_section_stops_the_command_with_the_manifest_error() {
        let scratch = repository("clean");
        scratch
            .write(
                "repo/layer.yaml",
                "stack:\n  - source: path:./.layer\ntargets: [claude]\ndocs:\n  role: someone\n",
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1);
        assert!(
            run.stderr.starts_with("error [manifest] layer.yaml"),
            "{}",
            run.stderr
        );
        assert!(!run.stderr.contains("someone"));
    }

    /// Spec §9.5 "Roles": until DOC201 and DOC202 are built (TASK-180.4) a hub reads nothing.
    #[test]
    fn a_hub_has_no_rule_built_yet_so_it_passes_with_no_file_read() {
        let scratch = repository("bad-all-in-one");
        scratch
            .write(
                "repo/layer.yaml",
                "stack:\n  - source: path:./.layer\ntargets: [claude]\ndocs:\n  role: hub\n",
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(run.stdout, "docs check passed: role hub, 0 files read\n");
    }

    // ---- left out and read-only ----

    /// Spec §9.5 "What the check reads": a generated file the lock lists is left out, so a source
    /// that names a task does not fail the docs through its generated copy.
    #[test]
    fn a_generated_file_that_layer_lock_lists_is_left_out_of_the_content_rules() {
        let scratch = repository("clean");
        scratch.make_dirs("repo/.layer/instructions").expect("made");
        scratch
            .write(
                "repo/.layer/instructions/00-main.md",
                "# Main\n\nBuilt in task-9.\n",
            )
            .expect("written");
        let built = alz(&scratch, &["build"]);
        assert_eq!(built.code, 0, "{}{}", built.stdout, built.stderr);
        assert!(scratch.is_file("repo/AGENTS.md"));
        assert_passes(&check_docs(&scratch), 2);
    }

    #[test]
    fn docs_ignore_leaves_out_a_path_and_everything_under_it() {
        let scratch = repository("bad-doc102-task-id");
        let manifest = scratch.read_text("repo/layer.yaml").expect("read");
        scratch
            .write(
                "repo/layer.yaml",
                format!("{manifest}  ignore: [\"docs/payments.md\"]\n"),
            )
            .expect("written");
        assert_passes(&check_docs(&scratch), 1);
    }

    /// Spec §10.3: the check makes no write.
    #[test]
    fn the_check_writes_nothing_whatever_it_finds() {
        for fixture in ["clean", "bad-all-in-one", "allow-list"] {
            let scratch = repository(fixture);
            let before = read_tree(&scratch.join("repo")).expect("a tree");
            let _ = check_docs(&scratch);
            assert_eq!(
                read_tree(&scratch.join("repo")).expect("a tree"),
                before,
                "{fixture}"
            );
        }
    }

    // ---- AC4: the allow-list ----

    /// Spec §9.5 "The allow-list": an entry keeps back its rules for its path and for the folder
    /// above, and an entry that keeps nothing back is a warning that leaves the exit code alone.
    #[test]
    fn an_allowed_finding_is_not_reported_and_an_entry_that_matches_nothing_is_a_warning() {
        let run = check_docs(&repository("allow-list"));
        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(
            run.stderr,
            "warning [docs] layer.yaml: docs.allow[2] matches no finding; remove it\n"
        );
        assert_eq!(run.stdout, "docs check passed: role repo, 3 files read\n");
    }

    #[test]
    fn an_allow_entry_covers_only_the_rules_it_lists() {
        let scratch = repository("allow-list");
        scratch
            .write(
                "repo/docs/payments.md",
                "---\ncreated: 2026-01-15\nlast-reviewed: 2026-02-01\nowner: architect\n---\nBuilt in TASK-180.\nmoved by hand\n",
            )
            .expect("written");
        let run = check_docs(&scratch);
        assert_eq!(run.code, 1, "{}", run.stderr);
        assert_eq!(
            stderr_lines(&run),
            vec![
                "error [docs] docs/payments.md:7: DOC103 narrates a move or a review; that history belongs on the hub",
                "warning [docs] layer.yaml: docs.allow[2] matches no finding; remove it",
                "docs check failed: 1 finding"
            ]
        );
    }

    #[test]
    fn the_reason_of_an_allow_entry_is_never_printed() {
        let run = check_docs(&repository("allow-list"));
        assert!(!run.stderr.contains("removed"), "{}", run.stderr);
        assert!(!run.stdout.contains("order history"));
    }
}
