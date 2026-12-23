//! The `docs` section of the repository's `layer.yaml` through the binary (spec §5.2 "The docs
//! section", decision-55): `alz lint` reports its errors with the field named and the value never
//! printed, a layer's `layer.yaml` may not set it, and a manifest that sets it builds exactly what
//! the same manifest without it builds. Every run has its own home, `XDG_*` folders and cache.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::time::Duration;

    use alz_test_support::{ScratchDir, read_tree};
    use assert_cmd::{Command, cargo::cargo_bin_cmd};

    const STACK: &str = "stack:\n  - source: path:./.layer\ntargets: [claude]\n";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    fn repository(manifest: &str) -> ScratchDir {
        let scratch = ScratchDir::new().expect("a scratch directory");
        for folder in [
            "home",
            "config",
            "state",
            "cache",
            "repo/.layer/instructions",
        ] {
            scratch.make_dirs(folder).expect("made");
        }
        scratch.write("repo/layer.yaml", manifest).expect("written");
        scratch
            .write(
                "repo/.layer/layer.yaml",
                "name: shop-api\nkind: repo\nvisibility: private\n",
            )
            .expect("written");
        scratch
            .write(
                "repo/.layer/instructions/00-main.md",
                "# Shop API\n\nBuild with care.\n",
            )
            .expect("written");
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

    /// Spec §5.2: `alz lint` reports every error of the docs section as `manifest` at
    /// `layer.yaml`, names the field by its key path and never prints the value.
    #[test]
    fn lint_reports_the_errors_of_the_docs_section_naming_each_field_and_no_value() {
        let manifest = format!(
            "{STACK}docs:\n  role: team-secret\n  folders: [\"../private-place\"]\n  history_ids: [\"nope-<n>-<n>\"]\n  allow:\n    - path: docs/a.md\n      rules: [DOC104]\n"
        );
        let scratch = repository(&manifest);
        let run = alz(&scratch, &["lint"]);
        assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
        let lines: Vec<&str> = run
            .stderr
            .lines()
            .filter(|line| line.starts_with("error [manifest] layer.yaml:"))
            .collect();
        assert_eq!(lines.len(), 4, "{}", run.stderr);
        for field in [
            "docs.role must be hub or repo",
            "docs.folders[0] must stay inside the repository",
            "docs.history_ids[0] must be a history id template",
            "docs.allow[0].reason is required",
        ] {
            assert!(
                lines.iter().any(|line| line.contains(field)),
                "{field}: {}",
                run.stderr
            );
        }
        for value in ["team-secret", "private-place", "nope-"] {
            assert!(
                !run.stdout.contains(value) && !run.stderr.contains(value),
                "{value}: {}{}",
                run.stdout,
                run.stderr
            );
        }
    }

    #[test]
    fn lint_accepts_a_valid_docs_section() {
        let manifest = format!(
            "{STACK}docs:\n  role: hub\n  folders: [docs, guides]\n  allow:\n    - path: docs/a.md\n      rules: [DOC104]\n      reason: the heading names the domain\n"
        );
        let scratch = repository(&manifest);
        let run = alz(&scratch, &["lint"]);
        assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
        assert!(!run.stderr.contains("error"), "{}", run.stderr);
    }

    /// Decision-55 point 1: `docs` in a layer's `layer.yaml` is an unknown field.
    #[test]
    fn a_layer_that_sets_docs_is_refused_as_an_unknown_field() {
        let scratch = repository(STACK);
        scratch
            .write(
                "repo/.layer/layer.yaml",
                "name: shop-api\nkind: repo\nvisibility: private\ndocs:\n  role: repo\n",
            )
            .expect("written");
        let run = alz(&scratch, &["lint", "--layer", ".layer"]);
        assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
        assert!(
            run.stderr
                .lines()
                .any(|line| line.starts_with("error [layer]")
                    && line.contains("unknown field 'docs'")),
            "{}",
            run.stderr
        );
    }

    /// Spec §5.2: without the check built, `docs` changes nothing that is written: the tree a
    /// build writes is the same with and without a valid docs section, and `alz check` passes.
    #[test]
    fn a_manifest_with_a_docs_section_builds_the_same_tree_as_one_without() {
        let without = repository(STACK);
        let run = alz(&without, &["build"]);
        assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
        let with = repository(&format!("{STACK}docs:\n  role: repo\n"));
        let run = alz(&with, &["build"]);
        assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
        let tree = |scratch: &ScratchDir| {
            let mut tree = read_tree(&scratch.join("repo")).expect("a tree");
            tree.remove("layer.yaml");
            tree
        };
        assert_eq!(tree(&with), tree(&without));
        let run = alz(&with, &["check"]);
        assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
    }
}
