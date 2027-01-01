//! What the walk does when a folder it listed is no longer one, and how its nodes share parents
//! (spec §9.5 "What the check does when the rules are silent").

use std::fs;
use std::rc::Rc;

use alz_test_support::ScratchDir;

use super::{Node, Stop, ancestry, open_child, path_of};
use crate::sys::open_folder_path;

fn node(name: &str, listed: bool, parent: Option<Rc<Node>>) -> Rc<Node> {
    Rc::new(Node {
        name: name.into(),
        listed,
        parent,
    })
}

#[test]
fn a_folder_the_walk_listed_that_is_now_a_file_or_a_link_is_a_stop_and_one_it_did_not_list_is_not()
{
    let scratch = ScratchDir::new().expect("a scratch directory");
    let base = fs::canonicalize(scratch.path()).expect("a real path");
    fs::create_dir(base.join("real")).expect("made");
    fs::write(base.join("file"), "x").expect("written");
    scratch
        .make_link("link", base.join("real"))
        .expect("linked");
    let root = open_folder_path(&base).expect("opens");
    let listed = |name| open_child(&root, &node(name, true, None));
    assert!(listed("real").is_ok());
    assert!(matches!(listed("file"), Err(Stop::Unreadable(_))));
    assert!(matches!(listed("link"), Err(Stop::Link(_))));
    assert!(matches!(listed("gone"), Err(Stop::Nothing)));
    let not_listed = |name| open_child(&root, &node(name, false, None));
    assert!(matches!(not_listed("file"), Err(Stop::Nothing)));
    assert!(matches!(not_listed("link"), Err(Stop::Link(_))));
}

#[test]
fn a_name_that_is_no_plain_segment_is_never_opened() {
    let scratch = ScratchDir::new().expect("a scratch directory");
    let base = fs::canonicalize(scratch.path()).expect("a real path");
    fs::create_dir(base.join("real")).expect("made");
    let root = open_folder_path(&base).expect("opens");
    for name in ["", ".", "..", "real/..", "a/b", "a\0b"] {
        let name = name.replace("\\0", "\0");
        assert!(
            matches!(
                open_child(&root, &node(&name, true, None)),
                Err(Stop::Nothing)
            ),
            "{name:?}"
        );
    }
}

#[test]
fn siblings_share_their_parent_and_a_chain_is_freed_without_recursion() {
    let top = (0..200_000).fold(None, |parent, _| Some(node("d", true, parent)));
    let first = node("a", true, top.clone());
    let second = node("b", true, top.clone());
    assert!(Rc::ptr_eq(
        first.parent.as_ref().expect("a parent"),
        second.parent.as_ref().expect("a parent")
    ));
    assert_eq!(ancestry(Some(&first)).len(), 200_001);
    assert_eq!(path_of(Some(&second)).len(), 200_001 * 2 - 1);
    drop(top);
}
