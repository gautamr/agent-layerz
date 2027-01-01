//! The rules that compare design files with the rest of the store (spec §9.6 "Design", "Elements",
//! "The living architecture", "Gates", "Read limits"): SPEC136, SPEC170 to SPEC175 and SPEC181 to
//! SPEC184. They run on the models the walk kept, never on text.
//!
//! A file that was not read leaves the rules that need it undecided: they do not run. Each id is
//! looked up in an ordered set or map built once, so the work grows with the number of ids and not
//! with their square.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::cross::{Definitions, known, specs_complete};
use crate::spec::finding::{Finding, Problem};
use crate::spec::lane::{Lane, lane};
use crate::spec::model::{Citation, Deltas, Design, Element, Section};
use crate::spec::names::{ContextName, ElementId, KebabName, ReqId};
use crate::spec::readme::Contexts;
use crate::spec::rule::Rule;
use crate::spec::survey::{ChangeDir, Loaded, Store};
use crate::untrusted_text::Stripped;
use crate::workflow::Gate;

fn req(id: &ReqId) -> MessagePart {
    MessagePart::printable(id)
}

fn element(id: &ElementId) -> MessagePart {
    MessagePart::printable(id)
}

fn at(path: &str, line: NonZeroU32, rule: Rule, message: Message) -> Finding {
    Finding::new(path, Problem::at(line, rule, message))
}

/// Whether every living architecture that exists was read, and the walk reached its end.
fn architectures_complete(store: &Store) -> bool {
    store.complete
        && store
            .contexts
            .values()
            .all(|dir| dir.architecture != Loaded::Unread)
}

/// Whether every `design.md` of an open change and of an archived change that exists was read.
fn designs_complete(store: &Store) -> bool {
    store.archive_designs_complete
        && store
            .changes
            .values()
            .all(|change| change.design != Loaded::Unread)
}

/// The elements of the living architectures that were read, with the context, the file and the
/// context's order.
fn living(store: &Store) -> impl Iterator<Item = (&ContextName, &str, &Element)> + '_ {
    store.contexts.iter().flat_map(|(context, dir)| {
        let elements: &[Element] = match &dir.architecture {
            Loaded::Read((_, architecture)) => &architecture.elements,
            Loaded::Absent | Loaded::Unread => &[],
        };
        let path = match &dir.architecture {
            Loaded::Read((path, _)) => path.as_str(),
            Loaded::Absent | Loaded::Unread => "",
        };
        elements.iter().map(move |found| (context, path, found))
    })
}

fn design_of(dir: &ChangeDir) -> Option<&Design> {
    match &dir.design {
        Loaded::Read(design) => Some(design),
        Loaded::Absent | Loaded::Unread => None,
    }
}

fn deltas_of(dir: &ChangeDir) -> Option<&Deltas> {
    match &dir.deltas {
        Loaded::Read(deltas) => Some(deltas),
        Loaded::Absent | Loaded::Unread => None,
    }
}

/// The ids that `citations` list, in order.
fn cited(citations: &[Citation]) -> impl Iterator<Item = (NonZeroU32, &ReqId)> + '_ {
    citations
        .iter()
        .flat_map(|citation| citation.ids.iter().map(|id| (citation.line, id)))
}

/// The first id of each citation line that `verdict` faults, with what it says: at most one for a
/// line, so what is kept does not grow with what one line holds.
fn offending<'a, T>(
    citations: &'a [Citation],
    verdict: impl Fn(&ReqId) -> Option<T> + 'a,
) -> impl Iterator<Item = (NonZeroU32, &'a ReqId, T)> + 'a {
    citations.iter().filter_map(move |citation| {
        citation
            .ids
            .iter()
            .find_map(|id| verdict(id).map(|said| (citation.line, id, said)))
    })
}

/// The rules of the living architectures alone: SPEC181, SPEC183 and the citations of SPEC175.
fn living_architectures(store: &Store, defined: &Definitions) -> Vec<Finding> {
    let contexts = known(store);
    let decided_twice = architectures_complete(store);
    let decided_citations = specs_complete(store);
    let mut first: BTreeMap<&ElementId, (&str, NonZeroU32)> = BTreeMap::new();
    let mut found = Vec::new();
    for (context, path, held) in living(store) {
        if let Some(contexts) = contexts
            && contexts.prefix_of(context) != Some(held.id.prefix())
        {
            found.push(at(
                path,
                held.line,
                Rule::ElementPrefix,
                Message::new(element(&held.id))
                    .then(" does not have the prefix of the context ")
                    .then(MessagePart::printable(context)),
            ));
        }
        match first.get(&held.id) {
            Some((first_path, first_line)) => {
                if decided_twice {
                    found.push(at(
                        path,
                        held.line,
                        Rule::ElementDefinedTwice,
                        Message::new(element(&held.id))
                            .then(" is defined twice; first at ")
                            .then(Stripped::from_untrusted(first_path))
                            .then(":")
                            .then(first_line.get()),
                    ));
                }
            }
            None => {
                first.insert(&held.id, (path, held.line));
            }
        }
        if decided_citations {
            found.extend(
                offending(&held.citations, |id| {
                    (!defined.contains_key(id)).then_some(())
                })
                .map(|(line, id, ())| {
                    at(
                        path,
                        line,
                        Rule::ElementCitation,
                        Message::new(req(id)).then(" is not defined by a living spec"),
                    )
                }),
            );
        }
    }
    found
}

/// The ids of the living architecture of each context, for the contexts whose file was read; a
/// context without the file has none.
fn living_by_context(store: &Store) -> BTreeMap<&ContextName, BTreeSet<&ElementId>> {
    store
        .contexts
        .iter()
        .map(|(context, dir)| {
            let ids = match &dir.architecture {
                Loaded::Read((_, architecture)) => {
                    architecture.elements.iter().map(|held| &held.id).collect()
                }
                Loaded::Absent | Loaded::Unread => BTreeSet::new(),
            };
            (context, ids)
        })
        .collect()
}

/// What the rules of one `design.md` look up in the other files, built once for the whole store.
struct Lookups<'s> {
    store: &'s Store,
    defined: &'s Definitions,
    contexts: Option<&'s Contexts>,
    /// The ids of the living architecture of each context.
    by_context: BTreeMap<&'s ContextName, BTreeSet<&'s ElementId>>,
    living_ids: BTreeSet<&'s ElementId>,
    /// The changes whose design holds each element id.
    held_by: BTreeMap<&'s ElementId, BTreeSet<&'s KebabName>>,
    /// What the store read completely, asked once for the whole store.
    complete: Complete,
}

/// Whether the files that a group of rules needs were all read; each answer walks the store, so it
/// is computed once and not for each element.
#[derive(Clone, Copy)]
struct Complete {
    specs: bool,
    architectures: bool,
    designs: bool,
}

/// What a change's `deltas.md` says about requirement ids.
struct Touched<'s> {
    all: BTreeSet<&'s ReqId>,
    added: BTreeSet<&'s ReqId>,
    removed: BTreeSet<&'s ReqId>,
}

fn touched(deltas: &Deltas) -> Touched<'_> {
    let ids = |wanted: fn(Section) -> bool| {
        deltas
            .blocks
            .iter()
            .filter(|(section, _)| wanted(*section))
            .map(|(_, block)| &block.id)
            .collect::<BTreeSet<_>>()
    };
    Touched {
        all: ids(|_| true),
        added: ids(|section| matches!(section, Section::Added)),
        removed: ids(|section| matches!(section, Section::Removed)),
    }
}

impl<'s> Lookups<'s> {
    fn new(store: &'s Store, defined: &'s Definitions) -> Self {
        let held_by = store
            .changes
            .iter()
            .filter_map(|(change, dir)| design_of(dir).map(|design| (change, design)))
            .flat_map(|(change, design)| {
                design
                    .elements
                    .iter()
                    .map(move |(_, held)| (&held.id, change))
            })
            .fold(BTreeMap::new(), |mut held, (id, change)| {
                held.entry(id).or_insert_with(BTreeSet::new).insert(change);
                held
            });
        Self {
            store,
            defined,
            contexts: known(store),
            by_context: living_by_context(store),
            living_ids: living(store).map(|(_, _, held)| &held.id).collect(),
            held_by,
            complete: Complete {
                specs: specs_complete(store),
                architectures: architectures_complete(store),
                designs: designs_complete(store),
            },
        }
    }

    /// Whether a change other than `change` holds the element id in its design.
    fn held_elsewhere(&self, id: &ElementId, change: &KebabName) -> bool {
        self.held_by
            .get(id)
            .is_some_and(|changes| changes.iter().any(|other| *other != change))
    }

    /// SPEC183, SPEC182 and SPEC184 of one element of a design.
    fn element(
        &self,
        change: &KebabName,
        path: &str,
        section: Section,
        held: &Element,
    ) -> Vec<Finding> {
        let context = self
            .contexts
            .and_then(|contexts| contexts.context_of(held.id.prefix()));
        let prefix = (self.contexts.is_some() && context.is_none()).then(|| {
            at(
                path,
                held.line,
                Rule::ElementPrefix,
                Message::new(element(&held.id)).then(" does not have the prefix of any context"),
            )
        });
        let used = match section {
            Section::Added => {
                let elsewhere = self.living_ids.contains(&held.id)
                    || self.store.archived_elements.contains(&held.id)
                    || self.held_elsewhere(&held.id, change);
                (self.complete.architectures && self.complete.designs && elsewhere).then(|| {
                    at(
                        path,
                        held.line,
                        Rule::ElementReused,
                        Message::new(element(&held.id))
                            .then(" is used already; an id is never reused"),
                    )
                })
            }
            Section::Modified | Section::Removed => context
                .filter(|context| {
                    self.complete.architectures
                        && !self
                            .by_context
                            .get(context)
                            .is_some_and(|ids| ids.contains(&held.id))
                })
                .map(|context| {
                    at(
                        path,
                        held.line,
                        Rule::ElementTarget,
                        Message::new(element(&held.id))
                            .then(" is not in specs/")
                            .then(MessagePart::printable(context))
                            .then("/architecture.md"),
                    )
                }),
        };
        prefix.into_iter().chain(used).collect()
    }

    /// SPEC175 of the `Addresses:` lines of one ADDED or MODIFIED element: a requirement that the
    /// change removes, or that no living spec defines and the change does not add.
    fn citations(&self, path: &str, held: &Element, touched: &Touched<'_>) -> Vec<Finding> {
        offending(&held.citations, |id| {
            if touched.removed.contains(id) {
                Some(" is removed by this change, and the element outlives it")
            } else if !self.defined.contains_key(id) && !touched.added.contains(id) {
                Some(" is not defined by a living spec or added by this change")
            } else {
                None
            }
        })
        .map(|(line, id, rest)| {
            at(
                path,
                line,
                Rule::ElementCitation,
                Message::new(req(id)).then(rest),
            )
        })
        .collect()
    }

    /// Every rule of one open change's `design.md` that needs other files.
    fn design(&self, change: &KebabName, dir: &ChangeDir, design: &Design) -> Vec<Finding> {
        let path = dir.folder.clone() + "design.md";
        let touched = deltas_of(dir).map(touched);
        let prose = touched
            .iter()
            .filter(|_| self.store.complete)
            .flat_map(|touched| {
                offending(&design.prose, |id| {
                    (!touched.all.contains(id)).then_some(())
                })
                .map(|(line, id, ())| {
                    at(
                        &path,
                        line,
                        Rule::ProseCitation,
                        Message::new(req(id)).then(" is not a requirement of this change"),
                    )
                })
            });
        let elements = design.elements.iter().flat_map(|(section, held)| {
            let own = self.element(change, &path, *section, held);
            let citations = touched
                .iter()
                .filter(|_| self.complete.specs && *section != Section::Removed)
                .flat_map(|touched| self.citations(&path, held, touched));
            own.into_iter().chain(citations).collect::<Vec<_>>()
        });
        prose.chain(elements).collect()
    }
}

/// The rules of the `design.md` of each open change that need other files: SPEC172, SPEC175,
/// SPEC182, SPEC183 and SPEC184.
fn change_designs(store: &Store, defined: &Definitions) -> Vec<Finding> {
    let lookups = Lookups::new(store, defined);
    store
        .changes
        .iter()
        .filter_map(|(change, dir)| design_of(dir).map(|design| (change, dir, design)))
        .flat_map(|(change, dir, design)| lookups.design(change, dir, design))
        .collect()
}

/// Every rule that compares design files, except the gate's.
pub(super) fn compare_designs(store: &Store, defined: &Definitions) -> Vec<Finding> {
    living_architectures(store, defined)
        .into_iter()
        .chain(change_designs(store, defined))
        .collect()
}

/// The lane of a change, when it can be told: a `deltas.md` that was not read leaves it open unless
/// the change has a `proposal.md`, which puts it on the full lane whatever `deltas.md` holds. A
/// `deltas.md` that is absent counts only when the walk reached the end, because a walk that
/// stopped did not look in the folder.
fn lane_of(dir: &ChangeDir, complete: bool) -> Option<Lane> {
    match (&dir.deltas, dir.has_proposal) {
        (Loaded::Read(deltas), has_proposal) => Some(lane(has_proposal, deltas)),
        (Loaded::Absent, _) => complete.then_some(Lane::Full),
        (Loaded::Unread, true) => Some(Lane::Full),
        (Loaded::Unread, false) => None,
    }
}

/// SPEC136: a change without `proposal.md` that is not on the fast lane, from the spec gate on. A
/// change without `deltas.md` is not on it either, when the walk reached the end to say so.
fn fast_lane(dir: &ChangeDir, complete: bool) -> Option<Finding> {
    let breaks = match (&dir.deltas, dir.has_proposal) {
        (Loaded::Read(deltas), false) => lane(false, deltas) == Lane::Full,
        (Loaded::Absent, false) => complete,
        (Loaded::Read(_) | Loaded::Absent | Loaded::Unread, true) | (Loaded::Unread, false) => {
            false
        }
    };
    breaks.then(|| {
        Finding::new(
            &(dir.folder.clone() + "deltas.md"),
            Problem::whole(
                Rule::FastLane,
                Message::new(
                    "the fast lane takes one added or modified requirement and a Board line; write a proposal.md",
                ),
            ),
        )
    })
}

/// SPEC170: a change that is not on the fast lane and has no `design.md`. A walk that stopped did
/// not look in every folder, so an absence is known only when it reached the end.
fn design_missing(dir: &ChangeDir, complete: bool) -> Option<Finding> {
    (complete && lane_of(dir, complete) == Some(Lane::Full) && dir.design == Loaded::Absent).then(
        || {
            Finding::new(
                &(dir.folder.clone() + "design.md"),
                Problem::whole(
                    Rule::DesignMissing,
                    Message::new("the design gate needs design.md"),
                ),
            )
        },
    )
}

/// SPEC173: an ADDED or MODIFIED requirement that no `Addresses:` line of the design names.
fn unaddressed(dir: &ChangeDir) -> Vec<Finding> {
    let (Some(deltas), Some(design)) = (deltas_of(dir), design_of(dir)) else {
        return Vec::new();
    };
    let path = dir.folder.clone() + "deltas.md";
    let named: BTreeSet<&ReqId> = cited(&design.prose)
        .chain(
            design
                .elements
                .iter()
                .flat_map(|(_, held)| cited(&held.citations)),
        )
        .map(|(_, id)| id)
        .collect();
    deltas
        .blocks
        .iter()
        .filter(|(section, block)| {
            matches!(section, Section::Added | Section::Modified) && !named.contains(&block.id)
        })
        .map(|(_, block)| {
            at(
                &path,
                block.line,
                Rule::RequirementUnaddressed,
                Message::new(req(&block.id)).then(" is not addressed by design.md"),
            )
        })
        .collect()
}

/// SPEC174: a requirement the change removes that an element of a living architecture addresses,
/// while the change's design leaves that element.
fn removed_but_addressed(store: &Store, dir: &ChangeDir) -> Vec<Finding> {
    if !architectures_complete(store) || dir.design == Loaded::Unread {
        return Vec::new();
    }
    let Some(deltas) = deltas_of(dir) else {
        return Vec::new();
    };
    let path = dir.folder.clone() + "deltas.md";
    let leaves: BTreeSet<&ElementId> = design_of(dir)
        .into_iter()
        .flat_map(|design| {
            design
                .elements
                .iter()
                .filter(|(section, _)| matches!(section, Section::Modified | Section::Removed))
                .map(|(_, held)| &held.id)
        })
        .collect();
    // The first element that addresses each requirement and that the design does not touch.
    let addressing: BTreeMap<&ReqId, &ElementId> = living(store)
        .filter(|(_, _, held)| !leaves.contains(&held.id))
        .flat_map(|(_, _, held)| cited(&held.citations).map(move |(_, id)| (id, &held.id)))
        .fold(BTreeMap::new(), |mut first, (id, held)| {
            first.entry(id).or_insert(held);
            first
        });
    deltas
        .blocks
        .iter()
        .filter(|(section, _)| matches!(section, Section::Removed))
        .filter_map(|(_, block)| {
            addressing.get(&block.id).map(|held| {
                at(
                    &path,
                    block.line,
                    Rule::RemovedStillAddressed,
                    Message::new(req(&block.id))
                        .then(" is removed and ")
                        .then(element(held))
                        .then(" still addresses it; modify or remove the element in design.md"),
                )
            })
        })
        .collect()
}

/// The design rules of a gate for one change: SPEC136 from the spec gate on; SPEC170, SPEC173 and
/// SPEC174 from the design gate on.
pub(super) fn gate_rules(store: &Store, change: &KebabName, gate: Gate) -> Vec<Finding> {
    let Some(dir) = store.changes.get(change) else {
        return Vec::new();
    };
    let spec = (gate >= Gate::Spec)
        .then(|| fast_lane(dir, store.complete))
        .flatten();
    let design: Vec<Finding> = if gate >= Gate::Design {
        design_missing(dir, store.complete)
            .into_iter()
            .chain(unaddressed(dir))
            .chain(removed_but_addressed(store, dir))
            .collect()
    } else {
        Vec::new()
    };
    spec.into_iter().chain(design).collect()
}
