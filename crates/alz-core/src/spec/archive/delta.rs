//! The deltas of one change as archive merges them (spec §9.6 "Archive" 4): each requirement block
//! of `deltas.md` and each element block of `design.md`, with the text that goes into the living
//! file, cut from the block's content and its links rewritten.
//!
//! A delta is a sum type: an ADDED delta has text, a MODIFIED one has text, the commit it was
//! written against and the line of that commit, and a REMOVED one has only the commit and its line,
//! so no citation or text of a removed block can be read where there is none.

use std::io::ErrorKind;
use std::num::NonZeroU32;

use crate::diagnostic::{Message, Printable, sealed::Sealed};
use crate::spec::archive::file::{LivingFile, LivingKind};
use crate::spec::archive::link_rewrite::{OpenChangeLink, Rewriter};
use crate::spec::archive::text::{Doc, Span};
use crate::spec::cross::known;
use crate::spec::finding::{Finding, Problem};
use crate::spec::lines::{Bounded, Line};
use crate::spec::model::Section;
use crate::spec::names::{ArchiveName, CommitId, ElementId, KebabName, Prefix, ReqId};
use crate::spec::rule::Rule;
use crate::spec::source::SourceFailure;
use crate::spec::survey::{Loaded, Store};
use crate::untrusted_text::Stripped;

/// The id of a block: a requirement or an element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ItemId {
    Requirement(ReqId),
    Element(ElementId),
}

impl ItemId {
    pub(super) fn as_str(&self) -> &str {
        match self {
            Self::Requirement(id) => id.printable(),
            Self::Element(id) => id.printable(),
        }
    }

    const fn prefix(&self) -> &Prefix {
        match self {
            Self::Requirement(id) => id.prefix(),
            Self::Element(id) => id.prefix(),
        }
    }

    /// The living file whose blocks are of this kind.
    pub(super) const fn kind(&self) -> LivingKind {
        match self {
            Self::Requirement(_) => LivingKind::Spec,
            Self::Element(_) => LivingKind::Architecture,
        }
    }
}

impl Sealed for ItemId {}

impl Printable for ItemId {
    fn printable(&self) -> &str {
        self.as_str()
    }
}

/// The file of the change that a delta is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum DeltaFile {
    /// `deltas.md`, which holds requirement blocks.
    Deltas,
    /// `design.md`, which holds element blocks.
    Design,
}

impl DeltaFile {
    pub(super) const fn name(self) -> &'static str {
        match self {
            Self::Deltas => "deltas.md",
            Self::Design => "design.md",
        }
    }

    pub(super) fn path(self, change: &KebabName) -> String {
        format!("specs/changes/{change}/{}", self.name())
    }

    pub(super) const fn of_kind(kind: LivingKind) -> Self {
        match kind {
            LivingKind::Spec => Self::Deltas,
            LivingKind::Architecture => Self::Design,
        }
    }

    pub(super) const fn bounded(self) -> Option<Bounded> {
        match self {
            Self::Deltas => None,
            Self::Design => Some(Bounded::DesignSections),
        }
    }
}

/// The `Based on:` line of a MODIFIED or REMOVED block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BasedOn {
    pub commit: CommitId,
    pub line: NonZeroU32,
}

/// The bytes a block gets in the living file, with where each of its lines came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BlockText {
    /// The lines, each with its own line end, and a line feed after the last one when it has none.
    pub text: String,
    /// The line of `deltas.md` or `design.md` that each line of `text` is.
    pub sources: Vec<NonZeroU32>,
}

/// One block of the change and what it asks of its context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Delta {
    Added {
        id: ItemId,
        file: LivingFile,
        heading: NonZeroU32,
        text: BlockText,
    },
    Modified {
        id: ItemId,
        file: LivingFile,
        heading: NonZeroU32,
        based_on: BasedOn,
        text: BlockText,
    },
    Removed {
        id: ItemId,
        file: LivingFile,
        heading: NonZeroU32,
        based_on: BasedOn,
    },
}

impl Delta {
    pub(super) const fn id(&self) -> &ItemId {
        match self {
            Self::Added { id, .. } | Self::Modified { id, .. } | Self::Removed { id, .. } => id,
        }
    }

    pub(super) const fn file(&self) -> &LivingFile {
        match self {
            Self::Added { file, .. } | Self::Modified { file, .. } | Self::Removed { file, .. } => {
                file
            }
        }
    }

    /// The line of the heading in `deltas.md` or `design.md`.
    pub(super) const fn heading(&self) -> NonZeroU32 {
        match self {
            Self::Added { heading, .. }
            | Self::Modified { heading, .. }
            | Self::Removed { heading, .. } => *heading,
        }
    }

    pub(super) const fn based_on(&self) -> Option<&BasedOn> {
        match self {
            Self::Modified { based_on, .. } | Self::Removed { based_on, .. } => Some(based_on),
            Self::Added { .. } => None,
        }
    }

    pub(super) const fn text(&self) -> Option<&BlockText> {
        match self {
            Self::Added { text, .. } | Self::Modified { text, .. } => Some(text),
            Self::Removed { .. } => None,
        }
    }

    /// The file of the change that holds the delta.
    pub(super) const fn source(&self) -> DeltaFile {
        DeltaFile::of_kind(self.id().kind())
    }
}

/// Every delta of a change, in the order of the files (`deltas.md`, then `design.md`) and of their
/// lines, and the links of the moved blocks that lead into another open change (SPEC307).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct ChangeDeltas {
    pub items: Vec<Delta>,
    pub link_findings: Vec<Finding>,
}

/// What a delta needs of a file that the model says is there but that cannot be used: lint refused
/// such a store, so this is not reached, and it is an error and not a panic.
fn inconsistent(path: &str) -> SourceFailure {
    SourceFailure {
        path: path.to_owned(),
        kind: ErrorKind::InvalidData,
    }
}

/// The first line of the block that is not blank and not fenced, when it is a `Based on:` line.
fn based_on(doc: &Doc<'_>, span: &Span) -> Option<(usize, BasedOn)> {
    let at = (span.heading.saturating_add(1)..span.content_end).find(|index| {
        doc.line(*index)
            .is_some_and(|line| !line.fenced && !line.is_blank())
    })?;
    let line = doc.line(at)?;
    let commit = CommitId::try_from(line.text.strip_prefix("Based on:")?.trim()).ok()?;
    Some((
        at,
        BasedOn {
            commit,
            line: line.number,
        },
    ))
}

/// A line that is not part of the text: the `Based on:` line, and a `Was:` line outside fenced code.
fn is_dropped(line: &Line<'_>, index: usize, based_on_at: Option<usize>) -> bool {
    Some(index) == based_on_at || (!line.fenced && line.text.starts_with("Was:"))
}

/// The text of a block (spec §9.6 "Archive" 4): its content less the lines dropped, each with the
/// blank lines right after it, cut after its last line that is not blank, its links rewritten
/// outside fenced code, and a line feed after the last line when it has none. The second value holds
/// the first link of each line that leads into another open change.
fn cut(
    doc: &Doc<'_>,
    span: &Span,
    based_on_at: Option<usize>,
    rewriter: &Rewriter<'_>,
) -> (BlockText, Vec<(NonZeroU32, OpenChangeLink)>) {
    let kept = span.content().fold(
        (Vec::<usize>::new(), false),
        |(mut kept, skipping), index| match doc.line(index) {
            Some(line) if is_dropped(line, index, based_on_at) => (kept, true),
            Some(line) if skipping && line.is_blank() => (kept, true),
            Some(_) => {
                kept.push(index);
                (kept, false)
            }
            None => (kept, skipping),
        },
    );
    let (mut kept, _) = kept;
    while kept
        .last()
        .and_then(|index| doc.line(*index))
        .is_some_and(Line::is_blank)
    {
        kept.pop();
    }
    let mut text = String::new();
    let mut sources = Vec::with_capacity(kept.len());
    let mut open = Vec::new();
    for index in kept {
        let Some(line) = doc.line(index) else {
            continue;
        };
        if line.fenced {
            text.push_str(line.text);
        } else {
            let rewritten = rewriter.line(line.text);
            text.push_str(&rewritten.text);
            open.extend(rewritten.into_open_change.map(|link| (line.number, link)));
        }
        text.push_str(doc.line_end(index));
        sources.push(line.number);
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    (BlockText { text, sources }, open)
}

/// A block of the model, before its text is read.
struct Raw {
    section: Section,
    id: ItemId,
    line: NonZeroU32,
}

/// What a file of the change gives: its deltas and the SPEC307 findings of its moved blocks.
fn read_file(
    change: &KebabName,
    archive: &ArchiveName,
    contexts: &crate::spec::readme::Contexts,
    file: DeltaFile,
    text: &str,
    raws: Vec<Raw>,
) -> Result<ChangeDeltas, SourceFailure> {
    let path = file.path(change);
    let doc = Doc::of(text, file.bounded());
    let boundaries = doc.headings_up_to(3);
    let mut out = ChangeDeltas::default();
    for raw in raws {
        let context = contexts
            .context_of(raw.id.prefix())
            .ok_or_else(|| inconsistent(&path))?;
        let living = LivingFile::new(context.clone(), raw.id.kind());
        let rewriter = Rewriter {
            change,
            archive,
            context,
        };
        let heading = usize::try_from(raw.line.get().saturating_sub(1))
            .map_err(|_overflow| inconsistent(&path))?;
        let span = Span::of(&doc, &boundaries, heading);
        let found = based_on(&doc, &span);
        let needs_based_on = || found.clone().ok_or_else(|| inconsistent(&path));
        let delta = match raw.section {
            Section::Added => {
                let (text, open) = cut(&doc, &span, None, &rewriter);
                out.link_findings.extend(
                    open.into_iter()
                        .map(|(line, link)| open_change_finding(&path, line, &link)),
                );
                Delta::Added {
                    id: raw.id,
                    file: living,
                    heading: raw.line,
                    text,
                }
            }
            Section::Modified => {
                let (at, based) = needs_based_on()?;
                let (text, open) = cut(&doc, &span, Some(at), &rewriter);
                out.link_findings.extend(
                    open.into_iter()
                        .map(|(line, link)| open_change_finding(&path, line, &link)),
                );
                Delta::Modified {
                    id: raw.id,
                    file: living,
                    heading: raw.line,
                    based_on: based,
                    text,
                }
            }
            Section::Removed => Delta::Removed {
                id: raw.id,
                file: living,
                heading: raw.line,
                based_on: needs_based_on()?.1,
            },
        };
        out.items.push(delta);
    }
    Ok(out)
}

fn open_change_finding(path: &str, line: NonZeroU32, named: &OpenChangeLink) -> Finding {
    let message = match named {
        OpenChangeLink::Folder => Message::new(
            "the link names specs/changes/, which holds the folders of the open changes, and they move when archived",
        ),
        OpenChangeLink::Change(name) => Message::new("the link names specs/changes/")
            .then(Stripped::from_untrusted(name.as_str()))
            .then("/, the folder of another open change, which moves when that change is archived"),
    };
    Finding::new(path, Problem::at(line, Rule::LinkIntoOpenChange, message))
}

/// The deltas of `change`, read from the model of the walk and the bytes of `deltas.md` and
/// `design.md` that the walk read.
pub(super) fn of_change(
    store: &Store,
    change: &KebabName,
    archive: &ArchiveName,
    deltas_text: Option<&str>,
    design_text: Option<&str>,
) -> Result<ChangeDeltas, SourceFailure> {
    let path = |file: DeltaFile| file.path(change);
    let (Some(dir), Some(contexts)) = (store.changes.get(change), known(store)) else {
        return Err(inconsistent(&path(DeltaFile::Deltas)));
    };
    let requirements = match (&dir.deltas, deltas_text) {
        (Loaded::Read(deltas), Some(text)) => read_file(
            change,
            archive,
            contexts,
            DeltaFile::Deltas,
            text,
            deltas
                .blocks
                .iter()
                .map(|(section, block)| Raw {
                    section: *section,
                    id: ItemId::Requirement(block.id.clone()),
                    line: block.line,
                })
                .collect(),
        )?,
        (Loaded::Read(_), None) => return Err(inconsistent(&path(DeltaFile::Deltas))),
        (Loaded::Absent | Loaded::Unread, _) => ChangeDeltas::default(),
    };
    let elements = match (&dir.design, design_text) {
        (Loaded::Read(design), Some(text)) => read_file(
            change,
            archive,
            contexts,
            DeltaFile::Design,
            text,
            design
                .elements
                .iter()
                .map(|(section, element)| Raw {
                    section: *section,
                    id: ItemId::Element(element.id.clone()),
                    line: element.line,
                })
                .collect(),
        )?,
        (Loaded::Read(_), None) => return Err(inconsistent(&path(DeltaFile::Design))),
        (Loaded::Absent | Loaded::Unread, _) => ChangeDeltas::default(),
    };
    Ok(ChangeDeltas {
        items: requirements
            .items
            .into_iter()
            .chain(elements.items)
            .collect(),
        link_findings: requirements
            .link_findings
            .into_iter()
            .chain(elements.link_findings)
            .collect(),
    })
}
