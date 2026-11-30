use proptest::prelude::*;

use super::synced as try_synced;
use super::{BLOCK_END, BLOCK_START, BrokenBlock};
use crate::path::SafeRelPath;
use crate::render::tree::{FileTree, GeneratedFile, OutputPath};

/// [`try_synced`] of text whose markers are sound.
fn synced(current: &str, tree: &FileTree, folders: &[SafeRelPath]) -> String {
    try_synced(current, tree, folders).expect("the markers make one block")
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

fn folders(paths: &[&str]) -> Vec<SafeRelPath> {
    paths
        .iter()
        .map(|path| SafeRelPath::try_from(*path).expect("a safe path"))
        .collect()
}

fn block(lines: &[&str]) -> String {
    format!("{BLOCK_START}\n{}\n{BLOCK_END}\n", lines.join("\n"))
}

#[test]
fn the_block_lists_the_inputs_then_the_layer_folders_then_each_generated_path_in_name_order() {
    let text = synced(
        "",
        &tree(&["b.md", "a.md", ".claude/x.md"]),
        &folders(&[".layer", "team/layer"]),
    );
    assert_eq!(
        text,
        block(&[
            "/.gitattributes -text",
            "/layer.lock -text",
            "/layer.yaml -text",
            "/.layer/** -text",
            "/team/layer/** -text",
            "/.claude/x.md -text",
            "/a.md -text",
            "/b.md -text",
        ])
    );
}

#[test]
fn a_folder_named_twice_is_written_once() {
    let text = synced("", &FileTree::new(), &folders(&[".layer", ".layer", "a"]));
    assert_eq!(
        text,
        block(&[
            "/.gitattributes -text",
            "/layer.lock -text",
            "/layer.yaml -text",
            "/.layer/** -text",
            "/a/** -text",
        ])
    );
}

#[test]
fn a_name_with_a_space_a_glob_character_a_quote_or_a_non_ascii_letter_is_quoted() {
    let text = synced(
        "",
        &tree(&[
            "a b.md",
            "x*y.md",
            "q?.md",
            "[z].md",
            "say\"hi\".md",
            "café.md",
        ]),
        &folders(&["my layer", "plain"]),
    );
    let lines: Vec<&str> = text.lines().skip(1 + 3).collect();
    assert_eq!(
        lines,
        [
            "\"/my layer/**\" -text",
            "/plain/** -text",
            "\"/\\\\[z].md\" -text",
            "\"/a b.md\" -text",
            "\"/café.md\" -text",
            "\"/q\\\\?.md\" -text",
            "\"/say\\\"hi\\\".md\" -text",
            "\"/x\\\\*y.md\" -text",
            BLOCK_END,
        ]
    );
}

#[test]
fn a_path_with_only_plain_characters_is_written_as_it_is() {
    let text = synced("", &tree(&["a/B_c-d.9/e.md"]), &[]);
    assert!(text.contains("\n/a/B_c-d.9/e.md -text\n"), "{text}");
}

#[test]
fn a_folder_with_a_control_character_in_its_name_is_not_written() {
    let text = synced("", &FileTree::new(), &folders(&["a\nb -text\n"]));
    assert_eq!(
        text,
        block(&[
            "/.gitattributes -text",
            "/layer.lock -text",
            "/layer.yaml -text"
        ])
    );
}

#[test]
fn text_outside_the_block_is_kept_byte_for_byte_and_a_line_feed_is_added_before_it() {
    let files = tree(&["a.md"]);
    let new = block(&[
        "/.gitattributes -text",
        "/layer.lock -text",
        "/layer.yaml -text",
        "/a.md -text",
    ]);
    assert_eq!(
        synced("* text=auto\r\nx", &files, &[]),
        format!("* text=auto\r\nx\n{new}")
    );
    assert_eq!(synced("", &files, &[]), new);
    let before = format!("head\r\n\n{BLOCK_START}\n/old -text\n{BLOCK_END}\n  tail without end");
    assert_eq!(
        synced(&before, &files, &[]),
        format!("head\r\n\n  tail without end\n{new}")
    );
}

#[test]
fn a_block_whose_marker_lines_end_in_cr_lf_is_found_and_replaced_whole() {
    let files = tree(&["a.md"]);
    let crlf = format!("keep\r\n{BLOCK_START}\r\n/old -text\r\n{BLOCK_END}\r\nafter\r\n");
    let new = block(&[
        "/.gitattributes -text",
        "/layer.lock -text",
        "/layer.yaml -text",
        "/a.md -text",
    ]);
    assert_eq!(
        synced(&crlf, &files, &[]),
        format!("keep\r\nafter\r\n{new}")
    );
}

#[test]
fn markers_that_do_not_make_one_block_are_refused_and_nothing_is_changed() {
    let files = tree(&["a.md"]);
    let orphan_start = format!("mine\n{BLOCK_START}\n/old -text\nmore of mine\n");
    let orphan_end = format!("mine\n{BLOCK_END}\nmore of mine\n");
    let two_starts = format!("{BLOCK_START}\n{BLOCK_START}\n/x -text\n{BLOCK_END}\n");
    let two_blocks = format!("{BLOCK_START}\n{BLOCK_END}\nmine\n{BLOCK_START}\n{BLOCK_END}\n");
    let end_first = format!("{BLOCK_END}\n{BLOCK_START}\n");
    for text in [orphan_start, orphan_end, two_starts, two_blocks, end_first] {
        assert_eq!(try_synced(&text, &files, &[]), Err(BrokenBlock), "{text}");
    }
}

#[test]
fn a_comment_that_holds_the_marker_text_is_not_a_marker() {
    let files = tree(&["a.md"]);
    let text = format!("# see {BLOCK_START} and {BLOCK_END}\n{BLOCK_START} extra\n  {BLOCK_END}\n");
    let written = synced(&text, &files, &[]);
    assert!(written.starts_with(&text), "{written}");
    assert_eq!(written.matches(BLOCK_START).count(), 3, "{written}");
}

#[test]
fn syncing_twice_changes_nothing_the_second_time() {
    let files = tree(&["a.md", "b c.md"]);
    let once = synced("x -text\n", &files, &folders(&[".layer"]));
    assert_eq!(synced(&once, &files, &folders(&[".layer"])), once);
}

/// What git reads from one `.gitattributes` line that starts with a quote: its C-style unquoting,
/// which turns `\\` into a backslash and `\"` into a quote.
fn unquote(quoted: &str) -> Option<String> {
    let inner = quoted.strip_prefix('"')?;
    let mut text = String::new();
    let mut chars = inner.chars();
    loop {
        match chars.next()? {
            '"' => return chars.next().is_none().then_some(text),
            '\\' => text.push(chars.next()?),
            other => text.push(other),
        }
    }
}

/// The path that a pattern line names, after git's unquoting, when every glob character left in it
/// is escaped: each `*`, `?` and `[` is preceded by a backslash, and the one `/**` may stay.
fn literal_path_of(pattern: &str) -> Option<String> {
    let unquoted = unquote(pattern).unwrap_or_else(|| pattern.to_owned());
    let without = unquoted.strip_prefix('/')?;
    let body = without.strip_suffix("/**").unwrap_or(without);
    let mut previous = None;
    let mut literal = String::new();
    for character in body.chars() {
        if matches!(character, '*' | '?' | '[') {
            if previous != Some('\\') {
                return None;
            }
            literal.pop();
        }
        literal.push(character);
        previous = Some(character);
    }
    Some(literal)
}

proptest! {
    #[test]
    fn every_quoted_pattern_unquotes_and_unescapes_to_slash_and_its_path(
        names in proptest::collection::btree_set("[a-z A-Z0-9.*?\\[\\]\"é_-]{1,8}", 1..5),
    ) {
        let files = names
            .iter()
            .filter(|name| !name.starts_with(' ') && !name.ends_with(' '))
            .filter(|name| !matches!(name.as_str(), "." | "..") && !name.eq_ignore_ascii_case(".git"))
            .filter_map(|name| OutputPath::try_from(name.as_str()).ok())
            .fold(FileTree::new(), |mut files, path| {
                // A name that folds with an earlier one is left out: the tree keeps one.
                files.insert(path, GeneratedFile::text("x")).unwrap_or_default();
                files
            });
        let text = synced("", &files, &[]);
        let lines: Vec<&str> = text
            .lines()
            .skip(1 + 3)
            .take_while(|line| *line != BLOCK_END)
            .collect();
        let written: Vec<String> = lines
            .iter()
            .map(|line| line.strip_suffix(" -text").expect("every line sets -text").to_owned())
            .filter_map(|pattern| literal_path_of(&pattern))
            .collect();
        let expected: Vec<String> = files.paths().map(|path| path.as_str().to_owned()).collect();
        prop_assert_eq!(written, expected);
        // Deterministic.
        prop_assert_eq!(synced("", &files, &[]), text);
    }

    #[test]
    fn text_outside_the_block_is_never_changed(
        head in "[a-z#! =\\r\\n-]{0,20}",
        tail in "[a-z#! =\\r\\n-]{0,20}",
    ) {
        let files = tree(&["a.md"]);
        let without = format!("{head}{tail}");
        let with_old = format!("{head}\n{BLOCK_START}\n/old -text\n{BLOCK_END}\n{tail}");
        let once = synced(&with_old, &files, &[]);
        let blank = synced(&without, &files, &[]);
        prop_assert!(once.contains(&tail), "{once}");
        prop_assert!(blank.starts_with(&without), "{blank}");
        prop_assert_eq!(synced(&once, &files, &[]), once);
    }
}

#[test]
fn the_block_of_paths_is_the_block_a_tree_of_those_paths_makes() {
    let generated = tree(&["b.md", "a.md", ".claude/x.md"]);
    let layers = folders(&[".layer", "team/layer"]);
    assert_eq!(
        super::block_of_paths(generated.paths(), &layers),
        synced("", &generated, &layers)
    );
}
