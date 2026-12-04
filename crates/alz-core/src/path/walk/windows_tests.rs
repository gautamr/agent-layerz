//! The walk on Windows paths (spec §9.1, decision-53, TASK-175.6): it names what it asks about on
//! the drive or share of its input, in its input's style, so the account-folder comparison sees
//! two paths of one style.

use super::{Entry, LinkTarget, RealPathWalk, Resolved, Step, Stop};
use crate::account::{AccountFolders, Relation};
use crate::path::{AbsolutePath, PathStyle};

fn windows(text: &str) -> AbsolutePath {
    AbsolutePath::parse(text, PathStyle::Windows).expect("absolute")
}

/// Walks `start` over folders that all exist, except for the links in `links` (path text to
/// target). Returns what was asked and how the walk ended.
fn drive(
    folders: &AccountFolders,
    start: &str,
    links: &[(&str, &str)],
) -> (Vec<String>, Result<Resolved, Stop>) {
    let mut asked = Vec::new();
    let mut step = RealPathWalk::start(&windows(start), folders);
    loop {
        step = match step {
            Step::Lstat(request) => {
                let text = request.path().to_string();
                asked.push(format!("lstat {text}"));
                let entry = if links.iter().any(|(at, _)| *at == text) {
                    Entry::Link
                } else {
                    Entry::Directory
                };
                request.answer(entry)
            }
            Step::Readlink(request) => {
                let text = request.path().to_string();
                asked.push(format!("readlink {text}"));
                let to = links
                    .iter()
                    .find(|(at, _)| *at == text)
                    .map_or("missing", |(_, to)| *to);
                request.answer(&LinkTarget::try_from(to).expect("a link target"))
            }
            Step::Done(resolved) => return (asked, Ok(resolved)),
            Step::Stopped(ended) => return (asked, Err(ended)),
        };
    }
}

fn folders() -> AccountFolders {
    AccountFolders::from_env(
        &windows(r"C:\Users\u"),
        Some(&windows(r"D:\work\claude-cfg")),
        None,
    )
}

#[test]
fn a_walk_names_what_it_asks_on_the_drive_of_its_input() {
    let (asked, outcome) = drive(&folders(), r"D:\srv/repo\.\layer", &[]);
    assert_eq!(
        asked,
        [
            r"lstat D:\srv",
            r"lstat D:\srv\repo",
            r"lstat D:\srv\repo\layer"
        ]
    );
    assert_eq!(
        outcome,
        Ok(Resolved::Existing(windows(r"D:\srv\repo\layer")))
    );
    assert_eq!(
        outcome.map(|resolved| match resolved {
            Resolved::Existing(path) | Resolved::Missing { existing: path, .. } => path.style(),
        }),
        Ok(PathStyle::Windows)
    );
}

#[test]
fn a_walk_on_a_share_stays_on_the_share() {
    let (asked, outcome) = drive(&folders(), "//server/share/a/b", &[]);
    assert_eq!(
        asked,
        [r"lstat \\server\share\a", r"lstat \\server\share\a\b"]
    );
    assert_eq!(
        outcome,
        Ok(Resolved::Existing(windows(r"\\server\share\a\b")))
    );
}

#[test]
fn a_walk_into_an_account_folder_on_windows_is_never_asked_about() {
    for start in [
        r"C:\Users\u\.claude\projects",
        r"c:\users\U\.CLAUDE-work.\x",
        r"C:\Users\u\.claude.json::$DATA",
        r"C:\Users\u\...\..\.codex\x",
        r"D:\work\Claude-CFG\a",
    ] {
        let (asked, outcome) = drive(&folders(), start, &[]);
        assert!(
            matches!(outcome, Err(Stop::Refused(relation)) if relation.is_inside()),
            "{start}: {outcome:?}"
        );
        assert!(
            asked
                .iter()
                .all(|request| !request.to_lowercase().contains(".claude")
                    && !request.to_lowercase().contains(".codex")
                    && !request.to_lowercase().contains("claude-cfg")),
            "{start}: {asked:?}"
        );
    }
}

#[test]
fn a_link_into_an_account_folder_on_windows_ends_the_walk_before_any_lookup_there() {
    let (asked, outcome) = drive(
        &folders(),
        r"E:\repo\layer\x",
        &[(r"E:\repo\layer", r"C:\Users\u\.claude-work")],
    );
    assert_eq!(outcome, Err(Stop::Refused(Relation::AccountFolder)));
    // The names above the home folder are looked at, as on Unix; nothing inside the account
    // folder is.
    assert_eq!(
        asked,
        [
            r"lstat E:\repo",
            r"lstat E:\repo\layer",
            r"readlink E:\repo\layer",
            r"lstat C:\Users",
            r"lstat C:\Users\u",
        ]
    );
}

#[test]
fn an_absolute_link_target_restarts_on_its_own_drive_and_a_rooted_one_on_the_current_one() {
    let (_, outcome) = drive(
        &folders(),
        r"E:\repo\go",
        &[(r"E:\repo\go", r"F:\hub\layer")],
    );
    assert_eq!(outcome, Ok(Resolved::Existing(windows(r"F:\hub\layer"))));
    let (_, outcome) = drive(&folders(), r"E:\repo\go", &[(r"E:\repo\go", r"\hub\layer")]);
    assert_eq!(outcome, Ok(Resolved::Existing(windows(r"E:\hub\layer"))));
    let (_, outcome) = drive(&folders(), r"E:\repo\go", &[(r"E:\repo\go", r"..\hub")]);
    assert_eq!(outcome, Ok(Resolved::Existing(windows(r"E:\hub"))));
}

#[test]
fn a_walk_whose_folders_are_of_the_other_style_refuses_everything() {
    // A Unix home next to a Windows path cannot be compared: fail closed, nothing is asked.
    let unix_folders = AccountFolders::from_env(
        &AbsolutePath::try_from("/Users/u").expect("absolute"),
        None,
        None,
    );
    let (asked, outcome) = drive(&unix_folders, r"E:\srv", &[]);
    assert_eq!(outcome, Err(Stop::Refused(Relation::AccountFolder)));
    assert!(asked.is_empty(), "{asked:?}");
}
