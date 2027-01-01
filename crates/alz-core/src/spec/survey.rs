//! Walks the store through the port and reads each file once (spec §9.6 "The spec store", "Read
//! limits"). Each file becomes a parsed model of ids and lines, not text, plus its own findings;
//! the rules that compare files run afterwards on the models (`cross`).
//!
//! The walk is the shell of the lint: it loops because each step reads. The rules it calls are
//! pure functions of one file's lines.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use crate::diagnostic::Message;
use crate::path::SafeRelPath;
use crate::spec::architecture_file::read_architecture;
use crate::spec::delta_file::{read_deltas, read_proposal};
use crate::spec::design_file::read_design;
use crate::spec::finding::{Finding, Problem};
use crate::spec::ids::{IdText, read_element_id, read_id};
use crate::spec::intake::{self, Kind};
use crate::spec::layout::{
    InChange, InContext, InScreens, InSpecs, archive_folder, in_change, in_context, in_screens,
    in_specs, is_image_name, scenario_file, source_file,
};
use crate::spec::lines::{Bounded, Line, lines, scan as scan_lines, unfenced};
use crate::spec::links::{Target, is_hidden, resolve};
use crate::spec::lint::LintError;
use crate::spec::markdown::{heading, link_targets};
use crate::spec::markers::scan as scan_markers;
use crate::spec::model::{Architecture, Block, Deltas, Design, IdAt};
use crate::spec::names::{ContextName, ElementId, KebabName, ReqId};
use crate::spec::readme::{self, Contexts};
use crate::spec::rule::Rule;
use crate::spec::scenario_file;
use crate::spec::source::{
    Contents, EntryKind, ListedEntry, Listing, Presence, SourceFailure, SpecSource,
};
use crate::spec::spec_file::read_spec;

/// The most entries of the store that are listed (spec §9.6 "Read limits").
const MAX_ENTRIES: usize = 10_000;

/// What became of a file the rules need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Loaded<T> {
    /// The store has no such file.
    Absent,
    /// The file is there and was not read, so what needs it is undecided.
    Unread,
    /// The file, read.
    Read(T),
}

/// The README.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Readme {
    Missing,
    Unread,
    Read(Contexts),
}

/// A living spec: its path and its blocks.
pub(super) type SpecBlocks = (String, Vec<Block>);

/// A living architecture: its path and its elements.
pub(super) type LivingArchitecture = (String, Architecture);

/// An intake file, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct IntakeFile {
    pub path: String,
    pub read: intake::Read,
}

/// A context's folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ContextDir {
    pub spec: Loaded<SpecBlocks>,
    pub architecture: Loaded<LivingArchitecture>,
    pub screens: Vec<IntakeFile>,
    pub sources: Vec<IntakeFile>,
    pub images: BTreeSet<String>,
}

/// An open change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChangeDir {
    /// The folder, ending in `/`.
    pub folder: String,
    pub deltas: Loaded<Deltas>,
    /// Whether the folder has a `proposal.md`, read or not: it decides the lane.
    pub has_proposal: bool,
    pub design: Loaded<Design>,
    /// The paths of the files of the change that were read.
    pub files: Vec<String>,
}

/// A hidden scenario, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct HiddenFile {
    pub path: String,
    pub ids: Vec<IdAt>,
}

/// What the walk learned about the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Store {
    pub readme: Readme,
    pub contexts: BTreeMap<ContextName, ContextDir>,
    pub changes: BTreeMap<KebabName, ChangeDir>,
    pub archived: BTreeSet<ReqId>,
    /// Whether every archived `deltas.md` was read.
    pub archive_complete: bool,
    /// The element ids that the `design.md` of an archived change uses, REMOVED included.
    pub archived_elements: BTreeSet<ElementId>,
    /// Whether every archived `design.md` was read.
    pub archive_designs_complete: bool,
    /// Whether the walk reached every folder: it did not when the entry limit stopped it
    /// (SPEC904), and then every rule that concludes that something is absent is undecided.
    pub complete: bool,
    pub hidden: Vec<HiddenFile>,
    pub open_markers: BTreeMap<String, Vec<NonZeroU32>>,
}

/// The result of the walk.
#[derive(Debug)]
pub(super) struct Surveyed {
    pub store: Store,
    pub findings: Vec<Finding>,
    pub files_read: usize,
}

struct Survey<'s, S> {
    source: &'s mut S,
    scenarios: bool,
    remaining: usize,
    halted: bool,
    probes: BTreeMap<SafeRelPath, Presence>,
    out: Surveyed,
}

/// Walks the store of `source`. The hidden scenarios are listed and read only when `scenarios`.
pub(super) fn survey(source: &mut impl SpecSource, scenarios: bool) -> Result<Surveyed, LintError> {
    let mut walk = Survey {
        source,
        scenarios,
        remaining: MAX_ENTRIES,
        halted: false,
        probes: BTreeMap::new(),
        out: Surveyed {
            store: Store {
                readme: Readme::Missing,
                contexts: BTreeMap::new(),
                changes: BTreeMap::new(),
                archived: BTreeSet::new(),
                archive_complete: true,
                archived_elements: BTreeSet::new(),
                archive_designs_complete: true,
                complete: true,
                hidden: Vec::new(),
                open_markers: BTreeMap::new(),
            },
            findings: Vec::new(),
            files_read: 0,
        },
    };
    walk.root()?;
    Ok(walk.out)
}

/// The longest link target that is looked at, in bytes: the `PATH_MAX` of Linux. A longer one names
/// nothing, and is not resolved or looked up (SPEC150).
const MAX_TARGET: usize = 4096;

/// The longest name of a file or folder that is looked at, in bytes: the `NAME_MAX` of Linux and
/// macOS. A link with a longer segment names nothing (SPEC150) and is not looked up, so the operating
/// system is not asked a question it can only answer with an error.
const MAX_NAME: usize = 255;

/// Where a link points; a target longer than [`MAX_TARGET`] points nowhere inside the repository.
fn resolve_within_limit(folder: &str, target: &str) -> Target {
    if target.len() > MAX_TARGET {
        Target::Outside
    } else {
        resolve(folder, target)
    }
}

/// A file named `.gitkeep`, which every folder of the store ignores.
fn is_keep(entry: &ListedEntry) -> bool {
    entry.name == ".gitkeep" && entry.kind == EntryKind::File
}

fn whole(rule: Rule, message: &'static str) -> Problem {
    Problem::whole(rule, Message::new(message))
}

impl<S: SpecSource> Survey<'_, S> {
    fn push(&mut self, path: &str, problem: Problem) {
        self.out.findings.push(Finding::new(path, problem));
    }

    fn push_all(&mut self, path: &str, problems: Vec<Problem>) {
        for problem in problems {
            self.push(path, problem);
        }
    }

    fn stray(&mut self, path: &str, kind: EntryKind) {
        let shown = if kind == EntryKind::Folder {
            format!("{path}/")
        } else {
            path.to_owned()
        };
        self.push(
            &shown,
            whole(Rule::StoreLayout, "not part of the spec store layout"),
        );
    }

    fn link(&mut self, path: &str) {
        self.push(
            path,
            whole(Rule::Link, "a link; the spec commands do not follow links"),
        );
    }

    fn halt(&mut self) {
        self.halted = true;
        self.out.store.complete = false;
        self.push(
            "specs/",
            whole(
                Rule::TooManyEntries,
                "more than 10000 entries; the rest is not read",
            ),
        );
    }

    /// The entries of `folder`, by name; none once the entry limit is past.
    fn entries(&mut self, folder: &str) -> Result<Vec<ListedEntry>, LintError> {
        if self.halted {
            return Ok(Vec::new());
        }
        let Ok(folder) = SafeRelPath::try_from(folder) else {
            return Ok(Vec::new());
        };
        match self.source.list(&folder, self.remaining)? {
            Listing::Entries(mut found) => {
                found.sort_by(|a, b| a.name.cmp(&b.name));
                self.remaining = self.remaining.saturating_sub(found.len());
                Ok(found)
            }
            Listing::TooMany => {
                self.halt();
                Ok(Vec::new())
            }
            Listing::Missing | Listing::NotAFolder(_) => Ok(Vec::new()),
        }
    }

    /// The entries of the folder at `path`, when the entry is one.
    fn folder(&mut self, path: &str, kind: EntryKind) -> Result<Vec<ListedEntry>, LintError> {
        match kind {
            EntryKind::Folder => self.entries(path),
            EntryKind::Link => {
                self.link(path);
                Ok(Vec::new())
            }
            EntryKind::File | EntryKind::Other => {
                self.stray(path, kind);
                Ok(Vec::new())
            }
        }
    }

    /// The text of the file at `path`, when the entry is a file that can be read.
    fn file(&mut self, path: &str, kind: EntryKind) -> Result<Option<String>, LintError> {
        match kind {
            EntryKind::Link => {
                self.link(path);
                Ok(None)
            }
            EntryKind::Folder | EntryKind::Other => {
                self.stray(path, kind);
                Ok(None)
            }
            EntryKind::File => {
                if self.halted {
                    return Ok(None);
                }
                let Ok(file) = SafeRelPath::try_from(path) else {
                    return Ok(None);
                };
                match self.source.read(&file)? {
                    Contents::Text(text) => {
                        self.out.files_read = self.out.files_read.saturating_add(1);
                        Ok(Some(text))
                    }
                    Contents::Link => {
                        self.link(path);
                        Ok(None)
                    }
                    Contents::TooLarge => {
                        self.push(path, whole(Rule::TooLarge, "larger than 1 MiB; not read"));
                        Ok(None)
                    }
                    Contents::NotUtf8 => {
                        self.push(path, whole(Rule::NotUtf8, "not valid UTF-8; not read"));
                        Ok(None)
                    }
                    Contents::NotRegular | Contents::Missing => Ok(None),
                }
            }
        }
    }

    /// A file that is listed and never opened, an image: whether it is a regular file.
    fn listed_file(&mut self, path: &str, kind: EntryKind) -> bool {
        match kind {
            EntryKind::File => true,
            EntryKind::Link => {
                self.link(path);
                false
            }
            EntryKind::Folder | EntryKind::Other => {
                self.stray(path, kind);
                false
            }
        }
    }

    /// The markers of a file: each one that is not well formed is SPEC120, and the open ones are
    /// kept for the summary and for the gates.
    fn markers(&mut self, path: &str, lines: &[Line<'_>]) {
        let mut found = scan_markers(lines);
        // The lines are in order, so one finding for each line is what is left after this.
        found.malformed.dedup();
        found.malformed.iter().for_each(|line| {
            self.push(
                path,
                Problem::at(
                    *line,
                    Rule::MarkerForm,
                    Message::new("a clarification marker needs a question and a register id"),
                ),
            );
        });
        if !found.open.is_empty() {
            self.out
                .store
                .open_markers
                .insert(path.to_owned(), found.open);
        }
    }

    /// The links of a file: SPEC151 for one into the hidden scenarios from outside them, SPEC150
    /// for one that names nothing inside the repository.
    fn links(
        &mut self,
        path: &str,
        lines: &[Line<'_>],
        inside_hidden: bool,
    ) -> Result<(), LintError> {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        for line in unfenced(lines) {
            // At most one finding of each rule for a line, as the findings are produced, so the
            // memory used does not grow with the number of links on a line.
            let mut hidden_shown = false;
            let mut broken_shown = false;
            for target in link_targets(line.text) {
                let broken = match resolve_within_limit(folder, target) {
                    Target::Root => false,
                    Target::Outside => true,
                    Target::Inside(inside) if is_hidden(&inside) && !inside_hidden => {
                        if hidden_shown {
                            continue;
                        }
                        hidden_shown = true;
                        self.push(
                            path,
                            Problem::at(
                                line.number,
                                Rule::HiddenLink,
                                Message::new("a link into the hidden scenarios"),
                            ),
                        );
                        false
                    }
                    Target::Inside(inside)
                        if inside.segments().any(|name| name.len() > MAX_NAME) =>
                    {
                        true
                    }
                    Target::Inside(inside) => {
                        !broken_shown && self.look(inside)? == Presence::Absent
                    }
                };
                if broken && !broken_shown {
                    broken_shown = true;
                    self.push(
                        path,
                        Problem::at(
                            line.number,
                            Rule::LinkTarget,
                            Message::new(
                                "the link does not name a file or folder in the repository",
                            ),
                        ),
                    );
                }
            }
        }
        Ok(())
    }

    fn look(&mut self, path: SafeRelPath) -> Result<Presence, LintError> {
        if let Some(known) = self.probes.get(&path) {
            return Ok(*known);
        }
        let found = self.source.look(&path)?;
        self.probes.insert(path, found);
        Ok(found)
    }

    /// Markers and links of a file that is read for its rules.
    fn scan(
        &mut self,
        path: &str,
        lines: &[Line<'_>],
        markers: bool,
        inside_hidden: bool,
    ) -> Result<(), LintError> {
        if markers {
            self.markers(path, lines);
        }
        self.links(path, lines, inside_hidden)
    }

    fn root(&mut self) -> Result<(), LintError> {
        let specs = SafeRelPath::try_from("specs").map_err(|_invalid| {
            LintError::Unreadable(SourceFailure {
                path: "specs".to_owned(),
                kind: std::io::ErrorKind::InvalidInput,
            })
        })?;
        let listing = self.source.list(&specs, self.remaining)?;
        let found = match listing {
            Listing::Missing => {
                self.readme_missing();
                return Ok(());
            }
            Listing::NotAFolder(EntryKind::Link) => {
                self.link("specs");
                return Ok(());
            }
            Listing::NotAFolder(kind) => {
                self.stray("specs", kind);
                return Ok(());
            }
            Listing::TooMany => {
                self.halt();
                return Ok(());
            }
            Listing::Entries(mut found) => {
                found.sort_by(|a, b| a.name.cmp(&b.name));
                self.remaining = self.remaining.saturating_sub(found.len());
                found
            }
        };
        let has_readme = found.iter().any(|entry| entry.name == "README.md");
        for entry in &found {
            if self.halted {
                break;
            }
            let path = format!("specs/{}", entry.name);
            match (in_specs(&entry.name), entry.kind) {
                (InSpecs::Keep, EntryKind::File) => {}
                (InSpecs::Readme, kind) => self.readme(&path, kind)?,
                (InSpecs::Scenarios, kind) => {
                    if self.scenarios {
                        self.scenarios_folder(&path, kind)?;
                    }
                }
                (InSpecs::Changes, kind) => self.changes(&path, kind)?,
                (InSpecs::Archive, kind) => self.archive(&path, kind)?,
                (InSpecs::Context(context), kind) => self.context(&path, &context, kind)?,
                (InSpecs::Keep | InSpecs::Stray, kind) => self.stray(&path, kind),
            }
        }
        if !has_readme {
            self.readme_missing();
        }
        Ok(())
    }

    fn readme_missing(&mut self) {
        self.push(
            "specs/README.md",
            whole(Rule::ContextTable, "the file is missing"),
        );
    }

    fn readme(&mut self, path: &str, kind: EntryKind) -> Result<(), LintError> {
        self.out.store.readme = Readme::Unread;
        if let Some(text) = self.file(path, kind)? {
            let found = lines(&text);
            let (contexts, problems) = readme::read(&found);
            self.push_all(path, problems);
            self.scan(path, &found, false, false)?;
            self.out.store.readme = Readme::Read(contexts);
        }
        Ok(())
    }

    fn context(
        &mut self,
        path: &str,
        context: &ContextName,
        kind: EntryKind,
    ) -> Result<(), LintError> {
        let entries = self.folder(path, kind)?;
        if kind != EntryKind::Folder {
            return Ok(());
        }
        let mut dir = ContextDir {
            spec: Loaded::Absent,
            architecture: Loaded::Absent,
            screens: Vec::new(),
            sources: Vec::new(),
            images: BTreeSet::new(),
        };
        for entry in &entries {
            if self.halted {
                break;
            }
            let entry_path = format!("{path}/{}", entry.name);
            match (in_context(&entry.name), entry.kind) {
                (InContext::Keep, EntryKind::File) => {}
                (InContext::Spec, kind) => {
                    dir.spec = Loaded::Unread;
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let found = lines(&text);
                        let read = read_spec(&found);
                        self.push_all(&entry_path, read.problems);
                        self.scan(&entry_path, &found, true, false)?;
                        dir.spec = Loaded::Read((entry_path, read.blocks));
                    }
                }
                (InContext::Architecture, kind) => {
                    dir.architecture = Loaded::Unread;
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let scanned = scan_lines(&text, Some(Bounded::ElementsSection));
                        let read = read_architecture(&scanned);
                        self.push_all(&entry_path, read.problems);
                        self.scan(&entry_path, &scanned.lines, true, false)?;
                        dir.architecture = Loaded::Read((entry_path, read.architecture));
                    }
                }
                (InContext::Screens, kind) => self.screens(&entry_path, kind, &mut dir)?,
                (InContext::Sources, kind) => self.sources(&entry_path, kind, &mut dir)?,
                (InContext::Keep | InContext::Stray, kind) => self.stray(&entry_path, kind),
            }
        }
        self.out.store.contexts.insert(context.clone(), dir);
        Ok(())
    }

    fn screens(
        &mut self,
        path: &str,
        kind: EntryKind,
        dir: &mut ContextDir,
    ) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            let entry_path = format!("{path}/{}", entry.name);
            match (in_screens(&entry.name), entry.kind) {
                (InScreens::Keep, EntryKind::File) => {}
                (InScreens::Images, kind) => self.images(&entry_path, kind, dir)?,
                (InScreens::Screen(screen), kind) => {
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let found = lines(&text);
                        let read = intake::read(&found, Kind::Screen(&screen));
                        self.scan(&entry_path, &found, true, false)?;
                        dir.screens.push(self.intake(entry_path, read));
                    }
                }
                (InScreens::Keep | InScreens::Stray, kind) => self.stray(&entry_path, kind),
            }
        }
        Ok(())
    }

    fn images(
        &mut self,
        path: &str,
        kind: EntryKind,
        dir: &mut ContextDir,
    ) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            let entry_path = format!("{path}/{}", entry.name);
            if entry.name == ".gitkeep" && entry.kind == EntryKind::File {
                continue;
            }
            if is_image_name(&entry.name) {
                if self.listed_file(&entry_path, entry.kind) {
                    dir.images.insert(entry.name.clone());
                }
            } else {
                self.stray(&entry_path, entry.kind);
            }
        }
        Ok(())
    }

    fn sources(
        &mut self,
        path: &str,
        kind: EntryKind,
        dir: &mut ContextDir,
    ) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            let entry_path = format!("{path}/{}", entry.name);
            match (source_file(&entry.name), entry.name.as_str(), entry.kind) {
                (_, ".gitkeep", EntryKind::File) => {}
                (Some(id), _, kind) => {
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let found = lines(&text);
                        let read = intake::read(&found, Kind::Source(&id));
                        self.scan(&entry_path, &found, true, false)?;
                        dir.sources.push(self.intake(entry_path, read));
                    }
                }
                (None, _, kind) => self.stray(&entry_path, kind),
            }
        }
        Ok(())
    }

    /// An intake file's own problems are kept with its path; its ids go to the store.
    fn intake(&mut self, path: String, mut read: intake::Read) -> IntakeFile {
        let problems = std::mem::take(&mut read.problems);
        self.push_all(&path, problems);
        IntakeFile { path, read }
    }

    fn changes(&mut self, path: &str, kind: EntryKind) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            if is_keep(&entry) {
                continue;
            }
            let entry_path = format!("{path}/{}", entry.name);
            match KebabName::try_from(entry.name.as_str()) {
                Ok(change) => self.change(&entry_path, &change, entry.kind)?,
                Err(_) => self.stray(&entry_path, entry.kind),
            }
        }
        Ok(())
    }

    fn change(&mut self, path: &str, change: &KebabName, kind: EntryKind) -> Result<(), LintError> {
        let entries = self.folder(path, kind)?;
        if kind != EntryKind::Folder {
            return Ok(());
        }
        let folder = format!("{path}/");
        let has_proposal = entries.iter().any(|entry| entry.name == "proposal.md");
        let mut dir = ChangeDir {
            folder: folder.clone(),
            deltas: Loaded::Absent,
            has_proposal,
            design: Loaded::Absent,
            files: Vec::new(),
        };
        for entry in &entries {
            if self.halted {
                break;
            }
            let entry_path = format!("{path}/{}", entry.name);
            match (in_change(&entry.name), entry.kind) {
                (InChange::Keep, EntryKind::File) => {}
                (InChange::Deltas, kind) => {
                    dir.deltas = Loaded::Unread;
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let found = lines(&text);
                        let read = read_deltas(&found, change, has_proposal);
                        self.push_all(&entry_path, read.problems);
                        self.scan(&entry_path, &found, true, false)?;
                        dir.files.push(entry_path);
                        dir.deltas = Loaded::Read(read.deltas);
                    }
                }
                (InChange::Proposal, kind) => {
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let found = lines(&text);
                        self.push_all(&entry_path, read_proposal(&found, change));
                        self.scan(&entry_path, &found, true, false)?;
                        dir.files.push(entry_path);
                    }
                }
                (InChange::Design, kind) => {
                    dir.design = Loaded::Unread;
                    if let Some(text) = self.file(&entry_path, kind)? {
                        let scanned = scan_lines(&text, Some(Bounded::DesignSections));
                        let read = read_design(&scanned, change);
                        self.push_all(&entry_path, read.problems);
                        self.scan(&entry_path, &scanned.lines, true, false)?;
                        dir.files.push(entry_path);
                        dir.design = Loaded::Read(read.design);
                    }
                }
                (InChange::Keep | InChange::Stray, kind) => self.stray(&entry_path, kind),
            }
        }
        if dir.deltas == Loaded::Absent && !self.halted {
            self.push(
                &folder,
                whole(Rule::ChangeFiles, "the change has no deltas.md"),
            );
        }
        self.out.store.changes.insert(change.clone(), dir);
        Ok(())
    }

    fn archive(&mut self, path: &str, kind: EntryKind) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            if is_keep(&entry) {
                continue;
            }
            let entry_path = format!("{path}/{}", entry.name);
            if archive_folder(&entry.name).is_none() {
                self.stray(&entry_path, entry.kind);
                continue;
            }
            let files = self.folder(&entry_path, entry.kind)?;
            for file in &files {
                if self.halted {
                    break;
                }
                let file_path = format!("{entry_path}/{}", file.name);
                match (in_change(&file.name), file.kind) {
                    (InChange::Keep, EntryKind::File) => {}
                    (InChange::Deltas, kind) => match self.file(&file_path, kind)? {
                        Some(text) => self.used_ids(&text),
                        None => self.out.store.archive_complete = false,
                    },
                    (InChange::Design, kind) => match self.file(&file_path, kind)? {
                        Some(text) => self.used_elements(&text),
                        None => self.out.store.archive_designs_complete = false,
                    },
                    (InChange::Proposal, kind) => {
                        if !self.listed_file(&file_path, kind) {
                            self.out.store.archive_complete = false;
                        }
                    }
                    (InChange::Keep | InChange::Stray, kind) => self.stray(&file_path, kind),
                }
            }
        }
        Ok(())
    }

    /// The ids of the requirement headings of an archived `deltas.md`, which lint reads for
    /// nothing else.
    fn used_ids(&mut self, text: &str) {
        let found = lines(text);
        let ids = unfenced(&found)
            .filter_map(|line| heading(line.text).filter(|found| found.level == 3))
            .filter_map(|found| found.text.split(' ').next().map(read_id))
            .filter_map(|read| match read {
                IdText::Id(id) => Some(id),
                IdText::Broken | IdText::NotAnId => None,
            });
        self.out.store.archived.extend(ids);
    }

    /// The element ids of the headings of an archived `design.md`, which lint reads for nothing
    /// else.
    fn used_elements(&mut self, text: &str) {
        let scanned = scan_lines(text, Some(Bounded::DesignSections));
        let ids = unfenced(&scanned.lines)
            .filter_map(|line| heading(line.text).filter(|found| found.level == 3))
            .filter_map(|found| found.text.split(' ').next().map(read_element_id))
            .filter_map(|read| match read {
                IdText::Id(id) => Some(id),
                IdText::Broken | IdText::NotAnId => None,
            });
        self.out.store.archived_elements.extend(ids);
    }

    fn scenarios_folder(&mut self, path: &str, kind: EntryKind) -> Result<(), LintError> {
        for entry in self.folder(path, kind)? {
            if self.halted {
                break;
            }
            if is_keep(&entry) {
                continue;
            }
            let entry_path = format!("{path}/{}", entry.name);
            if ContextName::try_from(entry.name.as_str()).is_err() {
                self.stray(&entry_path, entry.kind);
                continue;
            }
            for file in self.folder(&entry_path, entry.kind)? {
                if self.halted {
                    break;
                }
                let file_path = format!("{entry_path}/{}", file.name);
                match (scenario_file(&file.name), file.name.as_str(), file.kind) {
                    (_, ".gitkeep", EntryKind::File) => {}
                    (Some(name), _, kind) => {
                        if let Some(text) = self.file(&file_path, kind)? {
                            let found = lines(&text);
                            let read = scenario_file::read(&found, &name);
                            self.push_all(&file_path, read.problems);
                            self.scan(&file_path, &found, true, true)?;
                            self.out.store.hidden.push(HiddenFile {
                                path: file_path,
                                ids: read.ids,
                            });
                        }
                    }
                    (None, _, kind) => self.stray(&file_path, kind),
                }
            }
        }
        Ok(())
    }
}
