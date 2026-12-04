//! A `layer.lock` entry that names an env file (spec §5.3 "`.env` files" and "Reading the lock",
//! TASK-144): a file whose own name starts with `.env` is never read, so a lock that lists one is
//! invalid and the command stops with the error `lock` at `layer.lock` before any path is opened.
//! Each run has its own `HOME` and `XDG_*` folders.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    // Used only by the tests that need Unix (TASK-175.11).
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::time::Duration;

    use alz_test_support::{ScratchDir, read_tree};
    use assert_cmd::cargo::cargo_bin_cmd;

    const HASH: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

    struct Run {
        code: i32,
        stdout: String,
        stderr: String,
    }

    /// A repository whose `layer.lock` lists `listed` among its generated files.
    fn repository(listed: &[&str]) -> ScratchDir {
        let scratch = ScratchDir::new().expect("a scratch directory");
        for folder in ["home", "config", "state", "cache", "repo/.layer"] {
            scratch.make_dirs(folder).expect("made");
        }
        let files = listed
            .iter()
            .map(|path| format!("\"{path}\":\"{HASH}\""))
            .collect::<Vec<_>>()
            .join(",");
        for (path, text) in [
            (
                "repo/layer.yaml",
                "stack:\n  - source: path:./.layer\ntargets: [claude]\n".to_owned(),
            ),
            (
                "repo/.layer/layer.yaml",
                "name: shop-api\nkind: repo\nvisibility: private\n".to_owned(),
            ),
            (
                "repo/layer.lock",
                format!(
                    r#"{{"lockVersion":1,"visibility":"private","layers":[],"files":{{{files}}}}}"#
                ),
            ),
        ] {
            scratch.write(path, text).expect("written");
        }
        scratch
    }

    fn alz(scratch: &ScratchDir, arguments: &[&str]) -> Run {
        let mut command = cargo_bin_cmd!("alz");
        let output = command
            .current_dir(scratch.join("repo"))
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", scratch.join("home"))
            .env("XDG_CONFIG_HOME", scratch.join("config"))
            .env("XDG_STATE_HOME", scratch.join("state"))
            .env("XDG_CACHE_HOME", scratch.join("cache"))
            .args(arguments)
            .timeout(Duration::from_secs(60))
            .output()
            .expect("alz runs");
        Run {
            code: output.status.code().expect("alz exits"),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn refused_for_the_lock(run: &Run, command: &str) {
        assert_eq!(run.code, 1, "{command}: {}", run.stderr);
        assert!(
            run.stderr.starts_with("error [lock] layer.lock"),
            "{command}: {}",
            run.stderr
        );
        assert!(
            run.stderr.contains("(entry 2)"),
            "{command}: names the entry by number: {}",
            run.stderr
        );
        assert!(
            !run.stderr.contains(".env") && !run.stderr.contains("Permission denied"),
            "{command}: no path and no value: {}",
            run.stderr
        );
        assert_eq!(run.stdout, "", "{command}");
    }

    #[test]
    fn a_lock_that_lists_an_env_file_stops_every_command_that_reads_it_and_changes_nothing() {
        for listed in [".env", ".env.dev", "sub/.envrc"] {
            let scratch = repository(&["AGENTS.md", listed]);
            let before = read_tree(scratch.path()).expect("tree");
            for command in ["build", "check", "lint"] {
                refused_for_the_lock(&alz(&scratch, &[command]), command);
            }
            assert_eq!(read_tree(scratch.path()).expect("tree"), before, "{listed}");
        }
    }

    /// The file a lock lists is never opened: a file with no permission cannot be, and a build
    /// that tried would stop with its own error instead of the lock's.
    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "the test makes a file nobody can open, in its own scratch folder"
    )]
    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
    fn the_env_file_a_lock_lists_is_never_opened() {
        let scratch = repository(&["AGENTS.md", ".env"]);
        scratch
            .write("repo/.env", "SECRET=never-read\n")
            .expect("written");
        fs::set_permissions(scratch.join("repo/.env"), fs::Permissions::from_mode(0o000))
            .expect("made unreadable");
        let run = alz(&scratch, &["build"]);
        refused_for_the_lock(&run, "build");
        assert!(!run.stderr.contains("SECRET"), "{}", run.stderr);
    }

    #[test]
    fn a_lock_that_lists_a_file_that_only_looks_like_an_env_file_is_still_read() {
        let scratch = repository(&["AGENTS.md", "env.md", ".env/notes.md"]);
        let run = alz(&scratch, &["build"]);
        assert!(!run.stderr.contains("[lock]"), "{}", run.stderr);
    }
}
