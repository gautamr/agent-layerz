//! The settings reader behind the memory mode (spec §7.14 "Reading the settings files", §9.1,
//! decision-52): each file is opened below the repository root without following a link, as a
//! regular file of at most 1 MiB, and a linked worktree's local file is not looked for. Every run
//! has a fake `HOME`.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use alz_core::env::EnvVars;
    use alz_core::memory::{FileSettings, Ignored, MemoryKey, ScopeFile, SettingsFile, Unreadable};
    use alz_core::path::AbsolutePath;
    use alz_io::{EnvSnapshot, RepoRoot, read_settings_file};
    use alz_test_support::ScratchDir;

    fn read(scratch: &ScratchDir, file: SettingsFile) -> ScopeFile {
        let real = scratch.real_path().expect("a real path").join("repo");
        let root = AbsolutePath::try_from(real.to_str().expect("text")).expect("absolute");
        let env = EnvSnapshot::from_vars(
            std::iter::once((
                OsString::from("HOME"),
                scratch.join("home").into_os_string(),
            ))
            .collect::<EnvVars>(),
        );
        let repository = RepoRoot::at(&env, &root).expect("the repository opens");
        read_settings_file(&repository, &root, file)
    }

    fn scratch() -> ScratchDir {
        let scratch = ScratchDir::new().expect("a scratch directory");
        scratch.make_dirs("repo/.claude").expect("made");
        scratch.make_dir("home").expect("made");
        scratch
    }

    /// Spec §7.14 "Reading the settings files": a regular file is parsed, a missing one is absent,
    /// and the two files are told apart.
    #[test]
    fn a_regular_file_is_parsed_and_a_missing_one_is_absent() {
        let scratch = scratch();
        scratch
            .write(
                "repo/.claude/settings.local.json",
                r#"{"autoMemoryDirectory": ""}"#,
            )
            .expect("written");
        assert!(matches!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Read(FileSettings::Used(_))
        ));
        assert_eq!(read(&scratch, SettingsFile::Project), ScopeFile::Absent);
        scratch
            .write(
                "repo/.claude/settings.json",
                r#"{"autoMemoryDirectory": 1}"#,
            )
            .expect("written");
        assert_eq!(
            read(&scratch, SettingsFile::Project),
            ScopeFile::Read(FileSettings::Ignored(Ignored::WrongType(
                MemoryKey::Directory
            )))
        );
    }

    /// Spec §7.14 "Reading the settings files": a link is never followed, whether the file or the
    /// `.claude` folder is the link; and a folder or a pipe is not read.
    // Unix only: FIFOs (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_link_a_folder_or_a_pipe_is_not_read() {
        let scratch = scratch();
        let real = scratch.real_path().expect("a real path");
        scratch
            .write("outside.json", r#"{"autoMemoryDirectory": ""}"#)
            .expect("written");
        scratch
            .make_link(
                "repo/.claude/settings.local.json",
                real.join("outside.json"),
            )
            .expect("linked");
        assert_eq!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::Link)
        );
        scratch
            .remove_file("repo/.claude/settings.local.json")
            .expect("removed");
        scratch
            .make_dir("repo/.claude/settings.local.json")
            .expect("a folder");
        assert_eq!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::NotRegular)
        );
        scratch
            .remove_tree("repo/.claude/settings.local.json")
            .expect("removed");
        scratch
            .make_fifo("repo/.claude/settings.local.json")
            .expect("a pipe");
        assert_eq!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::NotRegular)
        );
        scratch
            .remove_file("repo/.claude/settings.local.json")
            .expect("removed");
        scratch.remove_tree("repo/.claude").expect("removed");
        scratch
            .make_link("repo/.claude", real.join("home"))
            .expect("linked");
        assert!(matches!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::Link | Unreadable::NotRegular)
        ));
    }

    /// Spec §7.14 "Reading the settings files": the cap is 1 MiB, to the byte.
    #[test]
    fn the_cap_is_one_mebibyte_to_the_byte() {
        let scratch = scratch();
        let head = r#"{"autoMemoryEnabled": true}"#;
        let fill = |length: usize| format!("{head}{}", " ".repeat(length - head.len()));
        scratch
            .write("repo/.claude/settings.local.json", fill(1024 * 1024))
            .expect("written");
        assert!(matches!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Read(FileSettings::Used(_))
        ));
        scratch
            .write("repo/.claude/settings.local.json", fill(1024 * 1024 + 1))
            .expect("written");
        assert_eq!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::TooLarge)
        );
    }

    /// Spec §7.14 "Reading the settings files": in a linked worktree Claude reads the local file at
    /// the main checkout's root, so the worktree's own file is not looked at, and the committed
    /// file still is.
    #[test]
    fn a_linked_worktree_has_no_local_file_to_read() {
        let scratch = scratch();
        scratch
            .write(
                "repo/.claude/settings.local.json",
                r#"{"autoMemoryDirectory": ""}"#,
            )
            .expect("written");
        scratch
            .write("repo/.claude/settings.json", "{}")
            .expect("written");
        scratch
            .write(
                "repo/.git",
                "gitdir: /somewhere/main/.git/worktrees/feature\n",
            )
            .expect("written");
        assert_eq!(
            read(&scratch, SettingsFile::Local),
            ScopeFile::Unreadable(Unreadable::LinkedWorktree)
        );
        assert!(matches!(
            read(&scratch, SettingsFile::Project),
            ScopeFile::Read(FileSettings::Used(_))
        ));
    }
}
