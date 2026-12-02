//! The memory mode as `alz doctor`, `alz ls` and `alz memory use` report it (spec §7.14 "Memory
//! mode", "Reading the settings files", §10.3): the decision of [`MemoryMode`] over the two
//! repository files and the environment, with the wording of every line. Pure: the files and the
//! variable arrive as values.

use crate::Stripped;
use crate::memory::settings::{FileSettings, Ignored, ScopeFile, Unreadable};
use crate::memory::{
    DirectoryValue, Disabled, MemoryMode, MemoryStore, Scope, ScopeSetting, ScopeSettings,
    StoreFolder,
};
use crate::path::AbsolutePath;

/// The local settings file, which a person keeps out of git.
pub const LOCAL_FILE: &str = ".claude/settings.local.json";
/// The committed settings file, where `memory.id` writes the store.
pub const PROJECT_FILE: &str = ".claude/settings.json";

/// The warning of account mode, whichever command shows it.
pub const ACCOUNT_WARNING: &str = "warning: memory mode is account: Claude keeps this repository's memory in the folder of the account it runs on, so switching accounts starts from that account's notes; alz memory use project";

/// The warning of a tracked local settings file that sets a memory key.
pub const TRACKED_WARNING: &str = "warning: .claude/settings.local.json is tracked by git, so its memory setting applies to every clone";

/// One of the two files alz reads for the mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsFile {
    /// `.claude/settings.local.json`.
    Local,
    /// `.claude/settings.json`.
    Project,
}

impl SettingsFile {
    /// The file's path from the repository root.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Local => LOCAL_FILE,
            Self::Project => PROJECT_FILE,
        }
    }
}

/// Why the mode cannot be told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unknown {
    /// `HOME` is not an absolute path, so the store's absolute spelling cannot be compared.
    HomeNotAbsolute,
    /// The local settings file exists but its content was not read.
    LocalUnreadable(Unreadable),
    /// The committed settings file exists but its content was not read: the store is not assumed.
    ProjectUnreadable(Unreadable),
}

/// The memory mode of one clone for the person running alz, or why it is not known, with the
/// settings files Claude ignores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModeReport {
    mode: Result<MemoryMode, Unknown>,
    ignored: Vec<(SettingsFile, Ignored)>,
}

impl ModeReport {
    /// The mode for a repository whose store is `store`, from the two files and from whether
    /// `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1` is set in this shell. alz never reads user or managed
    /// settings, so the user scope is empty.
    ///
    /// The project scope holds the store when the committed file is absent (the build has not
    /// written it yet) or does not set `autoMemoryDirectory`, and what the file says when it does.
    /// A committed file that Claude ignores whole holds nothing, and one whose content was not read
    /// leaves the mode unknown: the store is not assumed.
    #[must_use]
    pub fn find(
        store: &MemoryStore,
        home: Option<&AbsolutePath>,
        local: &ScopeFile,
        project: &ScopeFile,
        environment_disables: bool,
    ) -> Self {
        let ignored = [
            (SettingsFile::Local, local),
            (SettingsFile::Project, project),
        ]
        .into_iter()
        .filter_map(|(file, scope)| match scope {
            ScopeFile::Read(FileSettings::Ignored(why)) => Some((file, *why)),
            ScopeFile::Read(_) | ScopeFile::Absent | ScopeFile::Unreadable(_) => None,
        })
        .collect();
        let mode = match (home, local, project) {
            (_, ScopeFile::Unreadable(why), _) => Err(Unknown::LocalUnreadable(*why)),
            (_, _, ScopeFile::Unreadable(why)) => Err(Unknown::ProjectUnreadable(*why)),
            (None, _, _) => Err(Unknown::HomeNotAbsolute),
            (Some(home), _, _) => {
                let committed = project.setting();
                let settings = ScopeSettings {
                    local: local.setting(),
                    project: match project {
                        ScopeFile::Read(FileSettings::Ignored(_)) => ScopeSetting::default(),
                        ScopeFile::Read(FileSettings::Used(_))
                        | ScopeFile::Absent
                        | ScopeFile::Unreadable(_) => ScopeSetting {
                            directory: committed
                                .directory
                                .or_else(|| Some(DirectoryValue::parse(&store.path()))),
                            enabled: committed.enabled,
                        },
                    },
                    user: ScopeSetting::default(),
                };
                Ok(MemoryMode::decide(
                    &StoreFolder::new(store, home),
                    &settings,
                    environment_disables,
                ))
            }
        };
        Self { mode, ignored }
    }

    /// The mode, when it is known.
    #[must_use]
    pub const fn mode(&self) -> Option<&MemoryMode> {
        match &self.mode {
            Ok(mode) => Some(mode),
            Err(_) => None,
        }
    }

    /// Whether the mode is account mode.
    #[must_use]
    pub const fn is_account(&self) -> bool {
        matches!(&self.mode, Ok(MemoryMode::Account { .. }))
    }

    /// `<mode> (<source>)`, the text after `memory mode: ` and in the `mode` row of `alz ls`.
    #[must_use]
    pub fn text(&self) -> String {
        match &self.mode {
            Ok(mode) => mode_text(mode),
            Err(Unknown::HomeNotAbsolute) => "unknown (HOME is not an absolute path)".to_owned(),
            Err(Unknown::LocalUnreadable(why)) => format!("unknown ({LOCAL_FILE} {why})"),
            Err(Unknown::ProjectUnreadable(why)) => format!("unknown ({PROJECT_FILE} {why})"),
        }
    }

    /// `memory mode: <mode> (<source>)`.
    #[must_use]
    pub fn headline(&self) -> String {
        format!("memory mode: {}", self.text())
    }

    /// The lines that follow the headline in `alz doctor` and `alz ls`, none of which is a
    /// problem: a note for each settings file Claude ignores, and the account-mode warning.
    #[must_use]
    pub fn following_lines(&self) -> Vec<String> {
        self.ignored
            .iter()
            .map(|(file, why)| ignored_note(*file, *why))
            .chain(self.is_account().then(|| ACCOUNT_WARNING.to_owned()))
            .collect()
    }

    /// The files Claude ignores whole, with why.
    #[must_use]
    pub fn ignored(&self) -> &[(SettingsFile, Ignored)] {
        &self.ignored
    }
}

/// `note: <file> <why>; Claude ignores the whole file`.
#[must_use]
pub fn ignored_note(file: SettingsFile, why: Ignored) -> String {
    format!(
        "note: {} {why}; Claude ignores the whole file, so it sets no memory key",
        file.path()
    )
}

/// The file a scope's value came from, for a mode that names the scope.
const fn scope_text(scope: Scope) -> &'static str {
    match scope {
        Scope::Local => LOCAL_FILE,
        Scope::Project => PROJECT_FILE,
        Scope::User => "user settings",
    }
}

fn mode_text(mode: &MemoryMode) -> String {
    match mode {
        MemoryMode::Project {
            source: Scope::Project,
        } => "project (memory.id)".to_owned(),
        MemoryMode::Project { source } => format!("project ({})", scope_text(*source)),
        MemoryMode::Account {
            source: Some(source),
        } => {
            format!("account ({})", scope_text(*source))
        }
        MemoryMode::Account { source: None } => {
            "account (no autoMemoryDirectory is set)".to_owned()
        }
        MemoryMode::Pinned { folder, source } => format!(
            "other folder {} ({})",
            Stripped::from_untrusted(folder.as_str()),
            scope_text(*source)
        ),
        MemoryMode::Off(Disabled::Environment) => {
            "off (CLAUDE_CODE_DISABLE_AUTO_MEMORY in this shell)".to_owned()
        }
        MemoryMode::Off(Disabled::Setting(source)) => format!("off ({})", scope_text(*source)),
    }
}

#[cfg(test)]
mod tests {
    use super::ModeReport;
    use crate::layer::LayerName;
    use crate::memory::settings::{FileSettings, ScopeFile, Unreadable};
    use crate::memory::{MemoryId, MemoryStore};
    use crate::path::AbsolutePath;

    fn store() -> MemoryStore {
        MemoryStore::decide(MemoryId::try_from("billing").expect("an id"), &[]).expect("a store")
    }

    fn home() -> AbsolutePath {
        AbsolutePath::try_from("/home/p").expect("absolute")
    }

    fn file(text: &str) -> ScopeFile {
        ScopeFile::Read(FileSettings::parse(text.as_bytes()).expect("a file alz reads"))
    }

    fn find(local: &ScopeFile, project: &ScopeFile, environment: bool) -> ModeReport {
        ModeReport::find(&store(), Some(&home()), local, project, environment)
    }

    /// Spec §7.14 "Memory mode": with `memory.id` and no local key, project mode comes from
    /// `memory.id`, whether the committed file holds the store or the build has not run yet.
    #[test]
    fn the_store_is_project_mode_from_memory_id() {
        let committed =
            file(r#"{"autoMemoryDirectory": "~/.local/share/agent-layerz/memory/_/billing/"}"#);
        for project in [&committed, &ScopeFile::Absent] {
            for local in [&ScopeFile::Absent, &file("{}")] {
                let report = find(local, project, false);
                assert_eq!(report.text(), "project (memory.id)");
                assert_eq!(report.headline(), "memory mode: project (memory.id)");
                assert_eq!(report.following_lines(), Vec::<String>::new());
            }
        }
    }

    /// Spec §7.14 "Memory mode": an empty local value is account mode, named by the local file,
    /// with the account-mode warning after it.
    #[test]
    fn an_empty_local_value_is_account_mode_with_the_warning() {
        let report = find(
            &file(r#"{"autoMemoryDirectory": ""}"#),
            &ScopeFile::Absent,
            false,
        );
        assert_eq!(report.text(), "account (.claude/settings.local.json)");
        assert!(report.is_account());
        assert_eq!(report.following_lines(), [super::ACCOUNT_WARNING]);
    }

    /// Spec §7.14 "Memory mode": every other mode and its source, in the words of the report.
    #[test]
    fn each_other_mode_names_its_source() {
        let cases = [
            (
                r#"{"autoMemoryDirectory": "~/pinned/"}"#,
                false,
                "other folder ~/pinned/ (.claude/settings.local.json)",
            ),
            (
                r#"{"autoMemoryEnabled": false}"#,
                false,
                "off (.claude/settings.local.json)",
            ),
            (
                "{}",
                true,
                "off (CLAUDE_CODE_DISABLE_AUTO_MEMORY in this shell)",
            ),
            (
                r#"{"autoMemoryDirectory": "~/.local/share/agent-layerz/memory/_/billing"}"#,
                false,
                "project (.claude/settings.local.json)",
            ),
        ];
        for (local, environment, expected) in cases {
            assert_eq!(
                find(&file(local), &ScopeFile::Absent, environment).text(),
                expected,
                "{local}"
            );
        }
    }

    /// Spec §7.14 "Reading the settings files": a committed file that sets another folder, or
    /// an `autoMemoryEnabled: false`, is what Claude uses, so the mode follows it.
    #[test]
    fn a_committed_file_that_sets_another_value_decides_over_memory_id() {
        let local = ScopeFile::Absent;
        assert_eq!(
            find(&local, &file(r#"{"autoMemoryDirectory": ""}"#), false).text(),
            "account (.claude/settings.json)"
        );
        assert_eq!(
            find(&local, &file(r#"{"autoMemoryEnabled": false}"#), false).text(),
            "off (.claude/settings.json)"
        );
    }

    /// Spec §7.14 "Reading the settings files": a file Claude ignores contributes nothing and is
    /// told in a note; the mode is what the files below it say.
    #[test]
    fn an_ignored_file_gives_a_note_and_no_values() {
        let report = find(
            &file(r#"{"autoMemoryDirectory": 5}"#),
            &ScopeFile::Absent,
            false,
        );
        assert_eq!(report.text(), "project (memory.id)");
        assert_eq!(
            report.following_lines(),
            [
                "note: .claude/settings.local.json sets autoMemoryDirectory to something other than a string; Claude ignores the whole file, so it sets no memory key"
            ]
        );
        let broken = find(&file("{"), &ScopeFile::Absent, false);
        assert_eq!(broken.text(), "project (memory.id)");
        assert_eq!(broken.following_lines().len(), 1);
    }

    /// Spec §7.14 "Reading the settings files": a local file whose content was not read leaves
    /// the mode unknown, with the reason, and so does an unreadable committed file.
    #[test]
    fn an_unreadable_local_file_leaves_the_mode_unknown() {
        for (why, text) in [
            (
                Unreadable::Link,
                "unknown (.claude/settings.local.json is a link, which alz does not follow)",
            ),
            (
                Unreadable::LinkedWorktree,
                "unknown (.claude/settings.local.json is read by Claude at the main checkout's root, not in this worktree)",
            ),
        ] {
            let report = find(&ScopeFile::Unreadable(why), &ScopeFile::Absent, false);
            assert_eq!(report.text(), text);
            assert_eq!(report.mode(), None);
            assert!(!report.is_account());
        }
        // A committed file whose content was not read leaves the mode unknown: the store is not
        // assumed (spec §7.14 "Reading the settings files").
        let committed_link = find(
            &ScopeFile::Absent,
            &ScopeFile::Unreadable(Unreadable::Link),
            false,
        );
        assert_eq!(
            committed_link.text(),
            "unknown (.claude/settings.json is a link, which alz does not follow)"
        );
        // A committed file that Claude ignores whole holds nothing: Claude uses no store.
        let ignored = find(&ScopeFile::Absent, &file("{"), false);
        assert_eq!(ignored.text(), "account (no autoMemoryDirectory is set)");
        assert_eq!(ignored.following_lines().len(), 2);
    }

    /// Without an absolute `HOME` the store's absolute spelling cannot be compared, so the mode is
    /// unknown rather than guessed.
    #[test]
    fn without_an_absolute_home_the_mode_is_unknown() {
        let report = ModeReport::find(
            &store(),
            None,
            &ScopeFile::Absent,
            &ScopeFile::Absent,
            false,
        );
        assert_eq!(report.text(), "unknown (HOME is not an absolute path)");
        assert_eq!(report.mode(), None);
    }

    /// The store of a client layer is compared by its whole path.
    #[test]
    fn the_store_of_a_client_layer_is_project_mode_in_either_spelling() {
        let client = LayerName::try_from("acme-hub").expect("a layer name");
        let store = MemoryStore::decide(MemoryId::try_from("billing").expect("an id"), &[client])
            .expect("a store");
        let local = file(
            r#"{"autoMemoryDirectory": "/home/p/.local/share/agent-layerz/memory/acme-hub/billing/"}"#,
        );
        let report = ModeReport::find(&store, Some(&home()), &local, &ScopeFile::Absent, false);
        assert_eq!(report.text(), "project (.claude/settings.local.json)");
    }
}
