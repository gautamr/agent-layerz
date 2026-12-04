//! What the `claude` program sees: nothing but what the call needs, taken from alz's own
//! environment (spec §10.3). Variables are chosen by name, so a variable that holds a secret for
//! some other program is never handed over. The variables of a cloud provider are the exception
//! while its switch is on (`provider`).

use std::ffi::{OsStr, OsString};
use std::time::Duration;

use alz_core::env::EnvVars;

use super::locate::absolute_entries;
use super::provider::Providers;
use crate::sys::os_str_bytes;

/// What a run is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// `claude --version` for `alz doctor`: it needs no login and no network.
    Version,
    /// The one short print-mode session of `alz ls --live`: it needs the login, which is the
    /// account folder, the keychain or an API key, and the proxy and certificate settings.
    Probe,
}

impl Purpose {
    /// What the version call may take.
    const VERSION_DEADLINE: Duration = Duration::from_secs(10);
    /// What the one model call may take.
    const PROBE_DEADLINE: Duration = Duration::from_secs(180);
    /// How much of standard error is kept.
    pub(super) const STDERR_CAP: usize = 64 * 1024;

    pub(super) const fn deadline(self) -> Duration {
        match self {
            Self::Version => Self::VERSION_DEADLINE,
            Self::Probe => Self::PROBE_DEADLINE,
        }
    }

    /// How much of standard output is kept: the first events of a one-turn session fit easily.
    pub(super) const fn stdout_cap(self) -> usize {
        match self {
            Self::Version => 64 * 1024,
            Self::Probe => 4 * 1024 * 1024,
        }
    }

    fn takes(self, name: &OsStr, providers: Providers) -> bool {
        let bytes = os_str_bytes(name);
        let bytes = bytes.as_ref();
        let common = matches!(
            bytes,
            b"HOME"
                | b"USER"
                | b"LOGNAME"
                | b"TMPDIR"
                | b"TERM"
                | b"LANG"
                | b"CLAUDE_CONFIG_DIR"
                | b"XDG_CONFIG_HOME"
                | b"XDG_DATA_HOME"
                | b"XDG_STATE_HOME"
                | b"XDG_CACHE_HOME"
        ) || bytes.starts_with(b"LC_");
        match self {
            Self::Version => common,
            Self::Probe => {
                providers.take(name)
                    || (!providers.withholds(name)
                        && (common
                            || [
                                b"ANTHROPIC_".as_slice(),
                                b"CLAUDE_CODE_",
                                b"SSL_CERT_",
                                b"NODE_EXTRA_CA_CERTS",
                            ]
                            .iter()
                            .any(|prefix| bytes.starts_with(prefix))
                            || matches!(
                                bytes.to_ascii_uppercase().as_slice(),
                                b"HTTP_PROXY" | b"HTTPS_PROXY" | b"ALL_PROXY" | b"NO_PROXY"
                            )))
            }
        }
    }
}

/// The environment of the program: the variables `purpose` takes, and a `PATH` with only the
/// absolute entries of alz's (the program may start others, such as `node`).
pub(super) fn child_environment(purpose: Purpose, vars: &EnvVars) -> EnvVars {
    let path = vars.get("PATH").map(|path| {
        absolute_entries(path).fold(OsString::new(), |joined, entry| {
            let separator = if joined.is_empty() { "" } else { ":" };
            [joined.as_os_str(), OsStr::new(separator), entry.as_os_str()]
                .into_iter()
                .collect()
        })
    });
    let providers = Providers::switched_on_in(vars);
    path.into_iter()
        .map(|path| ("PATH".into(), path))
        .chain(
            vars.iter()
                .filter(|(name, _)| purpose.takes(name, providers))
                .map(|(name, value)| (name.to_owned(), value.to_owned())),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use alz_core::env::EnvVars;

    use super::{Purpose, child_environment};

    fn vars(pairs: &[(&str, &str)]) -> EnvVars {
        pairs
            .iter()
            .map(|(name, value)| (OsString::from(name), OsString::from(value)))
            .collect()
    }

    fn names(vars: &EnvVars) -> Vec<String> {
        vars.iter()
            .map(|(name, _)| name.to_string_lossy().into_owned())
            .collect()
    }

    const PROCESS: &[(&str, &str)] = &[
        ("PATH", "/usr/bin:.:rel:/bin"),
        ("HOME", "/h"),
        ("CLAUDE_CONFIG_DIR", "/c"),
        ("ANTHROPIC_API_KEY", "k"),
        ("https_proxy", "p"),
        ("AWS_SECRET_ACCESS_KEY", "s"),
        ("GITHUB_TOKEN", "t"),
        ("LC_ALL", "C"),
    ];

    #[test]
    fn the_version_call_gets_the_home_and_locale_and_a_path_of_absolute_entries() {
        let env = child_environment(Purpose::Version, &vars(PROCESS));
        assert_eq!(names(&env), ["CLAUDE_CONFIG_DIR", "HOME", "LC_ALL", "PATH"]);
        assert_eq!(
            env.get("PATH").and_then(|path| path.to_str()),
            Some("/usr/bin:/bin")
        );
    }

    #[test]
    fn the_probe_also_gets_the_login_and_the_proxy_but_no_unrelated_secret() {
        let env = child_environment(Purpose::Probe, &vars(PROCESS));
        assert_eq!(
            names(&env),
            [
                "ANTHROPIC_API_KEY",
                "CLAUDE_CONFIG_DIR",
                "HOME",
                "LC_ALL",
                "PATH",
                "https_proxy"
            ]
        );
    }

    #[test]
    fn the_probe_gets_a_providers_variables_only_while_its_switch_is_on() {
        let process = [
            ("HOME", "/h"),
            ("GITHUB_TOKEN", "t"),
            ("AWS_PROFILE", "a"),
            ("GOOGLE_APPLICATION_CREDENTIALS", "g"),
            ("CLOUD_ML_REGION", "r"),
            ("ANTHROPIC_VERTEX_PROJECT_ID", "p"),
            ("GCLOUD_PROJECT", "q"),
        ];
        let with = |switch: &'static str| {
            let pairs: Vec<(&str, &str)> = process.iter().copied().chain([(switch, "1")]).collect();
            names(&child_environment(Purpose::Probe, &vars(&pairs)))
        };
        assert_eq!(
            names(&child_environment(Purpose::Probe, &vars(&process))),
            ["HOME"]
        );
        assert_eq!(
            with("CLAUDE_CODE_USE_BEDROCK"),
            ["AWS_PROFILE", "CLAUDE_CODE_USE_BEDROCK", "HOME"]
        );
        assert_eq!(
            with("CLAUDE_CODE_USE_VERTEX"),
            [
                "ANTHROPIC_VERTEX_PROJECT_ID",
                "CLAUDE_CODE_USE_VERTEX",
                "CLOUD_ML_REGION",
                "GCLOUD_PROJECT",
                "GOOGLE_APPLICATION_CREDENTIALS",
                "HOME"
            ]
        );
    }

    #[test]
    fn the_version_call_never_gets_a_providers_variables() {
        let env = child_environment(
            Purpose::Version,
            &vars(&[("CLAUDE_CODE_USE_BEDROCK", "1"), ("AWS_PROFILE", "a")]),
        );
        assert_eq!(names(&env), Vec::<String>::new());
    }

    #[test]
    fn without_a_path_the_program_gets_none() {
        let env = child_environment(Purpose::Version, &vars(&[("HOME", "/h")]));
        assert_eq!(names(&env), ["HOME"]);
    }

    /// Spec §10.3 `alz ls --live` and `alz doctor`: the session may run 180 seconds and the
    /// version call 10, and the output caps are 4 MiB and 64 KiB for the session, 64 KiB for the
    /// version call and 64 KiB of standard error. The binary has no seam to shorten these, so the
    /// values are asserted here and the effect of a deadline and a cap in `tests/tool_runner.rs`.
    #[test]
    fn the_session_runs_180_seconds_with_4_mib_of_output_and_the_version_call_10_with_64_kib() {
        use std::time::Duration;

        assert_eq!(Purpose::Probe.deadline(), Duration::from_secs(180));
        assert_eq!(Purpose::Version.deadline(), Duration::from_secs(10));
        assert_eq!(Purpose::Probe.stdout_cap(), 4 * 1024 * 1024);
        assert_eq!(Purpose::Version.stdout_cap(), 64 * 1024);
        assert_eq!(Purpose::STDERR_CAP, 64 * 1024);
    }

    /// Spec §10.3 `alz ls --live`: a session that outruns its time is
    /// `could not run <bin>: it did not finish within 180 seconds`.
    #[test]
    fn a_session_that_outruns_its_time_says_it_did_not_finish_within_180_seconds() {
        let error = crate::tool::ToolError::TimedOut {
            after: Purpose::Probe.deadline(),
        };
        assert_eq!(error.to_string(), "it did not finish within 180 seconds");
    }
}
