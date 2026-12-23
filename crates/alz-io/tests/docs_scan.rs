//! What the documentation check reads and how (spec §9.5 "What the check reads", "Read limits",
//! TASK-180.3): folder by folder through the repository-root capability, no link followed, at most
//! 1 MiB of a doc and 16 bytes of any other file, and nothing written.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use alz_core::account::AccountFolders;
    use alz_core::docs_check::{Contents, DocText, Entry, Origin, Scope, What};
    use alz_core::path::AbsolutePath;
    use alz_core::stack::Manifest;
    use alz_core::yaml::{YamlText, parse};
    use alz_io::RepoRoot;
    #[cfg(unix)]
    use alz_test_support::running_as_root;
    use alz_test_support::{ScratchDir, read_tree};

    struct Place {
        _scratch: ScratchDir,
        base: PathBuf,
    }

    impl Place {
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            let base = fs::canonicalize(scratch.path()).expect("a real path");
            for name in ["repo", "outside", "home"] {
                fs::create_dir(base.join(name)).expect("made");
            }
            Self {
                _scratch: scratch,
                base,
            }
        }

        fn repo(&self, name: &str) -> PathBuf {
            self.base.join("repo").join(name)
        }

        fn write(&self, name: &str, bytes: impl AsRef<[u8]>) {
            let path = self.repo(name);
            fs::create_dir_all(path.parent().expect("a parent")).expect("made");
            fs::write(path, bytes).expect("written");
        }

        fn scan(&self, docs: &str) -> Vec<Entry> {
            self.scan_locked(docs, &[])
        }

        fn scan_locked(&self, docs: &str, locked: &[&str]) -> Vec<Entry> {
            let document = format!("stack:\n  - source: path:./.layer\ndocs:\n{docs}");
            let text = YamlText::from_bytes(document.as_bytes()).expect("text");
            let manifest = Manifest::from_yaml(&parse(&text).expect("YAML")).expect("valid");
            let locked: Vec<_> = locked
                .iter()
                .map(|path| alz_core::path::SafeRelPath::try_from(*path).expect("safe"))
                .collect();
            let scope = Scope::of(manifest.docs().expect("docs"), &locked);
            let absolute = |path: PathBuf| {
                AbsolutePath::try_from(path.to_str().expect("text")).expect("absolute")
            };
            let folders = AccountFolders::from_env(&absolute(self.base.join("home")), None, None);
            let root = RepoRoot::open(&absolute(self.base.join("repo")), &folders).expect("opens");
            let mut entries = root
                .scan_docs(&scope, Vec::new(), |mut found, entry| {
                    found.push(entry);
                    found
                })
                .expect("the scan runs");
            entries.sort_by(|a, b| a.path().cmp(b.path()));
            entries
        }
    }

    const REPO: &str = "  role: repo\n";

    fn find<'a>(entries: &'a [Entry], path: &str) -> &'a Entry {
        entries
            .iter()
            .find(|entry| entry.path() == path)
            .unwrap_or_else(|| panic!("no entry {path} in {:?}", paths(entries)))
    }

    fn paths(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(Entry::path).collect()
    }

    fn text_of(entry: &Entry) -> Option<&str> {
        match entry.what() {
            What::File(Contents::Doc(DocText::Text(text))) => Some(text),
            What::Folder
            | What::Link
            | What::Other
            | What::Unreadable
            | What::File(Contents::NotRead | Contents::Head(_) | Contents::Doc(_)) => None,
        }
    }

    #[test]
    fn the_root_entries_and_every_entry_of_a_doc_folder_at_any_depth_are_found() {
        let place = Place::new();
        place.write("README.md", "# Hi\n");
        place.write("LICENSE", "MIT");
        place.write("docs/a.md", "A");
        place.write("docs/deep/er/b.MD", "B");
        place.write("other/c.md", "C");
        let entries = place.scan(REPO);
        assert_eq!(
            paths(&entries),
            vec![
                "LICENSE",
                "README.md",
                "docs",
                "docs/a.md",
                "docs/deep",
                "docs/deep/er",
                "docs/deep/er/b.MD",
                "other"
            ]
        );
        assert_eq!(find(&entries, "README.md").origin(), Origin::Root);
        assert_eq!(
            find(&entries, "docs/deep/er/b.MD").origin(),
            Origin::DocFolder
        );
        assert_eq!(text_of(find(&entries, "docs/deep/er/b.MD")), Some("B"));
    }

    #[test]
    fn a_listed_folder_that_does_not_exist_is_no_entry_and_a_file_of_that_name_is_not_entered() {
        let place = Place::new();
        place.write("notes", "a file");
        let entries = place.scan(&format!("{REPO}  folders: [docs, notes, missing/deeper]\n"));
        assert_eq!(paths(&entries), vec!["notes"]);
    }

    #[test]
    fn a_folder_listed_twice_or_inside_another_listed_folder_is_read_once() {
        let place = Place::new();
        place.write("docs/api/x.md", "X");
        let entries = place.scan(&format!("{REPO}  folders: [docs/api, docs, docs/api]\n"));
        assert_eq!(paths(&entries), vec!["docs", "docs/api", "docs/api/x.md"]);
    }

    // Unix only: symbolic links, FIFOs and modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_link_is_an_entry_of_its_own_and_is_never_followed_out_of_the_repository() {
        let place = Place::new();
        fs::create_dir(place.base.join("outside/secret")).expect("made");
        fs::write(place.base.join("outside/secret/leak.md"), "task-1").expect("written");
        fs::write(place.base.join("outside/file.md"), "task-1").expect("written");
        place.write("docs/real.md", "R");
        std::os::unix::fs::symlink(place.base.join("outside/secret"), place.repo("docs/out"))
            .expect("linked");
        std::os::unix::fs::symlink(place.base.join("outside/file.md"), place.repo("docs/f.md"))
            .expect("linked");
        std::os::unix::fs::symlink("../outside", place.repo("AGENTS.md")).expect("linked");
        let entries = place.scan(REPO);
        assert_eq!(find(&entries, "docs/out").what(), &What::Link);
        assert_eq!(find(&entries, "docs/f.md").what(), &What::Link);
        assert_eq!(find(&entries, "AGENTS.md").what(), &What::Link);
        assert!(entries.iter().all(|entry| !entry.path().contains("leak")));
        assert_eq!(text_of(find(&entries, "docs/real.md")), Some("R"));
    }

    // Unix only: symbolic links, FIFOs and modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_doc_folder_that_is_a_link_or_lies_under_one_is_reported_and_not_entered() {
        let place = Place::new();
        fs::create_dir(place.base.join("outside/real")).expect("made");
        fs::write(place.base.join("outside/real/x.md"), "x").expect("written");
        std::os::unix::fs::symlink(place.base.join("outside/real"), place.repo("docs"))
            .expect("linked");
        fs::create_dir(place.repo("plain")).expect("made");
        std::os::unix::fs::symlink(place.base.join("outside/real"), place.repo("plain/guides"))
            .expect("linked");
        let entries = place.scan(&format!("{REPO}  folders: [docs, plain/guides]\n"));
        // A link at the root is listed with the root and reached again as a doc folder; the check
        // keeps one finding for both.
        let mut listed = paths(&entries);
        listed.dedup();
        assert_eq!(listed, vec!["docs", "plain", "plain/guides"]);
        assert_eq!(find(&entries, "docs").what(), &What::Link);
        assert_eq!(find(&entries, "plain/guides").what(), &What::Link);
    }

    // Unix only: symbolic links, FIFOs and modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_dangling_link_is_a_link_too() {
        let place = Place::new();
        fs::create_dir(place.repo("docs")).expect("made");
        std::os::unix::fs::symlink("nowhere", place.repo("docs/x.md")).expect("linked");
        assert_eq!(find(&place.scan(REPO), "docs/x.md").what(), &What::Link);
    }

    #[test]
    fn a_doc_of_exactly_1_mib_is_read_and_one_byte_more_is_too_large() {
        let place = Place::new();
        place.write("docs/at.md", vec![b'a'; 1_048_576]);
        place.write("docs/past.md", vec![b'a'; 1_048_577]);
        let entries = place.scan(REPO);
        assert_eq!(
            text_of(find(&entries, "docs/at.md")).map(str::len),
            Some(1_048_576)
        );
        assert_eq!(
            find(&entries, "docs/past.md").what(),
            &What::File(Contents::Doc(DocText::TooLarge))
        );
    }

    #[test]
    fn a_doc_that_is_not_utf8_is_reported_as_such_and_a_byte_order_mark_is_kept_as_text() {
        let place = Place::new();
        place.write("docs/bad.md", [b'a', 0xFF, 0xFE, b'b']);
        place.write("docs/bom.md", "\u{feff}---\n---\n");
        let entries = place.scan(REPO);
        assert_eq!(
            find(&entries, "docs/bad.md").what(),
            &What::File(Contents::Doc(DocText::NotUtf8))
        );
        assert_eq!(
            text_of(find(&entries, "docs/bom.md")),
            Some("\u{feff}---\n---\n")
        );
    }

    #[test]
    fn only_the_first_16_bytes_of_a_file_that_is_not_a_doc_are_read() {
        let place = Place::new();
        let mut big = b"%PDF-1.7".to_vec();
        big.extend(vec![b'x'; 5_000_000]);
        place.write("docs/notes.dat", &big);
        place.write("docs/tiny", "ab");
        let entries = place.scan(REPO);
        assert_eq!(
            find(&entries, "docs/notes.dat").what(),
            &What::File(Contents::Head(big.iter().take(16).copied().collect()))
        );
        assert_eq!(
            find(&entries, "docs/tiny").what(),
            &What::File(Contents::Head(b"ab".to_vec()))
        );
    }

    #[test]
    fn a_file_whose_name_already_says_raw_source_is_not_opened() {
        let place = Place::new();
        place.write("docs/kickoff.pdf", "%PDF-");
        assert_eq!(
            find(&place.scan(REPO), "docs/kickoff.pdf").what(),
            &What::File(Contents::NotRead)
        );
    }

    // Unix only: symbolic links, FIFOs and modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_fifo_is_no_regular_file_and_does_not_block_the_scan() {
        let place = Place::new();
        fs::create_dir(place.repo("docs")).expect("made");
        make_fifo(&place.repo("docs/pipe.md"));
        make_fifo(&place.repo("docs/pipe"));
        let entries = place.scan(REPO);
        assert_eq!(find(&entries, "docs/pipe.md").what(), &What::Other);
        assert_eq!(find(&entries, "docs/pipe").what(), &What::Other);
    }

    #[cfg(unix)]
    fn make_fifo(path: &std::path::Path) {
        let status = std::process::Command::new("mkfifo")
            .arg("--")
            .arg(path)
            .status()
            .expect("mkfifo runs");
        assert!(status.success());
    }

    #[test]
    fn git_a_path_the_lock_lists_and_an_ignored_folder_are_not_entered_or_read() {
        let place = Place::new();
        place.write(".git/HEAD", "ref");
        place.write("docs/gen/inner/x.md", "X");
        place.write("docs/keep.md", "K");
        place.write("docs/locked.md", "L");
        let entries = place.scan_locked(
            &format!("{REPO}  ignore: [\"docs/gen\"]\n  folders: [docs]\n"),
            &["docs/locked.md"],
        );
        assert_eq!(
            paths(&entries),
            vec![".git", "docs", "docs/gen", "docs/keep.md", "docs/locked.md"]
        );
        assert_eq!(
            find(&entries, "docs/locked.md").what(),
            &What::File(Contents::NotRead)
        );
        assert_eq!(text_of(find(&entries, "docs/keep.md")), Some("K"));
    }

    // Unix only: symbolic links, FIFOs and modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_file_or_folder_the_system_will_not_open_is_an_unreadable_entry_and_the_scan_goes_on() {
        use std::os::unix::fs::PermissionsExt;
        if running_as_root() {
            return;
        }
        let place = Place::new();
        place.write("docs/locked.md", "L");
        place.write("docs/closed/inner.md", "I");
        place.write("docs/ok.md", "O");
        fs::set_permissions(
            place.repo("docs/locked.md"),
            fs::Permissions::from_mode(0o000),
        )
        .expect("mode");
        fs::set_permissions(place.repo("docs/closed"), fs::Permissions::from_mode(0o000))
            .expect("mode");
        let entries = place.scan(REPO);
        fs::set_permissions(place.repo("docs/closed"), fs::Permissions::from_mode(0o755))
            .expect("mode");
        assert_eq!(find(&entries, "docs/locked.md").what(), &What::Unreadable);
        assert_eq!(text_of(find(&entries, "docs/ok.md")), Some("O"));
        assert!(
            entries
                .iter()
                .any(|entry| entry.path() == "docs/closed" && entry.what() == &What::Unreadable)
        );
    }

    #[test]
    fn a_scan_writes_nothing_and_a_hub_reads_nothing() {
        let place = Place::new();
        place.write("docs/a.md", "A");
        place.write("docs/b.pdf", "%PDF-");
        let before = read_tree(&place.base.join("repo")).expect("a tree");
        let _ = place.scan(REPO);
        let hub = place.scan("  role: hub\n");
        let after = read_tree(&place.base.join("repo")).expect("a tree");
        assert_eq!(before, after);
        assert_eq!(hub, Vec::<Entry>::new());
    }

    // Linux only: macOS refuses a name that is not valid UTF-8.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_that_is_not_unicode_is_shown_with_replacement_characters_and_still_read() {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;
        let place = Place::new();
        fs::create_dir(place.repo("docs")).expect("made");
        let name = OsString::from_vec(vec![b'x', 0xFF, b'.', b'm', b'd']);
        fs::write(place.repo("docs").join(name), "task-1").expect("written");
        let entries = place.scan(REPO);
        let entry = find(&entries, "docs/x\u{fffd}.md");
        assert_eq!(text_of(entry), Some("task-1"));
    }

    // Unix only: modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_doc_folder_in_the_root_that_cannot_be_opened_is_reported_and_so_is_one_below_it() {
        use std::os::unix::fs::PermissionsExt;
        if running_as_root() {
            return;
        }
        let place = Place::new();
        place.write("docs/api/a.md", "A");
        fs::set_permissions(place.repo("docs"), fs::Permissions::from_mode(0o000)).expect("mode");
        let unreadable = |entries: &[Entry]| {
            entries
                .iter()
                .any(|entry| entry.path() == "docs" && entry.what() == &What::Unreadable)
        };
        let root_level = place.scan(REPO);
        let below = place.scan(&format!("{REPO}  folders: [docs/api]\n"));
        fs::set_permissions(place.repo("docs"), fs::Permissions::from_mode(0o755)).expect("mode");
        assert!(unreadable(&root_level), "{:?}", paths(&root_level));
        assert!(unreadable(&below), "{:?}", paths(&below));
    }

    /// The walk keeps no folder open while it waits to list a sibling, so a tree far deeper than
    /// the open-file limit of a small system (256 on macOS) is read to its bottom.
    #[test]
    fn a_tree_of_300_levels_with_a_sibling_folder_at_each_is_read_to_the_bottom() {
        let place = Place::new();
        let levels = 300;
        let down = |count: usize| "d/".repeat(count);
        (0..levels).for_each(|level| {
            fs::create_dir_all(place.repo(&format!("docs/{}e", down(level)))).expect("made");
        });
        place.write(&format!("docs/{}bottom.md", down(levels)), "B");
        let entries = place.scan(REPO);
        let bottom = format!("docs/{}bottom.md", down(levels));
        assert_eq!(text_of(find(&entries, &bottom)), Some("B"));
        assert!(
            entries
                .iter()
                .all(|entry| entry.what() != &What::Unreadable)
        );
        assert_eq!(
            entries
                .iter()
                .filter(|entry| entry.path().ends_with("/e"))
                .count(),
            levels
        );
    }

    // Unix only: modes (decision-46).
    #[cfg(unix)]
    #[test]
    fn a_root_dot_file_that_is_no_doc_is_never_opened() {
        use std::os::unix::fs::PermissionsExt;
        if running_as_root() {
            return;
        }
        let place = Place::new();
        place.write(".env", "TOKEN=1");
        place.write("docs/.env", "TOKEN=2");
        fs::set_permissions(place.repo(".env"), fs::Permissions::from_mode(0o000)).expect("mode");
        let entries = place.scan(REPO);
        fs::set_permissions(place.repo(".env"), fs::Permissions::from_mode(0o600)).expect("mode");
        assert_eq!(
            find(&entries, ".env").what(),
            &What::File(Contents::NotRead)
        );
        assert_eq!(
            find(&entries, "docs/.env").what(),
            &What::File(Contents::Head(b"TOKEN=2".to_vec()))
        );
    }

    /// A deep chain with thousands of sibling folders at the bottom: each sibling opens relative to
    /// the folder above it that the walk keeps open, and the walk remembers a node for each, not
    /// the whole path of each.
    #[test]
    fn thousands_of_sibling_folders_at_depth_250_are_all_listed() {
        let place = Place::new();
        let chain = "d/".repeat(250);
        let siblings = 3_000;
        (0..siblings).for_each(|number| {
            fs::create_dir_all(place.repo(&format!("docs/{chain}s{number:04}"))).expect("made");
        });
        place.write(&format!("docs/{chain}s0007/inner.md"), "I");
        place.write(&format!("docs/{chain}s2999/inner.md"), "J");
        let entries = place.scan(REPO);
        assert!(
            entries
                .iter()
                .all(|entry| entry.what() != &What::Unreadable)
        );
        let folders = entries
            .iter()
            .filter(|entry| entry.what() == &What::Folder && entry.path().contains("/s"))
            .count();
        assert_eq!(folders, siblings);
        assert_eq!(
            text_of(find(&entries, &format!("docs/{chain}s0007/inner.md"))),
            Some("I")
        );
        assert_eq!(
            text_of(find(&entries, &format!("docs/{chain}s2999/inner.md"))),
            Some("J")
        );
    }

    /// A folder of `docs.folders` that the folder above it lists too is listed once.
    #[test]
    fn a_folder_listed_by_the_manifest_and_found_below_another_is_listed_once() {
        let place = Place::new();
        place.write("docs/api/a.md", "A");
        place.write("docs/api/deeper/b.md", "B");
        let entries = place.scan(&format!("{REPO}  folders: [docs, docs/api]\n"));
        let count = |path: &str| entries.iter().filter(|entry| entry.path() == path).count();
        assert_eq!(count("docs/api/a.md"), 1);
        assert_eq!(count("docs/api/deeper/b.md"), 1);
        assert_eq!(count("docs/api"), 1);
    }
}
