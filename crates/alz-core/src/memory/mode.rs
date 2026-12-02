//! The memory mode of one person in one clone (spec §7.14 "Memory mode", decision-52): which
//! folder Claude's auto memory uses, decided from the `autoMemoryDirectory` and `autoMemoryEnabled`
//! values of the local, project and user settings scopes. A pure decision over parsed values; the
//! capability layer reads the files and the environment and hands the values in.
//!
//! The rules are what target-facts §19.1 records Claude Code 2.1.326 doing, on macOS, in the SMOKE
//! rows: the highest scope that sets a key wins (local, then project, then user), for
//! `autoMemoryEnabled` as for `autoMemoryDirectory`; a `null` or absent key is not set; a value
//! that is not a POSIX absolute or `~/` path makes Claude use the account's default folder, it
//! does not fall through to a lower scope. The vendor documents the scopes' order but not these
//! fallbacks, so the decision pins the observed behaviour, and the tests below pin it too: when a
//! Claude version changes it, the rows and the tests change together. The user scope is an input for a caller that knows
//! it; alz itself reads only the repository's files. Windows forms are not covered.

use crate::memory::MemoryStore;
use crate::path::AbsolutePath;

/// A settings scope, from the one that wins to the one that loses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Scope {
    /// `.claude/settings.local.json`, which a person keeps out of git.
    Local,
    /// `.claude/settings.json`, committed: where `memory.id` writes the store.
    Project,
    /// The account's user settings, which alz never reads; the value reaches the decision only
    /// from a caller that knows it (a test, or a check of what Claude reports).
    User,
}

/// A folder that Claude accepts as `autoMemoryDirectory`: an absolute path or one that starts with
/// `~/` (target-facts §19.1), with no NUL. The text is untrusted: escape it before printing it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Folder(String);

impl Folder {
    /// The text as written in the settings file.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The path with empty and `.` components dropped, so a trailing `/`, `//` and `/./` do not
    /// matter. Claude does the same (target-facts §19.1, SMOKE on 2.1.326); `..` is not resolved,
    /// so a spelling with `..` is a different folder here, which reports *pinned*.
    fn lexical(&self) -> String {
        lexical(&self.0)
    }
}

fn lexical(path: &str) -> String {
    let root = if path.starts_with('/') { "/" } else { "" };
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .collect();
    format!("{root}{}", parts.join("/"))
}

/// A value of `autoMemoryDirectory`, as one scope has it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum DirectoryValue {
    /// A value Claude does not use: empty, relative, or holding a variable it does not expand.
    /// Claude then uses the running account's default folder.
    Unusable,
    /// An absolute or `~/` path.
    Folder(Folder),
}

impl DirectoryValue {
    /// The classification of a string value. Total: every string is either a folder or unusable.
    /// A folder is a POSIX absolute path or one that starts with `~/`; a Windows form (`C:\x`,
    /// `\\host\x`) is unusable here, because how Claude reads one on Windows is not verified
    /// (target-facts §19.1).
    #[must_use]
    pub fn parse(text: &str) -> Self {
        if (text.starts_with('/') || text.starts_with("~/")) && !text.contains('\0') {
            Self::Folder(Folder(text.to_owned()))
        } else {
            Self::Unusable
        }
    }
}

/// What one settings scope says about auto memory. A key that is absent or `null` is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopeSetting {
    /// `autoMemoryDirectory`.
    pub directory: Option<DirectoryValue>,
    /// `autoMemoryEnabled`.
    pub enabled: Option<bool>,
}

/// The three scopes' settings.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ScopeSettings {
    /// `.claude/settings.local.json`.
    pub local: ScopeSetting,
    /// `.claude/settings.json`.
    pub project: ScopeSetting,
    /// The user settings.
    pub user: ScopeSetting,
}

impl ScopeSettings {
    /// The scopes, the winning one first.
    fn in_order(&self) -> [(Scope, &ScopeSetting); 3] {
        [
            (Scope::Local, &self.local),
            (Scope::Project, &self.project),
            (Scope::User, &self.user),
        ]
    }
}

/// How the project store is spelled in a settings value: with `~/`, as alz writes it, or as the
/// absolute path that `~/` expands to. A trailing `/` does not matter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreFolder {
    tilde: String,
    absolute: String,
}

impl StoreFolder {
    /// The store, and the home folder `~/` expands to.
    #[must_use]
    pub fn new(store: &MemoryStore, home: &AbsolutePath) -> Self {
        let tilde = store.path();
        let rest = tilde.strip_prefix("~/").unwrap_or(&tilde);
        Self {
            absolute: lexical(&format!("{}/{rest}", home.as_str())),
            tilde: lexical(&tilde),
        }
    }

    /// Whether `folder` is the store, in either spelling. Empty and `.` components and a trailing
    /// `/` are ignored ([`Folder`] values are compared lexically); `..` is not resolved.
    #[must_use]
    pub fn is(&self, folder: &Folder) -> bool {
        let spelled = folder.lexical();
        spelled == self.tilde || spelled == self.absolute
    }
}

/// Why auto memory is off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disabled {
    /// `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1` in the environment, which outranks every key.
    Environment,
    /// `autoMemoryEnabled: false` in this scope.
    Setting(Scope),
}

/// Which folder Claude's auto memory uses for this person in this clone, and which scope decides.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryMode {
    /// The project store: the setting names it.
    Project {
        /// The scope whose value names the store.
        source: Scope,
    },
    /// Claude's default folder `<account>/projects/<key>/memory/` of the account it runs on.
    Account {
        /// The scope whose value Claude does not use (empty, relative), or `None` when no scope
        /// sets `autoMemoryDirectory` at all.
        source: Option<Scope>,
    },
    /// Another folder: any absolute or `~/` path that is not the store, a pinned account folder
    /// included. It does not follow account switches.
    Pinned {
        /// The folder as written.
        folder: Folder,
        /// The scope whose value names it.
        source: Scope,
    },
    /// No auto memory folder.
    Off(Disabled),
}

impl MemoryMode {
    /// The mode for `settings`, in a repository whose store is `store`. `environment_disables` is
    /// whether `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1` is set where Claude runs.
    ///
    /// Auto memory is off when the environment says so, else when the highest scope that sets
    /// `autoMemoryEnabled` sets it to `false`. Otherwise the highest scope that sets
    /// `autoMemoryDirectory` decides: the store is project mode, a value Claude does not use is
    /// account mode, any other folder is a pinned one; with no such scope Claude's default folder
    /// is used, which is account mode with no source.
    #[must_use]
    pub fn decide(
        store: &StoreFolder,
        settings: &ScopeSettings,
        environment_disables: bool,
    ) -> Self {
        let disabled = environment_disables
            .then_some(Disabled::Environment)
            .or_else(|| {
                settings
                    .in_order()
                    .into_iter()
                    .find_map(|(scope, setting)| setting.enabled.map(|on| (scope, on)))
                    .and_then(|(scope, on)| (!on).then_some(Disabled::Setting(scope)))
            });
        match disabled {
            Some(why) => Self::Off(why),
            None => settings
                .in_order()
                .into_iter()
                .find_map(|(scope, setting)| setting.directory.as_ref().map(|value| (scope, value)))
                .map_or(
                    Self::Account { source: None },
                    |(source, value)| match value {
                        DirectoryValue::Unusable => Self::Account {
                            source: Some(source),
                        },
                        DirectoryValue::Folder(folder) if store.is(folder) => {
                            Self::Project { source }
                        }
                        DirectoryValue::Folder(folder) => Self::Pinned {
                            folder: folder.clone(),
                            source,
                        },
                    },
                ),
        }
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::{Strategy, prop, prop_assert, prop_assert_eq, proptest};

    use super::{
        DirectoryValue, Disabled, MemoryMode, Scope, ScopeSetting, ScopeSettings, StoreFolder,
    };
    use crate::layer::LayerName;
    use crate::memory::{MemoryId, MemoryStore};
    use crate::path::AbsolutePath;

    const STORE: &str = "~/.local/share/agent-layerz/memory/_/billing/";
    const STORE_ABSOLUTE: &str = "/home/p/.local/share/agent-layerz/memory/_/billing/";

    fn store() -> StoreFolder {
        let store = MemoryStore::decide(MemoryId::try_from("billing").expect("an id"), &[])
            .expect("no client");
        StoreFolder::new(
            &store,
            &AbsolutePath::try_from("/home/p").expect("absolute"),
        )
    }

    fn directory(text: &str) -> ScopeSetting {
        ScopeSetting {
            directory: Some(DirectoryValue::parse(text)),
            enabled: None,
        }
    }

    fn enabled(on: bool) -> ScopeSetting {
        ScopeSetting {
            directory: None,
            enabled: Some(on),
        }
    }

    /// What `alz build` writes: the store in the committed project settings.
    fn committed() -> ScopeSettings {
        ScopeSettings {
            project: directory(STORE),
            ..ScopeSettings::default()
        }
    }

    fn with_local(local: ScopeSetting) -> ScopeSettings {
        ScopeSettings {
            local,
            ..committed()
        }
    }

    fn decide(settings: &ScopeSettings) -> MemoryMode {
        MemoryMode::decide(&store(), settings, false)
    }

    /// Spec §7.14 "Memory mode": `memory.id` makes project mode the default for everyone, and a
    /// local key that is absent or `null` leaves it.
    #[test]
    fn the_committed_store_is_project_mode_and_an_unset_local_key_leaves_it() {
        let project = MemoryMode::Project {
            source: Scope::Project,
        };
        assert_eq!(decide(&committed()), project);
        assert_eq!(decide(&with_local(ScopeSetting::default())), project);
    }

    /// Spec §7.14 "Memory mode": an empty local value is account mode, and so is every value
    /// Claude does not use: it falls back to the default folder, not to the project's value.
    /// Pins an assumption: observed on Claude Code 2.1.326, not documented (target-facts §19.1).
    /// The Windows forms are unusable here because only POSIX paths were observed.
    #[test]
    fn an_empty_or_unusable_local_value_is_account_mode_and_names_the_local_scope() {
        for text in [
            "",
            " ",
            "default",
            "memdir",
            "$CLAUDE_CONFIG_DIR/projects/x/memory/",
            "${CLAUDE_CONFIG_DIR}/projects/x/memory/",
            "~x/y",
            "~",
            "C:\\x",
            "\\\\host\\share\\x",
            "/has\0nul",
        ] {
            assert_eq!(
                decide(&with_local(directory(text))),
                MemoryMode::Account {
                    source: Some(Scope::Local)
                },
                "{text:?}"
            );
        }
    }

    /// Spec §7.14 "Memory mode": the store's path in the local file, in either spelling and with
    /// or without the final `/`, is still project mode, and the scope that said so is reported.
    #[test]
    fn the_stores_own_path_in_the_local_file_is_project_mode_in_either_spelling() {
        // Empty and `.` components are dropped by Claude too (target-facts §19.1, SMOKE).
        for text in [
            STORE,
            STORE.trim_end_matches('/'),
            STORE_ABSOLUTE,
            STORE_ABSOLUTE.trim_end_matches('/'),
            "~/.local/share//agent-layerz/memory/_/billing/",
            "~/./.local/share/agent-layerz/memory/_/./billing//",
            "/home/p//.local/share/agent-layerz/memory/_/billing/./",
        ] {
            assert_eq!(
                decide(&with_local(directory(text))),
                MemoryMode::Project {
                    source: Scope::Local
                },
                "{text:?}"
            );
        }
    }

    /// Spec §7.14 "Memory mode": any other absolute or `~/` path is a pinned folder, which does not
    /// follow account switches; it is not account mode, nor the store, even when it only starts
    /// like the store.
    #[test]
    fn another_folder_is_pinned_whether_or_not_it_is_an_account_folder() {
        for text in [
            "/home/p/.claude/projects/-x/memory/",
            "~/.claude-work/projects/-x/memory/",
            "~/.local/share/agent-layerz/memory/_/billing-api/",
            "/home/p/.local/share/agent-layerz/memory/_/billing/sub/",
            // `..` is not resolved, so this spelling of the store reports as another folder.
            "~/.local/share/agent-layerz/memory/_/x/../billing/",
        ] {
            let mode = decide(&with_local(directory(text)));
            assert!(
                matches!(&mode, MemoryMode::Pinned { folder, source: Scope::Local } if folder.as_str() == text),
                "{text:?}: {mode:?}"
            );
        }
    }

    /// Target-facts §19.1: `""` in user settings does not apply while the project sets a value,
    /// because project beats user; with no project value it is the default folder, account mode.
    #[test]
    fn a_user_value_never_beats_the_committed_one() {
        let user_empty = ScopeSettings {
            user: directory(""),
            ..committed()
        };
        assert_eq!(
            decide(&user_empty),
            MemoryMode::Project {
                source: Scope::Project
            }
        );
        let alone = ScopeSettings {
            user: directory(""),
            ..ScopeSettings::default()
        };
        assert_eq!(
            decide(&alone),
            MemoryMode::Account {
                source: Some(Scope::User)
            }
        );
        let pinned = ScopeSettings {
            user: directory("/x/"),
            ..ScopeSettings::default()
        };
        assert!(matches!(
            decide(&pinned),
            MemoryMode::Pinned {
                source: Scope::User,
                ..
            }
        ));
    }

    /// Spec §7.14 "Memory mode": an unusable value in the project or user scope is the default
    /// folder too, and it does not fall through to a lower scope's folder. Pins an assumption:
    /// observed on Claude Code 2.1.326, not documented (target-facts §19.1, SMOKE 2026-12-02).
    #[test]
    fn an_unusable_project_or_user_value_is_account_mode_and_does_not_fall_through() {
        for text in ["", "relative/x"] {
            let project_over_user = ScopeSettings {
                project: directory(text),
                user: directory("~/user-folder/"),
                ..ScopeSettings::default()
            };
            assert_eq!(
                decide(&project_over_user),
                MemoryMode::Account {
                    source: Some(Scope::Project)
                },
                "{text:?}"
            );
            let user_alone = ScopeSettings {
                user: directory(text),
                ..ScopeSettings::default()
            };
            assert_eq!(
                decide(&user_alone),
                MemoryMode::Account {
                    source: Some(Scope::User)
                },
                "{text:?}"
            );
        }
        // A usable project folder beats a user folder.
        let both = ScopeSettings {
            project: directory("~/project-folder/"),
            user: directory("~/user-folder/"),
            ..ScopeSettings::default()
        };
        assert!(matches!(
            decide(&both),
            MemoryMode::Pinned {
                source: Scope::Project,
                ..
            }
        ));
    }

    /// Spec §7.14 "Memory mode": with nothing set, Claude uses the default folder, which is
    /// account mode and has no source.
    #[test]
    fn with_nothing_set_it_is_account_mode_without_a_source() {
        assert_eq!(
            decide(&ScopeSettings::default()),
            MemoryMode::Account { source: None }
        );
    }

    /// Spec §7.14 "Memory mode": `autoMemoryEnabled: false` turns memory off, the highest scope
    /// that sets the key decides, and the environment variable outranks every key. Pins an
    /// assumption: the order of the scopes for `autoMemoryEnabled` was observed on Claude Code
    /// 2.1.326 (target-facts §19.1, SMOKE 2026-12-02), and the variable's rank is DOCS only.
    #[test]
    fn auto_memory_off_comes_from_the_highest_scope_or_the_environment() {
        assert_eq!(
            decide(&with_local(enabled(false))),
            MemoryMode::Off(Disabled::Setting(Scope::Local))
        );
        // A local `true` beats a project `false`, so memory stays on.
        let on_again = ScopeSettings {
            local: enabled(true),
            project: ScopeSetting {
                directory: Some(DirectoryValue::parse(STORE)),
                enabled: Some(false),
            },
            ..ScopeSettings::default()
        };
        assert_eq!(
            decide(&on_again),
            MemoryMode::Project {
                source: Scope::Project
            }
        );
        let user_off = ScopeSettings {
            user: enabled(false),
            ..committed()
        };
        assert_eq!(
            decide(&user_off),
            MemoryMode::Off(Disabled::Setting(Scope::User))
        );
        assert_eq!(
            MemoryMode::decide(&store(), &with_local(enabled(true)), true),
            MemoryMode::Off(Disabled::Environment)
        );
    }

    fn values() -> impl Strategy<Value = Option<DirectoryValue>> {
        proptest::option::of(
            prop::sample::select(vec![
                "",
                "x",
                STORE,
                STORE_ABSOLUTE,
                "/other/",
                "~/other/",
                "${HOME}/x",
            ])
            .prop_map(DirectoryValue::parse),
        )
    }

    fn scope_settings() -> impl Strategy<Value = ScopeSetting> {
        (values(), proptest::option::of(proptest::bool::ANY))
            .prop_map(|(directory, enabled)| ScopeSetting { directory, enabled })
    }

    proptest! {
        /// The precedence law: a scope that sets `autoMemoryDirectory` decides the mode's source
        /// whatever lower scopes say, and the decision is a function of the settings alone.
        #[test]
        fn the_highest_scope_that_sets_the_directory_is_the_source(
            local in scope_settings(),
            project in scope_settings(),
            user in scope_settings(),
        ) {
            let settings = ScopeSettings { local: local.clone(), project: project.clone(), user: user.clone() };
            let mode = MemoryMode::decide(&store(), &settings, false);
            let expected = [
                (Scope::Local, &local),
                (Scope::Project, &project),
                (Scope::User, &user),
            ];
            let first_enabled = expected.iter().find_map(|(scope, setting)| setting.enabled.map(|on| (*scope, on)));
            if let Some((scope, false)) = first_enabled {
                prop_assert_eq!(mode, MemoryMode::Off(Disabled::Setting(scope)));
            } else {
                let source = expected
                    .iter()
                    .find(|(_, setting)| setting.directory.is_some())
                    .map(|(scope, _)| *scope);
                let reported = match mode {
                    MemoryMode::Project { source } | MemoryMode::Pinned { source, .. } => Some(source),
                    MemoryMode::Account { source } => source,
                    MemoryMode::Off(_) => {
                        prop_assert!(false, "memory is on");
                        None
                    }
                };
                prop_assert_eq!(reported, source);
            }
            prop_assert_eq!(MemoryMode::decide(&store(), &settings, false), MemoryMode::decide(&store(), &settings, false));
            prop_assert!(matches!(MemoryMode::decide(&store(), &settings, true), MemoryMode::Off(Disabled::Environment)));
        }
    }

    /// A store with a client layer has the client in its path, so only that path is the store.
    #[test]
    fn the_store_of_a_client_layer_is_told_by_its_whole_path() {
        let layer = LayerName::try_from("acme-hub").expect("a layer name");
        let with_client =
            MemoryStore::decide(MemoryId::try_from("billing").expect("an id"), &[layer])
                .expect("one client");
        let folder = StoreFolder::new(
            &with_client,
            &AbsolutePath::try_from("/home/p/").expect("absolute"),
        );
        let DirectoryValue::Folder(named) =
            DirectoryValue::parse("/home/p/.local/share/agent-layerz/memory/acme-hub/billing/")
        else {
            panic!("a folder");
        };
        assert!(folder.is(&named));
        assert!(!store().is(&named));
    }
}
