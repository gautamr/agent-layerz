//! The living files a change touches, as they are now (spec §9.6 "Archive" 1): the bytes step 1
//! read and the line of each block's heading, taken from the model the lint built.

use std::collections::BTreeMap;
use std::io::ErrorKind;

use crate::spec::archive::file::{LivingFile, LivingKind};
use crate::spec::source::SourceFailure;
use crate::spec::survey::{Loaded, Store};

/// A living file that exists: its bytes and where each of its blocks starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Living {
    pub text: String,
    /// The index, counted from 0, of the heading line of each block, by id.
    pub headings: BTreeMap<String, usize>,
}

/// The living files of the contexts a change names: `None` for one that does not exist yet, which
/// archive creates.
pub(super) type LivingFiles = BTreeMap<LivingFile, Option<Living>>;

fn line_index(line: std::num::NonZeroU32) -> usize {
    usize::try_from(line.get().saturating_sub(1)).unwrap_or(usize::MAX)
}

fn unusable(file: &LivingFile) -> SourceFailure {
    SourceFailure {
        path: file.path_text(),
        kind: ErrorKind::InvalidData,
    }
}

/// The living file `file` as the walk read it. `text_of` gives the bytes that step 1 kept.
pub(super) fn living_file<'t>(
    store: &Store,
    file: &LivingFile,
    text_of: impl Fn(&str) -> Option<&'t str>,
) -> Result<Option<Living>, SourceFailure> {
    let Some(dir) = store.contexts.get(file.context()) else {
        return Ok(None);
    };
    let (path, headings): (&str, BTreeMap<String, usize>) = match file.kind() {
        LivingKind::Spec => match &dir.spec {
            Loaded::Absent => return Ok(None),
            Loaded::Unread => return Err(unusable(file)),
            Loaded::Read((path, blocks)) => (
                path,
                blocks
                    .iter()
                    .map(|block| (block.id.to_string(), line_index(block.line)))
                    .collect(),
            ),
        },
        LivingKind::Architecture => match &dir.architecture {
            Loaded::Absent => return Ok(None),
            Loaded::Unread => return Err(unusable(file)),
            Loaded::Read((path, architecture)) => (
                path,
                architecture
                    .elements
                    .iter()
                    .map(|element| (element.id.to_string(), line_index(element.line)))
                    .collect(),
            ),
        },
    };
    let text = text_of(path).ok_or_else(|| unusable(file))?;
    Ok(Some(Living {
        text: text.to_owned(),
        headings,
    }))
}
