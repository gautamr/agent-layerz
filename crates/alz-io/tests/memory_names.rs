//! The names-only listing behind the warning `memory-migrate` (spec §7.14 "Detecting unmigrated
//! memory", §9.1): the notes of `<account>/projects/<key>/memory/` against the
//! store's. No file in an account folder or in the store is opened, which the tests show by taking
//! every permission from the files. Every run has a fake `HOME`.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::Path;

    use alz_core::env::EnvVars;
    use alz_core::memory::{MemoryId, MemoryStore};
    use alz_core::path::AbsolutePath;
    use alz_io::{EnvSnapshot, UnmigratedFolder, unmigrated_memory};
    use alz_test_support::{ScratchDir, running_as_root};

    /// The key of `<real scratch>/repo`, which is the root every test builds from.
    fn key_of(scratch: &ScratchDir) -> String {
        let real = scratch.real_path().expect("a real path");
        format!("{}/repo", real.display())
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    }

    fn env(scratch: &ScratchDir, extra: &[(&str, &Path)]) -> EnvSnapshot {
        let home = scratch.real_path().expect("a real path").join("home");
        EnvSnapshot::from_vars(
            std::iter::once(("HOME", home.as_path()))
                .chain(extra.iter().copied())
                .map(|(name, path)| (OsString::from(name), path.as_os_str().to_owned()))
                .collect::<EnvVars>(),
        )
    }

    fn store() -> MemoryStore {
        MemoryStore::decide(MemoryId::try_from("shop").expect("an id"), &[]).expect("a store")
    }

    const STORE_FOLDER: &str = "home/.local/share/agent-layerz/memory/_/shop";

    fn root(scratch: &ScratchDir) -> AbsolutePath {
        let real = scratch.real_path().expect("a real path").join("repo");
        AbsolutePath::try_from(real.to_str().expect("text")).expect("absolute")
    }

    fn found(env: &EnvSnapshot, scratch: &ScratchDir) -> Vec<(String, usize)> {
        unmigrated_memory(env, &root(scratch), &store())
            .into_iter()
            .map(|UnmigratedFolder { shown, missing }| (shown, missing.get()))
            .collect()
    }

    fn scratch_with_repository() -> ScratchDir {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("repo/.git").expect("made");
        scratch.make_dirs("home").expect("made");
        scratch
    }

    fn note(scratch: &ScratchDir, account: &str, name: &str) {
        let key = key_of(scratch);
        scratch
            .make_dirs(format!("home/{account}/projects/{key}/memory"))
            .expect("made");
        scratch
            .write(format!("home/{account}/projects/{key}/memory/{name}"), "x")
            .expect("written");
    }

    #[test]
    fn a_note_the_store_lacks_is_counted_for_its_account_folder_written_from_home() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "a.md");
        note(&scratch, ".claude", "b.md");
        note(&scratch, ".claude-work", "c.md");
        scratch.make_dirs(STORE_FOLDER).expect("made");
        scratch
            .write(format!("{STORE_FOLDER}/a.md"), "x")
            .expect("written");
        assert_eq!(
            found(&env(&scratch, &[]), &scratch),
            [
                ("~/.claude".to_owned(), 1),
                ("~/.claude-work".to_owned(), 1)
            ]
        );
    }

    #[test]
    fn nothing_is_counted_when_the_store_holds_every_name_and_a_case_variant_is_held() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "Feedback.md");
        note(&scratch, ".claude", "MEMORY.md");
        scratch.make_dirs(STORE_FOLDER).expect("made");
        scratch
            .write(format!("{STORE_FOLDER}/feedback.md"), "x")
            .expect("written");
        scratch
            .write(format!("{STORE_FOLDER}/memory.md"), "x")
            .expect("written");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
    }

    #[test]
    fn a_store_that_does_not_exist_holds_no_name() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "a.md");
        assert_eq!(
            found(&env(&scratch, &[]), &scratch),
            [("~/.claude".to_owned(), 1)]
        );
    }

    #[test]
    fn a_projects_folder_reached_through_two_account_folders_is_counted_once_under_the_first() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "a.md");
        scratch.make_dirs("home/.claude-alt").expect("made");
        scratch
            .make_link(
                "home/.claude-alt/projects",
                scratch
                    .real_path()
                    .expect("a real path")
                    .join("home/.claude/projects"),
            )
            .expect("linked");
        assert_eq!(
            found(&env(&scratch, &[]), &scratch),
            [("~/.claude".to_owned(), 1)]
        );
    }

    #[test]
    fn links_subfolders_and_other_names_are_not_notes() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "real.md");
        let key = key_of(&scratch);
        let memory = format!("home/.claude/projects/{key}/memory");
        scratch
            .make_link(
                format!("{memory}/linked.md"),
                scratch.real_path().expect("real").join("home"),
            )
            .expect("linked");
        scratch
            .make_dirs(format!("{memory}/folder.md"))
            .expect("made");
        scratch
            .write(format!("{memory}/notes.txt"), "x")
            .expect("written");
        scratch
            .write(format!("{memory}/.hidden.md"), "x")
            .expect("written");
        scratch
            .make_fifo(format!("{memory}/fifo.md"))
            .expect("fifo");
        assert_eq!(
            found(&env(&scratch, &[]), &scratch),
            [("~/.claude".to_owned(), 1)]
        );
    }

    #[test]
    fn the_configured_folder_comes_first_and_one_outside_home_is_shown_as_it_is() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "a.md");
        let key = key_of(&scratch);
        scratch
            .make_dirs(format!("config/projects/{key}/memory"))
            .expect("made");
        scratch
            .write(format!("config/projects/{key}/memory/b.md"), "x")
            .expect("written");
        let config = scratch.real_path().expect("real").join("config");
        let shown = config.display().to_string();
        assert_eq!(
            found(&env(&scratch, &[("CLAUDE_CONFIG_DIR", &config)]), &scratch),
            [(shown, 1), ("~/.claude".to_owned(), 1)]
        );
    }

    #[test]
    fn a_blocked_folder_is_not_listed() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude-alz-blocked", "a.md");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
    }

    #[test]
    fn a_linked_worktree_uses_the_key_of_the_main_worktree() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home").expect("made");
        scratch.make_dirs("repo/.git/worktrees/wt").expect("made");
        scratch
            .write("repo/.git/worktrees/wt/commondir", "../..\n")
            .expect("written");
        let real = scratch.real_path().expect("real");
        scratch.make_dirs("linked").expect("made");
        scratch
            .write(
                "linked/.git",
                format!("gitdir: {}/repo/.git/worktrees/wt\n", real.display()),
            )
            .expect("written");
        note(&scratch, ".claude", "a.md");
        let linked =
            AbsolutePath::try_from(real.join("linked").to_str().expect("text")).expect("absolute");
        let found: Vec<_> = unmigrated_memory(&env(&scratch, &[]), &linked, &store())
            .into_iter()
            .map(|folder| folder.shown)
            .collect();
        assert_eq!(found, ["~/.claude"]);
    }

    #[test]
    fn the_project_dir_name_variable_renames_the_key() {
        let scratch = scratch_with_repository();
        scratch
            .make_dirs("home/.claude/projects/renamed/memory")
            .expect("made");
        scratch
            .write("home/.claude/projects/renamed/memory/a.md", "x")
            .expect("written");
        let renamed = Path::new("renamed");
        assert_eq!(
            found(
                &env(&scratch, &[("CLAUDE_CODE_PROJECT_DIR_NAME", renamed)]),
                &scratch
            ),
            [("~/.claude".to_owned(), 1)]
        );
    }

    #[test]
    fn a_key_over_200_characters_gives_nothing() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home/.claude").expect("made");
        let long =
            AbsolutePath::try_from(format!("/{}", "a".repeat(250)).as_str()).expect("absolute");
        assert_eq!(
            unmigrated_memory(&env(&scratch, &[]), &long, &store()).len(),
            0
        );
    }

    #[test]
    fn no_file_in_an_account_folder_or_the_store_is_opened() {
        if running_as_root() {
            return;
        }
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "secret.md");
        note(&scratch, ".claude", "kept.md");
        scratch.make_dirs(STORE_FOLDER).expect("made");
        scratch
            .write(format!("{STORE_FOLDER}/kept.md"), "x")
            .expect("written");
        let key = key_of(&scratch);
        let files = [
            format!("home/.claude/projects/{key}/memory/secret.md"),
            format!("home/.claude/projects/{key}/memory/kept.md"),
            format!("{STORE_FOLDER}/kept.md"),
        ];
        for file in &files {
            scratch.set_mode(file, 0o000).expect("mode");
        }
        let counted = found(&env(&scratch, &[]), &scratch);
        // Every file has mode 000, so an open of any of them would have failed; the names came
        // from listings alone. The modes are restored so the folder is removed.
        for file in &files {
            scratch.set_mode(file, 0o600).expect("restored");
        }
        assert_eq!(counted, [("~/.claude".to_owned(), 1)]);
    }
}
