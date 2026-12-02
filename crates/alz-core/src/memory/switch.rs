//! What `alz memory use account|project` prints (spec §7.14 "Memory mode", §10.3, decision-52):
//! the line to add to `.claude/settings.local.json`, or the key to remove from it. The command
//! writes nothing; the person edits their own file, so this module only words the answer.

use crate::Stripped;
use crate::diagnostic::Message;
use crate::memory::DirectoryValue;
use crate::memory::mode_report::{LOCAL_FILE, TRACKED_WARNING};
use crate::memory::settings::{FileSettings, ScopeFile, Unreadable};

/// The line that sets account mode.
pub const ACCOUNT_LINE: &str = "\"autoMemoryDirectory\": \"\"";

/// Which mode the person asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Switch {
    /// Claude's default folder of the account it runs on: add [`ACCOUNT_LINE`].
    Account,
    /// The project store: remove the key.
    Project,
}

impl Switch {
    /// The word the person typed.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Project => "project",
        }
    }
}

/// Whether git tracks the local settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tracking {
    /// `git ls-files` lists it.
    Tracked,
    /// It is not in the index.
    NotTracked,
    /// Git was not asked or did not answer: not a repository, no git, or a failure.
    Unknown,
}

/// What the answer is made from.
#[derive(Debug, Clone, Copy)]
pub struct SwitchFacts<'a> {
    /// The mode asked for.
    pub switch: Switch,
    /// The local settings file as alz found it.
    pub local: &'a ScopeFile,
    /// Whether git tracks it.
    pub tracking: Tracking,
    /// The mode today as one line: [`ModeReport::headline`](crate::memory::ModeReport::headline), or `memory mode: unknown (<why>)`
    /// when the store could not be named.
    pub mode: &'a str,
}

/// Why `alz memory use` stops before it prints the line: `error [memory-use] <text>`, exit 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// There is no repository here.
    NoRepository,
    /// `layer.yaml` cannot be used.
    Repair,
    /// The manifest has no `memory.id`: there is no store to switch to or from.
    NoMemoryId,
}

impl Refusal {
    /// The text after `error [memory-use] `.
    #[must_use]
    pub fn message(self) -> Message {
        Message::new(match self {
            Self::NoRepository => {
                "there is no repository here; run alz memory use in a repository whose layer.yaml sets memory.id"
            }
            Self::Repair => "layer.yaml cannot be used; run alz lint and repair it",
            Self::NoMemoryId => {
                "layer.yaml sets no memory.id, so there is no project store: Claude already keeps this repository's memory in the folder of the account it runs on"
            }
        })
    }
}

fn file_state(facts: &SwitchFacts<'_>) -> String {
    let existing = match (facts.local, facts.tracking) {
        (ScopeFile::Absent, _) => return "does not exist".to_owned(),
        (ScopeFile::Unreadable(Unreadable::LinkedWorktree), _) => {
            return "Claude reads it at the main checkout's root, not in this worktree; alz did not look at it"
                .to_owned();
        }
        (_, Tracking::Tracked) => "exists, tracked by git",
        (_, Tracking::NotTracked) => "exists, not tracked by git",
        (_, Tracking::Unknown) => "exists, whether git tracks it is not known",
    };
    existing.to_owned()
}

/// What the file holds for `autoMemoryDirectory`, in words, and whether that already is what the
/// switch asks for.
fn key_state(facts: &SwitchFacts<'_>) -> String {
    match facts.local {
        ScopeFile::Absent => "the file does not exist, so it does not have the key".to_owned(),
        ScopeFile::Unreadable(why) => format!("alz could not check the key: the file {why}"),
        ScopeFile::Read(FileSettings::Ignored(why)) => format!(
            "the file {why}, so Claude ignores it whole and it has no usable key; fix it as you add the line"
        ),
        ScopeFile::Read(FileSettings::Used(setting)) => match (&setting.directory, facts.switch) {
            (None, _) => "the file does not have the key".to_owned(),
            (Some(DirectoryValue::Unusable), Switch::Account) => {
                "the file already has a value Claude does not use, which is account mode".to_owned()
            }
            (Some(DirectoryValue::Folder(folder)), Switch::Account) => format!(
                "the file sets the key to {}; replace it",
                Stripped::from_untrusted(folder.as_str())
            ),
            (Some(DirectoryValue::Unusable), Switch::Project) => {
                "the file has the key with a value Claude does not use; remove it".to_owned()
            }
            (Some(DirectoryValue::Folder(folder)), Switch::Project) => format!(
                "the file has the key, set to {}; remove it",
                Stripped::from_untrusted(folder.as_str())
            ),
        },
    }
}

/// The lines `alz memory use` prints, on standard output.
#[must_use]
pub fn switch_lines(facts: &SwitchFacts<'_>) -> Vec<String> {
    // In a linked worktree Claude reads the main checkout's file, so that is the one to edit.
    let file = if matches!(
        facts.local,
        ScopeFile::Unreadable(Unreadable::LinkedWorktree)
    ) {
        format!(
            "{LOCAL_FILE} at the root of the main checkout (not in this worktree: Claude reads it there, and alz does not look there)"
        )
    } else {
        LOCAL_FILE.to_owned()
    };
    let action = match facts.switch {
        Switch::Account => vec![
            format!("add this line to the top-level JSON object of {file}:"),
            format!("  {ACCOUNT_LINE}"),
        ],
        Switch::Project => vec![format!(
            "remove the key \"autoMemoryDirectory\" from the top-level JSON object of {file}"
        )],
    };
    let notes = match facts.switch {
        Switch::Account => {
            "the notes in the project store stay where they are, and Claude starts from the notes in the account folder; to carry them over, copy them into the account's projects/<key>/memory/ folder without overwriting any file"
        }
        Switch::Project => {
            "notes Claude kept in your account folders are not in the project store; alz memory migrate copies them in (a dry run first)"
        }
    };
    let tracked = (facts.tracking == Tracking::Tracked).then(|| TRACKED_WARNING.to_owned());
    [
        format!("memory use {}: alz writes nothing", facts.switch.as_str()),
        format!("file: {LOCAL_FILE} ({})", file_state(facts)),
        facts.mode.to_owned(),
    ]
    .into_iter()
    .chain(action)
    .chain([key_state(facts)])
    .chain([
        "keep the file out of git: a tracked file counts as the repository's, so its value would reach every teammate's clone".to_owned(),
        notes.to_owned(),
    ])
    .chain(tracked)
    .collect()
}

#[cfg(test)]
mod tests {
    use super::{Switch, SwitchFacts, Tracking, switch_lines};
    use crate::memory::{FileSettings, MemoryId, MemoryStore, ModeReport, ScopeFile, Unreadable};
    use crate::path::AbsolutePath;

    fn lines(switch: Switch, local: &ScopeFile, tracking: Tracking) -> Vec<String> {
        let store = MemoryStore::decide(MemoryId::try_from("billing").expect("an id"), &[])
            .expect("a store");
        let home = AbsolutePath::try_from("/home/p").expect("absolute");
        let mode = ModeReport::find(&store, Some(&home), local, &ScopeFile::Absent, false);
        switch_lines(&SwitchFacts {
            switch,
            local,
            tracking,
            mode: &mode.headline(),
        })
    }

    fn file(text: &str) -> ScopeFile {
        ScopeFile::Read(FileSettings::parse(text.as_bytes()).expect("a file alz reads"))
    }

    /// Spec §7.14 "Memory mode": for account mode the command prints the one line to add, says
    /// whether the file exists and is tracked, and that it writes nothing.
    #[test]
    fn account_prints_the_line_to_add_and_the_state_of_the_file() {
        let text = lines(Switch::Account, &ScopeFile::Absent, Tracking::NotTracked).join("\n");
        assert!(
            text.starts_with("memory use account: alz writes nothing\n"),
            "{text}"
        );
        assert!(
            text.contains("file: .claude/settings.local.json (does not exist)\n"),
            "{text}"
        );
        assert!(
            text.contains("memory mode: project (memory.id)\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "add this line to the top-level JSON object of .claude/settings.local.json:\n  \"autoMemoryDirectory\": \"\"\n"
            ),
            "{text}"
        );
        assert!(text.contains("the file does not exist, so it does not have the key"));
        assert!(text.contains("keep the file out of git"));
        assert!(!text.contains("tracked by git, so"), "{text}");
        let existing = lines(Switch::Account, &file("{}"), Tracking::NotTracked).join("\n");
        assert!(
            existing.contains("(exists, not tracked by git)"),
            "{existing}"
        );
        let unsure = lines(Switch::Account, &file("{}"), Tracking::Unknown).join("\n");
        assert!(
            unsure.contains("whether git tracks it is not known"),
            "{unsure}"
        );
    }

    /// Spec §7.14 "Memory mode": for project mode the command says to remove the key, and says
    /// whether the file has it; a tracked file also gets the warning.
    #[test]
    fn project_says_to_remove_the_key_and_a_tracked_file_warns() {
        let local = file(r#"{"autoMemoryDirectory": ""}"#);
        let text = lines(Switch::Project, &local, Tracking::Tracked).join("\n");
        assert!(text.contains("(exists, tracked by git)"), "{text}");
        assert!(
            text.contains("memory mode: account (.claude/settings.local.json)"),
            "{text}"
        );
        assert!(
            text.contains(
                "remove the key \"autoMemoryDirectory\" from the top-level JSON object of .claude/settings.local.json\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("the file has the key with a value Claude does not use; remove it"),
            "{text}"
        );
        assert!(
            text.ends_with(
                "warning: .claude/settings.local.json is tracked by git, so its memory setting applies to every clone"
            ),
            "{text}"
        );
        let without = lines(Switch::Project, &file("{}"), Tracking::NotTracked).join("\n");
        assert!(
            without.contains("the file does not have the key"),
            "{without}"
        );
    }

    /// Spec §7.14 "Reading the settings files": when the file cannot be read, or Claude ignores
    /// it, the command says so and still prints the line.
    #[test]
    fn an_unreadable_or_ignored_file_is_told_and_the_line_is_still_printed() {
        for (local, expected) in [
            (
                ScopeFile::Unreadable(Unreadable::Link),
                "alz could not check the key: the file is a link, which alz does not follow",
            ),
            (
                file("{"),
                "the file is not valid JSON, so Claude ignores it whole and it has no usable key",
            ),
        ] {
            let text = lines(Switch::Account, &local, Tracking::Unknown).join("\n");
            assert!(text.contains(expected), "{text}");
            assert!(text.contains("  \"autoMemoryDirectory\": \"\"\n"), "{text}");
        }
    }

    /// Spec §7.14 "Reading the settings files": in a linked worktree the command names the main
    /// checkout's file as the one to edit, not the worktree's.
    #[test]
    fn in_a_linked_worktree_the_main_checkouts_file_is_the_one_to_edit() {
        for switch in [Switch::Account, Switch::Project] {
            let text = lines(
                switch,
                &ScopeFile::Unreadable(Unreadable::LinkedWorktree),
                Tracking::Unknown,
            )
            .join("\n");
            assert!(
                text.contains(
                    "of .claude/settings.local.json at the root of the main checkout (not in this worktree"
                ),
                "{text}"
            );
            assert!(
                !text.contains("object of .claude/settings.local.json:")
                    && !text.contains("object of .claude/settings.local.json\n"),
                "{text}"
            );
        }
    }

    /// A pinned folder in the file is named stripped, and the account switch says to replace it.
    #[test]
    fn a_pinned_folder_is_named_and_to_be_replaced() {
        let local = file(r#"{"autoMemoryDirectory": "~/.claude-work/projects/x/memory/"}"#);
        let text = lines(Switch::Account, &local, Tracking::NotTracked).join("\n");
        assert!(
            text.contains("the file sets the key to ~/.claude-work/projects/x/memory/; replace it"),
            "{text}"
        );
    }
}
