//! The managed block of `.gitattributes` (spec §4.3 "The `.gitattributes` block"): one `-text`
//! line for each file alz reads and writes in the repository, so git converts none of their line
//! ends, whatever `core.autocrlf`, `core.eol` or an earlier line says. Text in, text out; the
//! writer reads and writes the file.

use std::collections::BTreeSet;
use std::fmt;

use crate::path::SafeRelPath;
pub use crate::render::managed_block::BrokenBlock;
use crate::render::managed_block::Markers;
use crate::render::tree::{FileTree, OutputPath};

/// The first line of the block.
pub const BLOCK_START: &str = "# >>> agent-layerz line ends (do not edit this block)";
/// The last line of the block.
pub const BLOCK_END: &str = "# <<< agent-layerz line ends";

/// The marker lines of the block.
const MARKERS: Markers = Markers {
    starts: &["# >>> agent-layerz line ends (do not edit this block)"],
    ends: &["# <<< agent-layerz line ends"],
};

/// The files at the root of every repository that alz reads or writes besides the generated ones.
const ROOT_FILES: [&str; 3] = [".gitattributes", "layer.lock", "layer.yaml"];

/// Whether `path` is the file that holds the block, compared after the case folding of §4.3. No
/// layer file is written there.
pub(crate) fn holds_block(path: &OutputPath) -> bool {
    path.folded() == ".gitattributes"
}

/// What a pattern of the block matches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// The file at the path.
    File,
    /// Every file below the folder at the path.
    Folder,
}

/// One pattern of the block: a path from the repository root, anchored with a leading `/`.
///
/// It is built from an [`OutputPath`] only, which holds no control or format character, so the
/// line it makes cannot end early or carry anything but the path.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pattern {
    path: OutputPath,
    reach: Reach,
}

impl Pattern {
    /// Whether the path is written as it is: only ASCII letters, digits and `.`, `_`, `-`, `/`.
    fn is_plain(&self) -> bool {
        self.path
            .as_str()
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
    }
}

impl fmt::Display for Pattern {
    /// The pattern as a `.gitattributes` line reads it: as it is when it is plain, else in git's
    /// C-style quotes with each `"` escaped, and a backslash (itself written `\\`) before each
    /// glob character of the path, so no character of a name acts as a glob and a space does not
    /// end the pattern (`docs/target-facts.md` §18).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let glob = match self.reach {
            Reach::File => "",
            Reach::Folder => "/**",
        };
        if self.is_plain() {
            write!(formatter, "/{}{glob}", self.path)
        } else {
            let escaped = self
                .path
                .as_str()
                .chars()
                .map(|c| match c {
                    '"' => "\\\"".to_owned(),
                    '*' | '?' | '[' => format!("\\\\{c}"),
                    other => other.to_string(),
                })
                .collect::<String>();
            write!(formatter, "\"/{escaped}{glob}\"")
        }
    }
}

/// The patterns of the block, in the order of the spec: the root files, then the folder of each
/// repository layer, in stack order, then each generated path in name order. A pattern is written
/// once. A folder whose name holds a character that cannot be written on one line is left out.
fn patterns<'a>(
    paths: impl Iterator<Item = &'a OutputPath> + 'a,
    folders: &'a [SafeRelPath],
) -> impl Iterator<Item = Pattern> + 'a {
    let roots = ROOT_FILES
        .iter()
        .filter_map(|path| OutputPath::try_from(*path).ok())
        .map(|path| Pattern {
            path,
            reach: Reach::File,
        });
    let layers = folders
        .iter()
        .filter_map(|folder| OutputPath::try_from(folder.clone()).ok())
        .map(|path| Pattern {
            path,
            reach: Reach::Folder,
        });
    let generated = paths.map(|path| Pattern {
        path: path.clone(),
        reach: Reach::File,
    });
    roots
        .chain(layers)
        .chain(generated)
        .scan(BTreeSet::new(), |seen, pattern| {
            // The first of equal patterns is kept; the rest are skipped, not the end of the list.
            Some(seen.insert(pattern.to_string()).then_some(pattern))
        })
        .flatten()
}

/// The whole block for the generated `paths`, with the repository layers' `folders`.
///
/// `paths` are taken in the order given; the tree's paths come in name order, which the spec
/// asks for.
#[must_use]
pub fn block_of_paths<'a>(
    paths: impl Iterator<Item = &'a OutputPath> + 'a,
    folders: &'a [SafeRelPath],
) -> String {
    let lines = patterns(paths, folders)
        .map(|pattern| format!("{pattern} -text"))
        .collect::<Vec<_>>()
        .join("\n");
    format!("{BLOCK_START}\n{lines}\n{BLOCK_END}\n")
}

/// `current` with its block replaced by the block for `tree` and the repository layers'
/// `folders`, or with the block added at the end.
///
/// The block is found by its marker lines, each a whole line with an optional carriage return:
/// from the start line to the end line and the line end after it. A line feed is added before a
/// new block when the text before it does not end with one. Every other byte stays.
///
/// # Errors
///
/// [`BrokenBlock`] when the marker lines of `current` do not make one block (a start without an
/// end, an end without a start, a start before an end, two blocks); nothing is changed then.
pub fn synced(
    current: &str,
    tree: &FileTree,
    folders: &[SafeRelPath],
) -> Result<String, BrokenBlock> {
    synced_paths(current, tree.paths(), folders)
}

/// [`synced`] for the generated `paths` instead of a tree.
///
/// # Errors
///
/// [`BrokenBlock`] as [`synced`].
pub fn synced_paths<'a>(
    current: &str,
    paths: impl Iterator<Item = &'a OutputPath> + 'a,
    folders: &'a [SafeRelPath],
) -> Result<String, BrokenBlock> {
    MARKERS.replaced(current, &block_of_paths(paths, folders))
}

#[cfg(test)]
mod tests;
