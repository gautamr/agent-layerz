//! The reader of the spec store (spec §9.6 "Untrusted content", "Read limits"): what it reports for
//! each kind of entry, and that it never follows a link. Every run is in a scratch folder with a
//! fake `HOME`; a folder beside the repository holds what no read may reach.

// The tests sit in a `mod tests` so that `clippy::tests_outside_test_module` holds for this file
// as for every other one.
#[cfg(test)]
mod tests {
    use std::ffi::OsString;

    use alz_core::env::EnvVars;
    use alz_core::path::{AbsolutePath, SafeRelPath};
    use alz_core::spec::{Contents, EntryKind, ListedEntry, Listing, Presence, SpecSource};
    use alz_io::{EnvSnapshot, RepoRoot};
    use alz_test_support::ScratchDir;

    struct World {
        scratch: ScratchDir,
        repository: RepoRoot,
    }

    impl World {
        /// A repository `repo` with a `specs` folder, and `outside` beside it.
        fn new() -> Self {
            let scratch = ScratchDir::new().expect("a scratch directory");
            for folder in ["home", "repo/specs", "outside"] {
                scratch.make_dirs(folder).expect("made");
            }
            let real = scratch.real_path().expect("a real path");
            let env = EnvSnapshot::from_vars(
                std::iter::once((OsString::from("HOME"), real.join("home").into_os_string()))
                    .collect::<EnvVars>(),
            );
            let at = AbsolutePath::try_from(real.join("repo").to_str().expect("text"))
                .expect("absolute");
            let repository = RepoRoot::at(&env, &at).expect("the repository opens");
            Self {
                scratch,
                repository,
            }
        }
    }

    fn safe(path: &str) -> SafeRelPath {
        SafeRelPath::try_from(path).expect("a safe path")
    }

    fn entries(listing: Listing) -> Vec<(String, EntryKind)> {
        match listing {
            Listing::Entries(found) => {
                let mut found: Vec<_> = found
                    .into_iter()
                    .map(|ListedEntry { name, kind }| (name, kind))
                    .collect();
                found.sort_by(|a, b| a.0.cmp(&b.0));
                found
            }
            other @ (Listing::Missing | Listing::NotAFolder(_) | Listing::TooMany) => {
                panic!("not a listing: {other:?}")
            }
        }
    }

    /// A folder lists its files, folders and links by what each is, a link never as what it
    /// points to.
    #[cfg(unix)]
    #[test]
    fn a_listing_tells_a_file_a_folder_and_a_link_apart_and_a_link_is_never_a_folder() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/a.md", "a")
            .expect("written");
        world.scratch.make_dirs("repo/specs/sub").expect("made");
        world
            .scratch
            .make_link("repo/specs/out", "../../outside")
            .expect("linked");
        let mut reader = world.repository.spec_reader();
        assert_eq!(
            entries(reader.list(&safe("specs"), 100).expect("listed")),
            vec![
                ("a.md".to_owned(), EntryKind::File),
                ("out".to_owned(), EntryKind::Link),
                ("sub".to_owned(), EntryKind::Folder),
            ]
        );
    }

    /// Spec §9.6 "Read limits": a folder with more entries than the limit gives none.
    #[test]
    fn a_folder_with_more_entries_than_the_limit_is_reported_and_none_is_returned() {
        let world = World::new();
        for name in ["a", "b", "c"] {
            world
                .scratch
                .write(format!("repo/specs/{name}.md"), name)
                .expect("written");
        }
        let mut reader = world.repository.spec_reader();
        assert!(matches!(
            reader.list(&safe("specs"), 3).expect("listed"),
            Listing::Entries(found) if found.len() == 3
        ));
        assert!(matches!(
            reader.list(&safe("specs"), 2).expect("listed"),
            Listing::TooMany
        ));
    }

    /// A path that is missing, a file or a link is reported as that, and no link is followed to
    /// list what it points to.
    #[cfg(unix)]
    #[test]
    fn listing_something_that_is_no_folder_says_what_it_is() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/a.md", "a")
            .expect("written");
        world.scratch.write("outside/x.md", "x").expect("written");
        world
            .scratch
            .make_link("repo/specs/out", "../../outside")
            .expect("linked");
        let mut reader = world.repository.spec_reader();
        assert!(matches!(
            reader.list(&safe("specs/missing"), 10).expect("listed"),
            Listing::Missing
        ));
        assert!(matches!(
            reader.list(&safe("specs/a.md"), 10).expect("listed"),
            Listing::NotAFolder(EntryKind::File)
        ));
        assert!(matches!(
            reader.list(&safe("specs/out"), 10).expect("listed"),
            Listing::NotAFolder(EntryKind::Link)
        ));
        assert!(matches!(
            reader.list(&safe("specs/out/deeper"), 10).expect("listed"),
            Listing::NotAFolder(EntryKind::Link)
        ));
    }

    /// Spec §9.6 "Read limits": a regular file is read whole as text; one byte over 1 MiB is
    /// refused, and so is a file that is not UTF-8.
    #[test]
    fn a_file_is_read_as_text_up_to_one_mebibyte_and_refused_beyond_or_when_not_text() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/ok.md", "# Title\n")
            .expect("written");
        world
            .scratch
            .write("repo/specs/limit.md", "x".repeat(1_048_576))
            .expect("written");
        world
            .scratch
            .write("repo/specs/big.md", "x".repeat(1_048_577))
            .expect("written");
        world
            .scratch
            .write("repo/specs/binary.md", [0xff_u8, 0xfe, 0x41])
            .expect("written");
        let mut reader = world.repository.spec_reader();
        assert_eq!(
            reader.read(&safe("specs/ok.md")).expect("read"),
            Contents::Text("# Title\n".to_owned())
        );
        assert!(matches!(
            reader.read(&safe("specs/limit.md")).expect("read"),
            Contents::Text(text) if text.len() == 1_048_576
        ));
        assert_eq!(
            reader.read(&safe("specs/big.md")).expect("read"),
            Contents::TooLarge
        );
        assert_eq!(
            reader.read(&safe("specs/binary.md")).expect("read"),
            Contents::NotUtf8
        );
        assert_eq!(
            reader.read(&safe("specs/gone.md")).expect("read"),
            Contents::Missing
        );
        assert_eq!(
            reader
                .read(&safe("specs/missing-folder/a.md"))
                .expect("read"),
            Contents::Missing
        );
    }

    /// Spec §9.6 "Untrusted content": a link is reported and never followed, whether it is the
    /// file, a folder above it or the `specs` folder, so the file it points to is not read.
    #[cfg(unix)]
    #[test]
    fn a_link_is_never_followed_when_a_file_is_read() {
        let world = World::new();
        world
            .scratch
            .write("outside/secret.md", "outside\n")
            .expect("written");
        world
            .scratch
            .make_link("repo/specs/file.md", "../../outside/secret.md")
            .expect("linked");
        world
            .scratch
            .make_link("repo/specs/dir", "../../outside")
            .expect("linked");
        let mut reader = world.repository.spec_reader();
        assert_eq!(
            reader.read(&safe("specs/file.md")).expect("read"),
            Contents::Link
        );
        assert_eq!(
            reader.read(&safe("specs/dir/secret.md")).expect("read"),
            Contents::Link
        );
    }

    /// A folder read as a file, and a pipe, are not regular files and are not read; a pipe does
    /// not hold the run.
    #[cfg(unix)]
    #[test]
    fn a_folder_or_a_pipe_is_not_a_regular_file_and_does_not_block() {
        let world = World::new();
        world.scratch.make_dirs("repo/specs/sub").expect("made");
        world.scratch.make_fifo("repo/specs/pipe.md").expect("made");
        let mut reader = world.repository.spec_reader();
        assert_eq!(
            reader.read(&safe("specs/sub")).expect("read"),
            Contents::NotRegular
        );
        assert_eq!(
            reader.read(&safe("specs/pipe.md")).expect("read"),
            Contents::NotRegular
        );
    }

    /// `look` finds a regular file or a folder and nothing else: a missing path, and a path that
    /// goes through or ends in a link, are absent.
    #[cfg(unix)]
    #[test]
    fn looking_finds_a_file_or_a_folder_and_not_a_link_or_what_lies_behind_one() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/a.md", "a")
            .expect("written");
        world.scratch.write("outside/x.md", "x").expect("written");
        world
            .scratch
            .make_link("repo/specs/out", "../../outside")
            .expect("linked");
        let mut reader = world.repository.spec_reader();
        for (path, expected) in [
            ("specs/a.md", Presence::Present),
            ("specs", Presence::Present),
            ("specs/missing.md", Presence::Absent),
            ("specs/out", Presence::Absent),
            ("specs/out/x.md", Presence::Absent),
        ] {
            assert_eq!(
                reader.look(&safe(path)).expect("looked"),
                expected,
                "{path}"
            );
        }
    }

    /// A path that could leave the repository cannot be built, so the reader cannot be asked for
    /// one: the port takes a safe relative path, which has no `..`, `.`, empty or `.git` segment.
    #[test]
    fn a_path_with_a_dot_dot_segment_cannot_be_asked_for_so_the_reader_cannot_leave_the_root() {
        for text in [
            "..",
            "specs/../../outside",
            "../outside/x.md",
            "specs/./a.md",
            "specs//a.md",
            "/etc/passwd",
            ".git/config",
        ] {
            assert!(SafeRelPath::try_from(text).is_err(), "{text}");
        }
    }

    /// Spec §9.6 "Links": a name over 255 bytes names nothing, so `look` says absent instead of
    /// failing with ENAMETOOLONG, which would end the run and lose every other finding.
    #[test]
    fn looking_for_a_name_longer_than_the_file_system_allows_finds_nothing_and_does_not_fail() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/a.md", "a")
            .expect("written");
        let mut reader = world.repository.spec_reader();
        let long = "a".repeat(300);
        for path in [
            format!("specs/{long}"),
            format!("specs/{long}/b.md"),
            format!("{long}/b.md"),
        ] {
            assert_eq!(
                reader.look(&safe(&path)).expect("looked"),
                Presence::Absent,
                "{path:.20}"
            );
        }
    }

    /// The reader writes nothing: the scratch tree is the same after every call.
    #[test]
    fn reading_leaves_the_tree_as_it_was() {
        let world = World::new();
        world
            .scratch
            .write("repo/specs/a.md", "a")
            .expect("written");
        let before = alz_test_support::read_tree(world.scratch.path()).expect("read");
        let mut reader = world.repository.spec_reader();
        reader.list(&safe("specs"), 10).expect("listed");
        reader.read(&safe("specs/a.md")).expect("read");
        reader.look(&safe("specs/a.md")).expect("looked");
        assert_eq!(
            alz_test_support::read_tree(world.scratch.path()).expect("read"),
            before
        );
    }
}
