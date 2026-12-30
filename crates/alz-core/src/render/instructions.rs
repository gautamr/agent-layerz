//! `AGENTS.md` (spec §7.1, §7.12): the composed instructions of the stack, with its generated
//! header (§4.3). `CLAUDE.md` is the Claude adapter's file (§8.1), not the core's.
//!
//! `AGENTS.md` is the header, then one `## <Kind>: <name>` heading for each run of blocks of one
//! layer with the blocks under it, then the Project memory section when the manifest sets `memory`
//! (§7.14), then the Workflow section when a layer sets a key of the workflow's gates part (§7.15
//! "Rendering"), then the Commits section of the commit identity rule (§7.12): the named identity that
//! won, or the rule that each person commits under their own. The text is composed from the merged
//! model and the project store alone, and the same inputs give the same bytes. Both budgets count the whole text, the Commits section included.

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message};
use crate::identity::CommitIdentity;
use crate::layer::LayerName;
use crate::memory::MemoryStore;
use crate::merge::{CommitRule, InstructionBlock, Merged, Origin, Traced};
use crate::render::header::{SourceRef, Sources, html_header};
use crate::render::sources::refs_of;
use crate::render::tree::OutputPath;
use crate::stack::Budgets;
use crate::workflow::EffectiveWorkflow;

/// The path of the composed instructions.
const AGENTS_MD: &str = "AGENTS.md";
/// The separator of the parts of a composed file.
const PART_SEPARATOR: &str = "\n\n";

/// The path of `AGENTS.md`.
///
/// # Panics
///
/// Never: the literal is a safe relative path, which the tests show.
#[must_use]
pub fn agents_md_path() -> OutputPath {
    OutputPath::try_from(AGENTS_MD).expect("AGENTS.md is a safe relative path")
}

/// The composed `AGENTS.md`: the header, the blocks of every layer and the Commits section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentsMd(String);

impl AgentsMd {
    /// Composes `AGENTS.md` from the blocks and the commit identity of `merged`, and the project
    /// memory section when `store` is set.
    ///
    /// # Errors
    ///
    /// An error `layer` for each source of the header that holds a control or format character
    /// or `-->`, which would end the header's comment (§4.3).
    pub fn compose(merged: &Merged, store: Option<&MemoryStore>) -> Result<Self, Diagnostics> {
        let rule = merged.commit_rule();
        let origins = distinct(
            merged
                .instructions()
                .iter()
                .map(|block| block.value().origin())
                .chain(merged.workflow().contributors())
                .chain(rule.origin()),
        );
        refs_of(origins).map(|refs| {
            let mut refs = refs.into_iter();
            let sources = refs.next().map_or_else(
                || Sources::single(SourceRef::NoInstructions),
                |first| Sources::new(first, refs),
            );
            let header = html_header(&sources);
            let blocks = blocks_text(merged.instructions());
            let memory = store.map(memory_section);
            let workflow = workflow_section(merged.workflow());
            let section = commits_section(&rule);
            Self(finish(
                std::iter::once(header)
                    .chain(blocks)
                    .chain(memory)
                    .chain(workflow)
                    .chain(section),
            ))
        })
    }

    /// The text.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.0
    }

    /// The text, handed over.
    #[must_use]
    pub fn into_text(self) -> String {
        self.0
    }

    /// The error `budget` for each limit the text is over (§7.1): lines are the line feeds it
    /// holds, bytes its UTF-8 length.
    #[must_use]
    pub fn budget_problems(&self, budgets: &Budgets) -> Diagnostics {
        let lines = count(self.0.matches('\n').count());
        let bytes = count(self.0.len());
        let over_lines = budgets
            .instructions_max_lines()
            .filter(|max| lines > *max)
            .map(|max| {
                Message::new("AGENTS.md has ")
                    .then(lines)
                    .then(" lines; instructions_max_lines is ")
                    .then(max)
                    .then(". Move long standards into skills")
            });
        let over_bytes = Some(budgets.instructions_max_bytes())
            .filter(|max| bytes > *max)
            .map(|max| {
                Message::new("AGENTS.md is ")
                    .then(bytes)
                    .then(" bytes; instructions_max_bytes is ")
                    .then(max)
            });
        over_lines
            .into_iter()
            .chain(over_bytes)
            .map(|message| Diagnostic::error(Code::Budget, None, message))
            .collect()
    }
}

/// The origins with each one once, at its first place: one layer's `layer.yaml` may be the
/// origin of both the workflow and the commit identity, and the header names it once.
fn distinct<'a>(origins: impl IntoIterator<Item = &'a Origin>) -> Vec<&'a Origin> {
    origins.into_iter().fold(Vec::new(), |mut kept, origin| {
        if !kept.contains(&origin) {
            kept.push(origin);
        }
        kept
    })
}

/// The parts joined by blank lines, ending with one line feed.
fn finish(parts: impl IntoIterator<Item = String>) -> String {
    format!(
        "{}\n",
        parts.into_iter().collect::<Vec<_>>().join(PART_SEPARATOR)
    )
}

/// A count as the budgets are: a saturating `u64`.
fn count(number: usize) -> u64 {
    u64::try_from(number).unwrap_or(u64::MAX)
}

/// The text of the blocks: the heading of a layer before the first block of each run of its
/// blocks, then the block's text.
fn blocks_text(blocks: &[Traced<InstructionBlock>]) -> Vec<String> {
    blocks
        .iter()
        .map(Traced::value)
        .fold((Vec::new(), None), |(parts, current), block| {
            let heading = block.heading();
            let parts = parts
                .into_iter()
                .chain((current != Some(heading)).then(|| heading.to_string()))
                .chain([block.body().to_owned()])
                .collect();
            (parts, Some(heading))
        })
        .0
}

/// The Project memory section (§7.14 "Wiring each target"): one line that names the store and its
/// `handoff/latest.md`, so an agent whose hooks do not run still finds them.
fn memory_section(store: &MemoryStore) -> String {
    [
        "## Project memory".to_owned(),
        String::new(),
        format!(
            "Project memory is kept outside this repository, in `{}`; the latest handoff is `{}`.",
            store.path(),
            store.latest_handoff()
        ),
    ]
    .join("\n")
}

/// The Workflow section (§7.15 "Rendering"), `None` when no layer sets a key of the gates part.
fn workflow_section(workflow: &EffectiveWorkflow) -> Option<String> {
    workflow.section()
}

/// The Commits section of `rule` (§7.12), `None` when no layer declares a commit identity.
fn commits_section(rule: &CommitRule<'_>) -> Option<String> {
    match rule {
        CommitRule::None => None,
        CommitRule::Named { origin, identity } => Some(named_section(origin.layer(), identity)),
        CommitRule::EachPerson { origin } => Some(each_person_section(origin.layer())),
    }
}

/// The Commits section for the identity `layer` names.
fn named_section(layer: &LayerName, identity: &CommitIdentity) -> String {
    [
        "## Commits".to_owned(),
        String::new(),
        format!(
            "- Author and committer of every commit made in a local clone: `{} <{}>` (declared by layer `{layer}`). This repository's local git config sets it; never change `user.name` or `user.email`, and never commit locally under a CI, bot or shared identity.",
            identity.name().as_str(),
            identity.email().as_str()
        ),
        "- A commit made by an agent ends with a `Co-Authored-By:` trailer that names the agent. Use the trailer your tool adds; if it adds none, write one.".to_owned(),
        "- If `git var GIT_AUTHOR_IDENT` shows another identity, do not commit; report it.".to_owned(),
        "- Bots that commit on the hosting service, such as release or CI bots, are exempt from this rule.".to_owned(),
    ]
    .join("\n")
}

/// The Commits section for the rule that each person commits under their own identity, declared by
/// `layer`: it names no person and asks for no identity check.
fn each_person_section(layer: &LayerName) -> String {
    [
        "## Commits".to_owned(),
        String::new(),
        format!(
            "- Several people commit in this repository (declared by layer `{layer}`), each under their own git identity: a commit made in a local clone is authored and committed by the person who works in that clone, as that person's git config sets it. Never change `user.name` or `user.email`, and never commit locally under a CI, bot or shared identity."
        ),
        "- A commit made by an agent ends with a `Co-Authored-By:` trailer that names the agent. Use the trailer your tool adds; if it adds none, write one.".to_owned(),
        "- Bots that commit on the hosting service, such as release or CI bots, are exempt from this rule.".to_owned(),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests;
