//! The rules that compare files (spec §9.6): ids defined twice or reused, prefixes, the targets of
//! MODIFIED and REMOVED, the ids intake files and hidden scenarios name, the contexts of the
//! README against the folders, state images and the gate rules. They run on the models the walk
//! kept, never on text.
//!
//! A file that was not read leaves the rules that need it undecided: they do not run.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use crate::diagnostic::{Message, MessagePart};
use crate::spec::design_rules::{compare_designs, gate_rules as design_gate_rules};
use crate::spec::finding::{Finding, Problem};
use crate::spec::model::{Block, Section};
use crate::spec::names::{ContextName, KebabName, ReqId};
use crate::spec::readme::Contexts;
use crate::spec::rule::Rule;
use crate::spec::survey::{ContextDir, Loaded, Readme, Store};
use crate::workflow::Gate;

const README: &str = "specs/README.md";

fn printable(id: &ReqId) -> MessagePart {
    MessagePart::printable(id)
}

/// Where the first definition of each living id is.
pub(super) type Definitions = BTreeMap<ReqId, (String, NonZeroU32)>;

fn living(store: &Store) -> impl Iterator<Item = (&ContextName, &String, &Block)> + '_ {
    store
        .contexts
        .iter()
        .flat_map(|(context, dir)| match &dir.spec {
            Loaded::Read((path, blocks)) => blocks
                .iter()
                .map(|block| (context, path, block))
                .collect::<Vec<_>>(),
            Loaded::Absent | Loaded::Unread => Vec::new(),
        })
}

pub(super) fn known(store: &Store) -> Option<&Contexts> {
    match &store.readme {
        Readme::Read(contexts @ Contexts::Known(_)) => Some(contexts),
        Readme::Read(Contexts::Unknown) | Readme::Missing | Readme::Unread => None,
    }
}

/// Whether every living spec that exists was read.
pub(super) fn specs_complete(store: &Store) -> bool {
    store.complete
        && store
            .contexts
            .values()
            .all(|dir| dir.spec != Loaded::Unread)
}

/// Whether every `deltas.md` that exists was read.
fn deltas_complete(store: &Store) -> bool {
    store.complete
        && store
            .changes
            .values()
            .all(|change| change.deltas != Loaded::Unread)
        && store.archive_complete
}

/// The contexts of the README against the folders (SPEC101).
fn contexts_and_folders(store: &Store) -> Vec<Finding> {
    if !store.complete {
        return Vec::new();
    }
    let Some(Contexts::Known(rows)) = (match &store.readme {
        Readme::Read(contexts) => Some(contexts),
        Readme::Missing | Readme::Unread => None,
    }) else {
        return Vec::new();
    };
    let without_folder = rows
        .iter()
        .filter(|row| !store.contexts.contains_key(&row.context))
        .map(|row| {
            Finding::new(
                README,
                Problem::at(
                    row.line,
                    Rule::ContextTable,
                    Message::new("the context ")
                        .then(MessagePart::printable(&row.context))
                        .then(" has no folder"),
                ),
            )
        });
    let without_row = store
        .contexts
        .keys()
        .filter(|context| !rows.has_context(context))
        .map(|context| {
            Finding::new(
                &format!("specs/{context}/"),
                Problem::whole(
                    Rule::ContextTable,
                    Message::new("the folder has no row in specs/README.md"),
                ),
            )
        });
    without_folder.chain(without_row).collect()
}

/// SPEC111 and SPEC113 of the living specs; the definitions that remain.
fn living_ids(store: &Store) -> (Definitions, Vec<Finding>) {
    let contexts = known(store);
    living(store).fold(
        (Definitions::new(), Vec::new()),
        |(mut defined, mut findings), (context, path, block)| {
            if let Some(contexts) = contexts
                && contexts.prefix_of(context) != Some(block.id.prefix())
            {
                findings.push(Finding::new(
                    path,
                    Problem::at(
                        block.line,
                        Rule::IdPrefix,
                        Message::new(printable(&block.id))
                            .then(" does not have the prefix of the context ")
                            .then(MessagePart::printable(context)),
                    ),
                ));
            }
            match defined.get(&block.id) {
                Some((first_path, first_line)) => findings.push(Finding::new(
                    path,
                    Problem::at(
                        block.line,
                        Rule::IdDefinedTwice,
                        Message::new(printable(&block.id))
                            .then(" is defined twice; first at ")
                            .then(crate::untrusted_text::Stripped::from_untrusted(first_path))
                            .then(":")
                            .then(first_line.get()),
                    ),
                )),
                None => {
                    defined.insert(block.id.clone(), (path.clone(), block.line));
                }
            }
            (defined, findings)
        },
    )
}

/// The deltas of the open changes: SPEC112, SPEC113 and SPEC131.
fn delta_ids(store: &Store, defined: &Definitions) -> Vec<Finding> {
    let contexts = known(store);
    let blocks = |change: &KebabName| -> &[(Section, Block)] {
        match store.changes.get(change).map(|dir| &dir.deltas) {
            Some(Loaded::Read(deltas)) => &deltas.blocks,
            Some(Loaded::Absent | Loaded::Unread) | None => &[],
        }
    };
    let specs_decided = specs_complete(store);
    let can_decide_use = specs_decided && deltas_complete(store);
    // The changes that hold each id, and the ids of each living spec, built once.
    let held_by: BTreeMap<&ReqId, BTreeSet<&KebabName>> = store
        .changes
        .keys()
        .flat_map(|change| {
            blocks(change)
                .iter()
                .map(move |(_, held)| (&held.id, change))
        })
        .fold(BTreeMap::new(), |mut held, (id, change)| {
            held.entry(id).or_default().insert(change);
            held
        });
    let living_by_context: BTreeMap<&ContextName, BTreeSet<&ReqId>> = store
        .contexts
        .iter()
        .filter_map(|(context, dir)| match &dir.spec {
            Loaded::Read((_, blocks)) => Some((context, blocks.iter().map(|b| &b.id).collect())),
            Loaded::Absent | Loaded::Unread => None,
        })
        .collect();
    store
        .changes
        .iter()
        .flat_map(|(change, dir)| {
            let path = dir.folder.clone() + "deltas.md";
            let held_by = &held_by;
            let living_by_context = &living_by_context;
            blocks(change)
                .iter()
                .flat_map(move |(section, block)| {
                    let mut found = Vec::new();
                    let at =
                        |rule, message| Finding::new(&path, Problem::at(block.line, rule, message));
                    let context =
                        contexts.and_then(|contexts| contexts.context_of(block.id.prefix()));
                    if contexts.is_some() && context.is_none() {
                        found.push(at(
                            Rule::IdPrefix,
                            Message::new(printable(&block.id))
                                .then(" does not have the prefix of any context"),
                        ));
                    }
                    match section {
                        Section::Added => {
                            let used_elsewhere = defined.contains_key(&block.id)
                                || store.archived.contains(&block.id)
                                || held_by.get(&block.id).is_some_and(|changes| {
                                    changes.iter().any(|other| *other != change)
                                });
                            if can_decide_use && used_elsewhere {
                                found.push(at(
                                    Rule::IdReused,
                                    Message::new(printable(&block.id))
                                        .then(" is used already; an id is never reused"),
                                ));
                            }
                        }
                        Section::Modified | Section::Removed => {
                            if let Some(context) = context
                                && specs_decided
                                && !living_by_context
                                    .get(context)
                                    .is_some_and(|ids| ids.contains(&block.id))
                            {
                                found.push(at(
                                    Rule::DeltaTarget,
                                    Message::new(printable(&block.id))
                                        .then(" is not in specs/")
                                        .then(MessagePart::printable(context))
                                        .then("/spec.md"),
                                ));
                            }
                        }
                    }
                    found
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The ids that a living spec, or the ADDED or MODIFIED section of an open change, defines.
fn defined_ids(store: &Store, defined: &Definitions) -> BTreeSet<ReqId> {
    defined
        .keys()
        .cloned()
        .chain(store.changes.values().flat_map(|dir| {
            match &dir.deltas {
                Loaded::Read(deltas) => deltas
                    .blocks
                    .iter()
                    .filter(|(section, _)| matches!(section, Section::Added | Section::Modified))
                    .map(|(_, block)| block.id.clone())
                    .collect::<Vec<_>>(),
                Loaded::Absent | Loaded::Unread => Vec::new(),
            }
        }))
        .collect()
}

/// SPEC144 and SPEC147 of the intake files, and SPEC144 of the hidden scenarios.
fn intake_and_hidden(store: &Store, defined: &Definitions) -> Vec<Finding> {
    let decided = specs_complete(store) && deltas_complete(store);
    let known_ids = defined_ids(store, defined);
    let undefined = |path: &str, ids: &[crate::spec::model::IdAt]| -> Vec<Finding> {
        if !decided {
            return Vec::new();
        }
        ids.iter()
            .filter(|named| !known_ids.contains(&named.id))
            .map(|named| {
                Finding::new(
                    path,
                    Problem::at(
                        named.line,
                        Rule::IdNotDefined,
                        Message::new(printable(&named.id)).then(" is not defined"),
                    ),
                )
            })
            .collect()
    };
    let intake = store.contexts.values().flat_map(|dir: &ContextDir| {
        dir.screens
            .iter()
            .chain(&dir.sources)
            .flat_map(|file| {
                let missing = file
                    .read
                    .images
                    .iter()
                    .filter(|_| store.complete)
                    .filter(|image| !dir.images.contains(&image.name))
                    .map(|image| {
                        Finding::new(
                            &file.path,
                            Problem::at(
                                image.line,
                                Rule::StateImage,
                                Message::new(crate::untrusted_text::Stripped::from_untrusted(
                                    &image.name,
                                ))
                                .then(" is not in screens/png/"),
                            ),
                        )
                    });
                undefined(&file.path, &file.read.ids)
                    .into_iter()
                    .chain(missing)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    });
    let hidden = store
        .hidden
        .iter()
        .flat_map(|file| undefined(&file.path, &file.ids));
    intake.chain(hidden).collect()
}

/// The rules of a gate for one change (spec §9.6 "Gates"): from `spec` on, an open marker in the
/// change's files (SPEC121) and `needs requirement` in the intake of a context it touches
/// (SPEC146).
pub(super) fn gate_rules(store: &Store, change: &KebabName, gate: Gate) -> Vec<Finding> {
    if gate < Gate::Spec {
        return Vec::new();
    }
    let Some(dir) = store.changes.get(change) else {
        return Vec::new();
    };
    let open = dir.files.iter().flat_map(|path| {
        store
            .open_markers
            .get(path)
            .into_iter()
            .flatten()
            .map(|line| {
                Finding::new(
                    path,
                    Problem::at(
                        *line,
                        Rule::OpenMarker,
                        Message::new("an open clarification marker; the spec gate needs none"),
                    ),
                )
            })
    });
    let touched: BTreeSet<&ContextName> = match (&dir.deltas, known(store)) {
        (Loaded::Read(deltas), Some(contexts)) => deltas
            .blocks
            .iter()
            .filter_map(|(_, block)| contexts.context_of(block.id.prefix()))
            .collect(),
        _ => BTreeSet::new(),
    };
    let needs = touched
        .into_iter()
        .filter_map(|context| store.contexts.get(context))
        .flat_map(|context| context.screens.iter().chain(&context.sources))
        .flat_map(|file| {
            file.read.needs_requirement.iter().map(|line| {
                Finding::new(
                    &file.path,
                    Problem::at(
                        *line,
                        Rule::NeedsRequirement,
                        Message::new("needs requirement is left; the spec gate maps every item"),
                    ),
                )
            })
        });
    open.chain(needs)
        .chain(design_gate_rules(store, change, gate))
        .collect()
}

/// Every rule that compares files, except the gate's.
pub(super) fn compare(store: &Store) -> Vec<Finding> {
    let (defined, living_findings) = living_ids(store);
    contexts_and_folders(store)
        .into_iter()
        .chain(living_findings)
        .chain(delta_ids(store, &defined))
        .chain(intake_and_hidden(store, &defined))
        .chain(compare_designs(store, &defined))
        .collect()
}
