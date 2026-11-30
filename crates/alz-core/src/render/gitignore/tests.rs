use super::synced as try_synced;
use super::{BLOCK_END, BLOCK_START, BrokenBlock, Generated};
use crate::render::tree::{FileTree, GeneratedFile, OutputPath};

/// [`try_synced`] of text whose markers are sound.
fn synced(current: &str, tree: &FileTree, generated: Generated) -> String {
    try_synced(current, tree, generated).expect("the markers make one block")
}

fn tree(paths: &[&str]) -> FileTree {
    FileTree::from_files(paths.iter().map(|path| {
        (
            OutputPath::try_from(*path).expect("a path"),
            GeneratedFile::text("x"),
        )
    }))
    .expect("no collision")
}

#[test]
fn a_new_block_lists_each_generated_path_in_name_order() {
    let text = synced(
        "",
        &tree(&["b.md", "a.md", ".claude/x.md"]),
        Generated::Ignored,
    );
    assert_eq!(
        text,
        format!("{BLOCK_START}\n/.claude/x.md\n/a.md\n/b.md\n{BLOCK_END}\n")
    );
}

#[test]
fn a_line_feed_is_added_before_the_block_when_the_text_does_not_end_with_one() {
    let expected = format!("node_modules\n{BLOCK_START}\n/a.md\n{BLOCK_END}\n");
    assert_eq!(
        synced("node_modules", &tree(&["a.md"]), Generated::Ignored),
        expected
    );
    assert_eq!(
        synced("node_modules\n", &tree(&["a.md"]), Generated::Ignored),
        expected
    );
}

#[test]
fn text_outside_the_block_is_kept_byte_for_byte() {
    let before = format!("a\r\n\n{BLOCK_START}\n/old\n{BLOCK_END}\n  tail without end");
    let text = synced(&before, &tree(&["a.md"]), Generated::Ignored);
    assert_eq!(
        text,
        format!("a\r\n\n  tail without end\n{BLOCK_START}\n/a.md\n{BLOCK_END}\n")
    );
}

#[test]
fn a_block_under_the_earlier_name_is_replaced() {
    let legacy = "keep\n# >>> agent-layers generated (do not edit this block)\n/old\n# <<< agent-layers generated\nafter\n";
    let text = synced(legacy, &tree(&["a.md"]), Generated::Ignored);
    assert_eq!(
        text,
        format!("keep\nafter\n{BLOCK_START}\n/a.md\n{BLOCK_END}\n")
    );
}

#[test]
fn committing_the_files_removes_the_block_and_nothing_else() {
    let before = format!("keep\n{BLOCK_START}\n/a.md\n{BLOCK_END}\nafter\n");
    assert_eq!(
        synced(&before, &tree(&["a.md"]), Generated::Committed),
        "keep\nafter\n"
    );
    assert_eq!(
        synced("keep\n", &tree(&["a.md"]), Generated::Committed),
        "keep\n"
    );
}

#[test]
fn markers_that_do_not_make_one_block_are_refused_and_nothing_is_changed() {
    let files = tree(&["a.md"]);
    let orphan_start = format!("mine\n{BLOCK_START}\n/old\nmore of mine\n");
    let orphan_end = format!("mine\n{BLOCK_END}\nmore of mine\n");
    let two_starts = format!("{BLOCK_START}\n{BLOCK_START}\n/x\n{BLOCK_END}\n");
    let two_blocks = format!("{BLOCK_START}\n{BLOCK_END}\nmine\n{BLOCK_START}\n{BLOCK_END}\n");
    let end_first = format!("{BLOCK_END}\n{BLOCK_START}\n");
    for text in [orphan_start, orphan_end, two_starts, two_blocks, end_first] {
        for generated in [Generated::Ignored, Generated::Committed] {
            assert_eq!(
                try_synced(&text, &files, generated),
                Err(BrokenBlock),
                "{text}"
            );
        }
    }
}

#[test]
fn a_comment_that_holds_the_marker_text_is_not_a_marker() {
    let files = tree(&["a.md"]);
    let text = format!("# see {BLOCK_START} and {BLOCK_END}\n{BLOCK_START} extra\n  {BLOCK_END}\n");
    assert_eq!(
        synced(&text, &files, Generated::Ignored),
        format!("{text}{BLOCK_START}\n/a.md\n{BLOCK_END}\n")
    );
}

#[test]
fn syncing_twice_changes_nothing_the_second_time() {
    let files = tree(&["a.md", "b.md"]);
    let once = synced("x\n", &files, Generated::Ignored);
    assert_eq!(synced(&once, &files, Generated::Ignored), once);
}

#[test]
fn an_empty_tree_leaves_the_empty_line() {
    assert_eq!(
        synced("", &FileTree::new(), Generated::Ignored),
        format!("{BLOCK_START}\n\n{BLOCK_END}\n")
    );
}

#[test]
fn a_block_whose_marker_lines_end_in_cr_lf_is_found_and_replaced_whole() {
    let crlf = format!("keep\r\n{BLOCK_START}\r\n/old\r\n{BLOCK_END}\r\nafter\r\n");
    assert_eq!(
        synced(&crlf, &tree(&["a.md"]), Generated::Ignored),
        format!("keep\r\nafter\r\n{BLOCK_START}\n/a.md\n{BLOCK_END}\n")
    );
    assert_eq!(
        synced(&crlf, &tree(&["a.md"]), Generated::Committed),
        "keep\r\nafter\r\n"
    );
}
