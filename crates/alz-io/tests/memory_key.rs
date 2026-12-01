//! The key folder `alz memory migrate` reads (spec §7.14 "Moving existing memory", decision-51,
//! TASK-153.9.3 N1): a linked worktree's pointer is bound by git's back-pointer, and a key that
//! mise or direnv moved is refused. Every run has a fake `HOME` in a scratch folder.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::path::{Path, PathBuf};

    use alz_core::env::EnvVars;
    use alz_core::memory::migrate::KeyProblem;
    use alz_core::path::AbsolutePath;
    use alz_io::{EnvSnapshot, KeyRefusal, RepoRoot, migration_key};
    use alz_test_support::ScratchDir;

    fn env(home: &Path, extra: &[(&str, &str)]) -> EnvSnapshot {
        EnvSnapshot::from_vars(
            std::iter::once(("HOME", home.to_str().expect("text")))
                .chain(extra.iter().copied())
                .map(|(name, value)| (OsString::from(name), OsString::from(value)))
                .collect::<EnvVars>(),
        )
    }

    fn dash(path: &Path) -> String {
        path.to_string_lossy()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect()
    }

    /// A main repository `main` and a linked worktree `wt` whose `.git` points into
    /// `main/.git/worktrees/wt`, with `back` as the content of that folder's `gitdir` file.
    fn world(back: Option<&dyn Fn(&Path) -> String>) -> (ScratchDir, PathBuf, PathBuf) {
        let scratch = ScratchDir::new().expect("scratch");
        let real = scratch.real_path().expect("a real path");
        for folder in ["home", "main/.git/worktrees/wt", "wt"] {
            scratch.make_dirs(folder).expect("made");
        }
        scratch
            .write(
                "wt/.git",
                format!("gitdir: {}/main/.git/worktrees/wt\n", real.display()),
            )
            .expect("written");
        if let Some(back) = back {
            scratch
                .write("main/.git/worktrees/wt/gitdir", back(&real))
                .expect("written");
        }
        (scratch, real.join("main"), real.join("wt"))
    }

    fn opened(
        scratch: &ScratchDir,
        root: &Path,
        extra: &[(&str, &str)],
    ) -> (EnvSnapshot, RepoRoot, AbsolutePath) {
        let real = scratch.real_path().expect("a real path");
        let at = AbsolutePath::try_from(root.to_str().expect("text")).expect("absolute");
        let env = env(&real.join("home"), extra);
        let repository = RepoRoot::at(&env, &at).expect("the repository opens");
        (env, repository, at)
    }

    fn key(
        scratch: &ScratchDir,
        root: &Path,
        extra: &[(&str, &str)],
    ) -> Result<String, KeyRefusal> {
        let (env, repository, at) = opened(scratch, root, extra);
        migration_key(&env, &repository, &at).map(|key| key.as_str().to_owned())
    }

    /// A linked worktree whose git folder points back to it has the main worktree's key.
    #[test]
    fn a_bound_linked_worktree_has_the_key_of_the_main_worktree() {
        let (scratch, main, wt) =
            world(Some(&|real: &Path| format!("{}/wt/.git\n", real.display())));
        assert_eq!(key(&scratch, &wt, &[]), Ok(dash(&main)));
    }

    /// N1: a pointer whose git folder names another checkout, or none, is not trusted, so a
    /// planted `.git` file cannot choose which key folder is read.
    #[test]
    fn a_pointer_that_is_not_bound_by_the_back_pointer_is_refused() {
        let (scratch, _main, wt) = world(Some(&|real: &Path| {
            format!("{}/elsewhere/.git\n", real.display())
        }));
        assert_eq!(key(&scratch, &wt, &[]), Err(KeyRefusal::NotLinkedBack));
        let (scratch, _main, wt) = world(None);
        assert_eq!(key(&scratch, &wt, &[]), Err(KeyRefusal::NotLinkedBack));
    }

    /// N1: `CLAUDE_CODE_PROJECT_DIR_NAME` that mise or direnv set and that is not the root's key
    /// is refused; the same value without a manager is used, as Claude uses it.
    #[test]
    fn a_key_override_that_a_tool_manager_moved_is_refused() {
        let (scratch, main, _wt) = world(None);
        let moved = [("CLAUDE_CODE_PROJECT_DIR_NAME", "other-key")];
        assert_eq!(key(&scratch, &main, &moved), Ok("other-key".to_owned()));
        let with_mise = [
            ("CLAUDE_CODE_PROJECT_DIR_NAME", "other-key"),
            ("__MISE_DIFF", "x"),
        ];
        assert_eq!(
            key(&scratch, &main, &with_mise),
            Err(KeyRefusal::OverrideMoved)
        );
        let direnv = [
            ("CLAUDE_CODE_PROJECT_DIR_NAME", "other-key"),
            ("DIRENV_DIFF", "x"),
        ];
        assert_eq!(
            key(&scratch, &main, &direnv),
            Err(KeyRefusal::OverrideMoved)
        );
        let same = dash(&main);
        let agreeing = [
            ("CLAUDE_CODE_PROJECT_DIR_NAME", same.as_str()),
            ("__MISE_DIFF", "x"),
        ];
        assert_eq!(key(&scratch, &main, &agreeing), Ok(same.clone()));
    }

    /// An override that is not one path component is refused.
    #[test]
    fn an_override_that_is_not_one_component_is_refused() {
        let (scratch, main, _wt) = world(None);
        let bad = [("CLAUDE_CODE_PROJECT_DIR_NAME", "a/b")];
        assert_eq!(
            key(&scratch, &main, &bad),
            Err(KeyRefusal::Problem(KeyProblem::NotOneComponent))
        );
    }
}
