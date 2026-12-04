//! Spec §9.1 "touches an account folder" on Windows paths (decision-53, TASK-175.6), and the
//! Unix comparison as it was before them.

use proptest::prelude::{prop_assert_eq, proptest};
use unicode_normalization::UnicodeNormalization;

use super::{AccountFolders, Relation, lies_within, names_account_folder_in};
use crate::path::{AbsolutePath, PathStyle};

fn unix(text: &str) -> AbsolutePath {
    AbsolutePath::try_from(text).expect("absolute")
}

fn windows(text: &str) -> AbsolutePath {
    AbsolutePath::parse(text, PathStyle::Windows).expect("absolute")
}

fn folders() -> AccountFolders {
    AccountFolders::from_env(
        &windows(r"C:\Users\u"),
        Some(&windows(r"D:\work\claude-cfg")),
        Some(&windows(r"\\server\share\codex-cfg")),
    )
}

#[test]
fn on_windows_names_that_differ_only_in_case_touch() {
    for variant in [
        r"C:\Users\u\.claude",
        r"C:\Users\u\.CLAUDE-Work",
        r"c:\users\U\.Codex\auth.json",
        "C:/Users/u/.claude-x/y",
        r"\\?\C:\USERS\u\.Claude.json",
    ] {
        assert_eq!(
            folders().relation(&windows(variant)),
            Some(Relation::AccountFolder),
            "{variant}"
        );
    }
}

#[test]
fn on_windows_dots_and_spaces_at_the_end_of_a_name_do_not_hide_an_account_folder() {
    for variant in [
        r"C:\Users\u\.claude.",
        r"C:\Users\u\.claude-work. ",
        r"C:\Users\u.\.codex",
    ] {
        assert_eq!(
            folders().relation(&windows(variant)),
            Some(Relation::AccountFolder),
            "{variant}"
        );
    }
    assert!(names_account_folder_in(PathStyle::Windows, ".CLAUDE. "));
    assert!(!names_account_folder_in(PathStyle::Unix, ".claude."));
}

#[test]
fn on_windows_the_volume_is_part_of_the_comparison() {
    let folders = folders();
    assert_eq!(
        folders.relation(&windows(r"D:\work\Claude-CFG\a")),
        Some(Relation::Configured)
    );
    assert_eq!(
        folders.relation(&windows(r"\\SERVER\Share\codex-cfg\x")),
        Some(Relation::Configured)
    );
    assert_eq!(
        folders.relation(&windows(r"C:\Users")),
        Some(Relation::Home)
    );
    assert_eq!(
        folders.relation(&windows(r"D:\work")),
        Some(Relation::Holds)
    );
    // The same names on another drive or share are another folder.
    for other in [
        r"E:\Users\u\.claude",
        r"E:\work\claude-cfg",
        r"\\server\other\codex-cfg",
        r"C:\work\claude-cfg",
        r"D:\other",
    ] {
        assert_eq!(folders.relation(&windows(other)), None, "{other}");
    }
}

#[test]
fn on_windows_dot_dot_stops_at_the_root_of_the_volume() {
    assert_eq!(
        folders().relation(&windows(r"C:\..\..\Users\u\.claude")),
        Some(Relation::AccountFolder)
    );
    assert!(lies_within(&windows(r"c:\a\B"), &windows(r"C:\A")));
    assert!(!lies_within(&windows(r"D:\a\b"), &windows(r"C:\a")));
}

#[test]
fn on_unix_names_that_differ_only_in_case_touch_as_before() {
    // decision-37: the Unix comparison ignores case on every platform, because APFS does.
    assert!(lies_within(
        &unix("/Users/U/.CLAUDE"),
        &unix("/users/u/.claude")
    ));
    // A trailing dot is part of a Unix name.
    assert!(!lies_within(
        &unix("/Users/u/.claude."),
        &unix("/Users/u/.claude")
    ));
}

#[test]
fn a_comparison_between_the_two_styles_fails_closed() {
    let on_windows = folders();
    let on_unix = AccountFolders::from_env(&unix("/Users/u"), Some(&unix("/work/cfg")), None);
    // A Unix path has no volume, so it never lies below a Windows folder: the old answer was
    // "does not touch" for a path nobody can place. Now it counts as inside an account folder.
    for text in ["/srv/layers", "/", "/Users/u/dev"] {
        assert_eq!(
            on_windows.relation(&unix(text)),
            Some(Relation::AccountFolder),
            "{text}"
        );
    }
    for text in [r"C:\srv\layers", r"C:\", r"\\server\share\x"] {
        assert_eq!(
            on_unix.relation(&windows(text)),
            Some(Relation::AccountFolder),
            "{text}"
        );
    }
    assert!(lies_within(&unix("/srv"), &windows(r"C:\work")));
    assert!(lies_within(&windows(r"C:\srv"), &unix("/work")));
    // Mixed lists too: one folder of the other style is enough.
    let mixed = on_windows.with_real_home(&unix("/private/home"));
    assert!(mixed.touches(&windows(r"E:\anything")));
}

#[test]
fn on_windows_the_separators_of_a_unc_volume_do_not_change_the_folder() {
    let configured = AccountFolders::from_env(
        &windows(r"C:\Users\u"),
        Some(&windows("//fileserver/users/claude-cfg")),
        None,
    );
    for variant in [
        r"\\fileserver\users\claude-cfg\x",
        "//fileserver/users/claude-cfg/x",
        r"\\fileserver/users\claude-cfg",
        r"//FILESERVER\Users/Claude-CFG",
        r"\\?\UNC\fileserver\users\claude-cfg\x",
    ] {
        assert_eq!(
            configured.relation(&windows(variant)),
            Some(Relation::Configured),
            "{variant}"
        );
    }
}

#[test]
fn on_windows_a_stream_name_does_not_hide_an_account_folder() {
    for variant in [
        r"C:\Users\u\.claude::$INDEX_ALLOCATION\settings.json",
        r"C:\Users\u\.claude.json::$DATA",
        r"C:\Users\u\.claude-work:stream:$DATA\x",
        r"C:\Users\u\.CODEX:x",
    ] {
        assert_eq!(
            folders().relation(&windows(variant)),
            Some(Relation::AccountFolder),
            "{variant}"
        );
    }
    assert!(names_account_folder_in(
        PathStyle::Windows,
        ".claude.json::$DATA"
    ));
    // On Unix a colon is part of the name.
    assert!(!names_account_folder_in(PathStyle::Unix, ".claude:x"));
    // A colon in the first place leaves nothing before it: no account name.
    assert!(!names_account_folder_in(PathStyle::Windows, ":.claude"));
}

#[test]
fn on_windows_dot_dot_removes_a_name_that_trims_to_nothing() {
    // Windows resolves `.` and `..` before it trims, so `...` is a name and `..` removes it.
    for variant in [
        r"C:\Users\u\...\..\.claude",
        r"C:\Users\u\ \..\.claude",
        r"C:\Users\u\. \..\.claude-x",
        r"C:\Users\u\:x\..\.codex",
    ] {
        assert_eq!(
            folders().relation(&windows(variant)),
            Some(Relation::AccountFolder),
            "{variant}"
        );
    }
    // The name stays in the path: two dots above it reach the folder above home.
    assert_eq!(
        folders().relation(&windows(r"C:\Users\u\...\..\..")),
        Some(Relation::Home)
    );
    assert_eq!(
        folders().relation(&windows(r"C:\Users\u\...\..")),
        Some(Relation::Home)
    );
}

/// The comparison as it was before Windows paths: one list of folded names, no volume.
fn old_names(path: &AbsolutePath) -> Vec<String> {
    path.components().fold(Vec::new(), |mut parts, component| {
        match component {
            "." => {}
            ".." => {
                parts.pop();
            }
            name => parts.push(
                name.nfc()
                    .collect::<String>()
                    .to_lowercase()
                    .nfc()
                    .collect(),
            ),
        }
        parts
    })
}

proptest! {
    #[test]
    fn a_unix_comparison_is_what_it_was(
        left in r"(/([a-cA-C]|\.|\.\.|\u{e9}|e\u{301}|E\u{301}){1,3}){0,4}/?",
        right in r"(/([a-cA-C]|\.|\.\.|\u{e9}|e\u{301}|E\u{301}){1,3}){0,4}/?",
    ) {
        if let (Ok(left), Ok(right)) = (
            AbsolutePath::try_from(left.as_str()),
            AbsolutePath::try_from(right.as_str()),
        ) {
            prop_assert_eq!(
                lies_within(&left, &right),
                old_names(&left).starts_with(&old_names(&right)),
            );
        }
    }

    #[test]
    fn on_windows_case_and_separator_variants_are_one_folder(
        names in proptest::collection::vec("[a-c]{1,3}", 0..4),
    ) {
        let plain = windows(&format!("C:\\{}", names.join("\\")));
        let variant = windows(&format!("c:/{}", names.join("/").to_uppercase()));
        prop_assert_eq!(lies_within(&plain, &variant), true);
        prop_assert_eq!(lies_within(&variant, &plain), true);
    }
}
