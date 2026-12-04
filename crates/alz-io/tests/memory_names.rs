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
    use alz_io::{EnvSnapshot, RepoRoot, UnmigratedFolder, unmigrated_memory};
    use alz_test_support::ScratchDir;
    // Used only by the tests that need Unix (TASK-175.11).
    #[cfg(unix)]
    use alz_test_support::running_as_root;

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

    /// The listing for the repository at `dir`, opened as the commands open it.
    fn list_at(env: &EnvSnapshot, dir: &Path) -> Vec<UnmigratedFolder> {
        let at = AbsolutePath::try_from(dir.to_str().expect("text")).expect("absolute");
        let repository = RepoRoot::at(env, &at).expect("the repository opens");
        unmigrated_memory(env, &repository, &at, &store())
    }

    fn found(env: &EnvSnapshot, scratch: &ScratchDir) -> Vec<(String, usize)> {
        let at = root(scratch);
        list_at(env, Path::new(at.as_str()))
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

    // Unix only: FIFOs (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn links_subfolders_and_other_names_are_not_notes() {
        let scratch = scratch_with_repository();
        note(&scratch, ".claude", "real.md");
        let key = key_of(&scratch);
        let memory = format!("home/.claude/projects/{key}/memory");
        let real = scratch.real_path().expect("real");
        // A link to a regular `.md` file outside the folder, and a link to a regular file inside
        // it: a listing that followed links (`metadata`, not `symlink_metadata`) would count both.
        scratch.write("home/outside.md", "x").expect("written");
        scratch
            .make_link(format!("{memory}/linked.md"), real.join("home/outside.md"))
            .expect("linked");
        scratch
            .make_link(
                format!("{memory}/inside-link.md"),
                real.join(format!("{memory}/real.md")),
            )
            .expect("linked");
        scratch
            .make_link(format!("{memory}/to-folder.md"), real.join("home"))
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

    /// A linked worktree whose `.git` file names `<root>/repo/.git/worktrees/wt`, in the shape git
    /// writes, gets the key of the main worktree.
    #[test]
    fn a_linked_worktree_uses_the_key_of_the_main_worktree() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home").expect("made");
        scratch.make_dirs("repo/.git/worktrees/wt").expect("made");
        let real = scratch.real_path().expect("real");
        scratch.make_dirs("linked").expect("made");
        scratch
            .write(
                "linked/.git",
                format!("gitdir: {}/repo/.git/worktrees/wt\n", real.display()),
            )
            .expect("written");
        note(&scratch, ".claude", "a.md");
        let found: Vec<_> = list_at(&env(&scratch, &[]), &real.join("linked"))
            .into_iter()
            .map(|folder| folder.shown)
            .collect();
        assert_eq!(found, ["~/.claude"]);
    }

    /// The main root is taken from the text of the pointer, so a relative pointer in the same
    /// shape works too, and `commondir` is never needed.
    #[test]
    fn a_relative_pointer_in_the_standard_shape_leads_to_the_main_worktree() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home").expect("made");
        scratch.make_dirs("linked").expect("made");
        scratch
            .write("linked/.git", "gitdir: ../repo/.git/worktrees/wt\n")
            .expect("written");
        note(&scratch, ".claude", "a.md");
        let real = scratch.real_path().expect("real");
        let found = list_at(&env(&scratch, &[]), &real.join("linked"));
        assert_eq!(found.len(), 1);
    }

    /// A pointer that is not a standard linked-worktree folder gives the key of the root itself.
    #[test]
    fn a_gitdir_outside_the_worktrees_shape_falls_back_to_the_root() {
        for pointer in [
            "gitdir: /somewhere/else\n",
            "gitdir: /x/.git/modules/sub\n",
            "gitdir: /x/.git/worktrees\n",
            "gitdir: /x/worktrees/.git/wt\n",
            "gitdir:\n",
            "not a pointer\n",
        ] {
            let scratch = ScratchDir::new().expect("scratch");
            scratch.make_dirs("home").expect("made");
            scratch.make_dirs("repo").expect("made");
            scratch.write("repo/.git", pointer).expect("written");
            note(&scratch, ".claude", "a.md");
            assert_eq!(
                found(&env(&scratch, &[]), &scratch),
                [("~/.claude".to_owned(), 1)],
                "{pointer:?}"
            );
        }
    }

    /// A `.git` that is a pipe is not read: the open neither blocks nor fails the listing.
    // Unix only: FIFOs (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_pipe_named_dot_git_neither_hangs_nor_fails() {
        let scratch = ScratchDir::new().expect("scratch");
        scratch.make_dirs("home").expect("made");
        scratch.make_dirs("repo").expect("made");
        scratch.make_fifo("repo/.git").expect("a pipe");
        note(&scratch, ".claude", "a.md");
        assert_eq!(
            found(&env(&scratch, &[]), &scratch),
            [("~/.claude".to_owned(), 1)]
        );
    }

    /// The path in the pointer is untrusted and is never opened: a pointer into an account folder,
    /// in the standard shape, whose `commondir` is a pipe (an open would hang) opens nothing. The
    /// pointer then names another main root, so the repository's own notes are not found.
    // Unix only: FIFOs (TASK-175.11).
    #[cfg(unix)]
    #[test]
    fn a_pointer_into_an_account_folder_opens_nothing_there() {
        let scratch = scratch_with_repository();
        let real = scratch.real_path().expect("real");
        scratch
            .make_dirs("home/.claude/projects/x/.git/worktrees/wt")
            .expect("made");
        scratch
            .make_fifo("home/.claude/projects/x/.git/worktrees/wt/commondir")
            .expect("a pipe");
        scratch.remove_tree("repo/.git").expect("removed");
        scratch
            .write(
                "repo/.git",
                format!(
                    "gitdir: {}/home/.claude/projects/x/.git/worktrees/wt\n",
                    real.display()
                ),
            )
            .expect("written");
        note(&scratch, ".claude", "a.md");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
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
        let long = scratch.join("a".repeat(210));
        std::fs::create_dir(&long).expect("made");
        assert_eq!(list_at(&env(&scratch, &[]), &long).len(), 0);
    }

    // Unix only: file modes (TASK-175.11).
    #[cfg(unix)]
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

    /// Spec §7.14 "Sources", §9.1 (S3): a folder named like an account that links to the blocked
    /// folder is no account, so a note under its `projects/<key>/memory` is not listed.
    #[test]
    fn a_link_to_the_blocked_folder_is_no_account_so_its_notes_are_not_listed() {
        let scratch = scratch_with_repository();
        let key = key_of(&scratch);
        scratch
            .make_dirs(format!("home/.claude-alz-blocked/projects/{key}/memory"))
            .expect("made");
        scratch
            .write(
                format!("home/.claude-alz-blocked/projects/{key}/memory/a.md"),
                "x",
            )
            .expect("written");
        scratch
            .make_link("home/.claude-x", ".claude-alz-blocked")
            .expect("linked");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
    }

    /// Spec §7.14 "Sources" (N7): a memory folder whose real path lies within a blocked folder is
    /// not listed, even through a real account folder's link.
    #[test]
    fn a_memory_folder_that_links_into_a_blocked_folder_is_not_listed() {
        let scratch = scratch_with_repository();
        let key = key_of(&scratch);
        scratch
            .make_dirs("home/.claude-alz-blocked/inner")
            .expect("made");
        scratch
            .write("home/.claude-alz-blocked/inner/a.md", "x")
            .expect("written");
        scratch
            .make_dirs(format!("home/.claude/projects/{key}"))
            .expect("made");
        scratch
            .make_link(
                format!("home/.claude/projects/{key}/memory"),
                scratch
                    .real_path()
                    .expect("a real path")
                    .join("home/.claude-alz-blocked/inner"),
            )
            .expect("linked");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
    }

    /// Spec §7.14 "Sources" (TASK-153.9.3, N2): a memory folder whose real path is not inside an
    /// account folder is not listed, even though the path to it starts in one.
    #[test]
    fn a_memory_folder_that_links_out_of_the_account_folders_is_not_listed() {
        let scratch = scratch_with_repository();
        let key = key_of(&scratch);
        scratch.make_dirs("elsewhere").expect("made");
        scratch.write("elsewhere/a.md", "x").expect("written");
        scratch
            .make_dirs(format!("home/.claude/projects/{key}"))
            .expect("made");
        scratch
            .make_link(
                format!("home/.claude/projects/{key}/memory"),
                scratch.real_path().expect("a real path").join("elsewhere"),
            )
            .expect("linked");
        assert_eq!(found(&env(&scratch, &[]), &scratch), []);
    }
}
