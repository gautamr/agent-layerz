//! Spec §7.13 "Environment" and §6 "The layer cache on Windows": which text is an absolute path,
//! on Unix and on Windows (decision-53, TASK-175.6).

use proptest::prelude::{Just, Strategy, any, prop_assert, prop_assert_eq, prop_oneof, proptest};

use super::{AbsolutePath, AbsolutePathError, PathStyle};

const NOT_UNIX: AbsolutePathError = AbsolutePathError {
    style: PathStyle::Unix,
};
const NOT_WINDOWS: AbsolutePathError = AbsolutePathError {
    style: PathStyle::Windows,
};

fn unix(text: &str) -> Result<AbsolutePath, AbsolutePathError> {
    AbsolutePath::parse(text, PathStyle::Unix)
}

fn windows(text: &str) -> Result<AbsolutePath, AbsolutePathError> {
    AbsolutePath::parse(text, PathStyle::Windows)
}

#[test]
fn a_path_is_absolute_when_it_starts_with_a_slash_and_holds_no_nul() {
    for good in ["/", "/a", "/a/../b", "//a", "/a b/é"] {
        assert_eq!(
            AbsolutePath::try_from(good).expect("absolute").as_str(),
            good
        );
    }
    for bad in ["", "a", "./a", "~/a", " /a", "/a\0b", "\\a"] {
        assert_eq!(
            AbsolutePath::try_from(bad),
            Err(NOT_UNIX),
            "{bad:?}"
        );
    }
}

#[test]
fn absolute_paths_sort_in_name_order() {
    let path = |text| AbsolutePath::try_from(text).expect("absolute");
    assert!(path("/a-b") < path("/a/b"));
    assert!(path("/a") < path("/a/b"));
    assert!(path("/z") < path("/\u{e9}"));
}

#[test]
fn a_windows_path_is_a_drive_with_a_root_or_a_unc_path() {
    for good in [
        r"C:\",
        r"C:\Users\p",
        r"c:/Users/p",
        r"Z:\a b\é",
        r"\\server\share",
        r"\\server\share\dir",
        r"C:\a\..\b",
    ] {
        assert_eq!(windows(good).expect("absolute").as_str(), good, "{good:?}");
    }
}

#[test]
fn windows_strips_the_verbatim_prefix() {
    for (text, plain) in [
        (r"\\?\C:\Users\p", r"C:\Users\p"),
        (r"\\?\UNC\server\share\x", r"\\server\share\x"),
        (r"\\?\unc\server\share", r"\\server\share"),
    ] {
        assert_eq!(windows(text).expect("absolute").as_str(), plain, "{text:?}");
    }
}

#[test]
fn windows_writes_the_separators_of_a_unc_volume_as_backslashes() {
    for text in [
        "//fileserver/users",
        r"\\fileserver\users",
        r"\\fileserver/users",
        r"//fileserver\users",
        r"\\?\UNC\fileserver\users",
    ] {
        let path = windows(text).expect("absolute");
        assert_eq!(path.as_str(), r"\\fileserver\users", "{text:?}");
        assert_eq!(path.volume(), Some(r"\\fileserver\users"), "{text:?}");
    }
    // What follows the share is kept as written.
    assert_eq!(
        windows("//fileserver/users/a/b").expect("absolute").as_str(),
        r"\\fileserver\users/a/b"
    );
}

#[test]
fn windows_refuses_what_is_not_absolute() {
    for bad in [
        "",
        "a",
        r"a\b",
        r"C:x",
        r"C:",
        r"C:x\y",
        r"\x",
        r"\",
        "/x",
        "~/a",
        r".\a",
        r"1:\a",
        r"\\",
        r"\\server",
        r"\\server\",
        r"\\\share",
        r"\\.\C:\x",
        r"\\?\",
        r"\\?\C:",
        r"\\?\C:x",
        r"\\?\UNC\server",
        r"\\?\UNC\",
        r"\\?\UNC\\share",
        r"\\?\Volume{1234}\x",
        r"\\?\\\?\C:\x",
        r"\\?\C:\a/b",
        "C:\\a\0b",
    ] {
        assert_eq!(windows(bad), Err(NOT_WINDOWS), "{bad:?}");
    }
}

#[test]
fn a_unix_style_path_is_not_absolute_on_windows_and_the_reverse() {
    assert_eq!(windows("/a"), Err(NOT_WINDOWS));
    assert_eq!(unix(r"C:\a"), Err(NOT_UNIX));
    assert_eq!(unix(r"\\server\share"), Err(NOT_UNIX));
}

#[test]
fn a_windows_path_has_a_volume_and_names_after_it() {
    let path = windows(r"C:\Users/p\\x\").expect("absolute");
    assert_eq!(path.volume(), Some("C:"));
    assert_eq!(path.components().collect::<Vec<_>>(), ["Users", "p", "x"]);
    let share = windows(r"\\server\share\a\..\b").expect("absolute");
    assert_eq!(share.volume(), Some(r"\\server\share"));
    assert_eq!(share.components().collect::<Vec<_>>(), ["a", "..", "b"]);
    assert_eq!(
        windows(r"\\server\share")
            .expect("absolute")
            .components()
            .count(),
        0
    );
    let verbatim = windows(r"\\?\UNC\server\share\x").expect("absolute");
    assert_eq!(verbatim.volume(), Some(r"\\server\share"));
    let unix = unix("/a//b/").expect("absolute");
    assert_eq!(unix.volume(), None);
    assert_eq!(unix.components().collect::<Vec<_>>(), ["a", "b"]);
}

#[test]
fn the_error_says_what_each_style_requires() {
    assert!(NOT_UNIX.to_string().contains("start with '/'"));
    let windows_text = NOT_WINDOWS.to_string();
    assert!(
        windows_text.contains("drive") && windows_text.contains("UNC"),
        "{windows_text}"
    );
    assert!(!windows_text.contains("start with '/'"));
    assert_eq!(windows("C:x"), Err(NOT_WINDOWS));
}

#[test]
fn a_root_has_the_volume_and_style_of_its_path_and_names_go_below_it() {
    let unix_path = unix("/a/b").expect("absolute");
    assert_eq!(unix_path.root_of().as_str(), "/");
    assert_eq!(unix_path.root_of().below(["a", "b"]).as_str(), "/a/b");
    assert_eq!(unix_path.root_of().below([]).as_str(), "/");
    let drive = windows(r"c:\Users\p").expect("absolute");
    assert_eq!(drive.root_of().as_str(), r"c:\");
    assert_eq!(
        drive.root_of().below(["Users", "p"]).as_str(),
        r"c:\Users\p"
    );
    assert_eq!(drive.root_of().below([]).style(), PathStyle::Windows);
    let share = windows("//server/share/x").expect("absolute");
    assert_eq!(share.root_of().as_str(), r"\\server\share\");
    assert_eq!(share.root_of().below(["x"]).as_str(), r"\\server\share\x");
}

/// Arbitrary short text over the characters that matter, and text built from the Windows forms,
/// so that both accepted and refused paths are common.
fn any_windows_text() -> impl Strategy<Value = String> {
    let raw = "[A-Za-z:\\\\/?.NUC0 \u{e9}]{0,14}";
    let built = (
        prop_oneof![
            Just(""),
            Just(r"\\?\"),
            Just(r"\\?\UNC\"),
            Just(r"\\"),
            Just("//")
        ],
        prop_oneof![
            Just("C:"),
            Just("d:\\"),
            Just("server\\share"),
            Just("s/h"),
            Just("x")
        ],
        "[a-z./\\\\]{0,6}",
    )
        .prop_map(|(prefix, head, tail)| format!("{prefix}{head}{tail}"));
    prop_oneof![raw, built]
}

proptest! {
    /// Parse then display then parse gives the path back, and an accepted text is stripped once:
    /// the stored text never carries the `\\?\` prefix, so stripping again changes nothing.
    #[test]
    fn a_windows_path_prints_back_as_it_was_read(text in any_windows_text()) {
        if let Ok(path) = windows(&text) {
            prop_assert!(!path.as_str().starts_with(r"\\?\"));
            prop_assert_eq!(windows(&path.to_string()), Ok(path));
        }
    }

    #[test]
    fn a_verbatim_prefix_changes_nothing_else(
        drive in "[A-Za-z]",
        tail in r"[a-z0-9 \\]{0,8}",
    ) {
        let plain = format!(r"{drive}:\{tail}");
        let verbatim = format!(r"\\?\{plain}");
        prop_assert_eq!(windows(&plain), windows(&verbatim));
    }

    #[test]
    fn a_windows_path_is_never_relative_or_drive_relative(
        drive in "[A-Za-z]",
        name in "[a-z0-9.]{1,6}",
        rest in "[a-z0-9/.]{0,6}",
    ) {
        prop_assert_eq!(windows(&format!("{drive}:{name}{rest}")), Err(NOT_WINDOWS));
        prop_assert_eq!(windows(&format!(r"\{name}{rest}")), Err(NOT_WINDOWS));
        prop_assert_eq!(windows(&format!("{name}{rest}")), Err(NOT_WINDOWS));
    }

    #[test]
    fn a_windows_path_has_a_volume_that_starts_its_text(text in any_windows_text()) {
        if let Ok(path) = windows(&text) {
            let volume = path.volume().expect("a Windows path has a volume");
            prop_assert!(path.as_str().starts_with(volume));
            prop_assert!(!volume.is_empty());
        }
    }

    /// Unix reads text as it always did: it starts with `/` and holds no NUL, it is kept as
    /// written, and its names are the non-empty parts between slashes.
    #[test]
    fn a_unix_path_is_read_as_before(text in any::<String>()) {
        let before = text.starts_with('/') && !text.contains('\0');
        prop_assert_eq!(unix(&text).is_ok(), before);
        prop_assert_eq!(AbsolutePath::try_from(text.as_str()), unix(&text));
        if let Ok(path) = unix(&text) {
            prop_assert_eq!(path.as_str(), text.as_str());
            prop_assert_eq!(
                path.components().collect::<Vec<_>>(),
                text.split('/').filter(|part| !part.is_empty()).collect::<Vec<_>>()
            );
            prop_assert_eq!(path.volume(), None);
        }
    }
}
