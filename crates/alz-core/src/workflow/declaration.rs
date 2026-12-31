//! The `workflow` section of one layer's `layer.yaml` (spec §7.15 "The section"), read into
//! validated values. A layer's declaration says what that layer wrote, before any merge: a list is
//! the edit the layer wrote and a scalar is the value it set. Every error names its field by key
//! path and never holds the value.

use std::collections::BTreeMap;

use crate::item::{AgentName, refine_edit, written_edit};
use crate::merge::ListEdit;
use crate::schema::{
    Checked, SchemaError, SchemaErrors, all, refine, require, unknown_fields, zip, zip3,
};
use crate::untrusted_text::has_control_or_format;
use crate::workflow::edits::Edits;
use crate::workflow::gate::{Gate, Measure};
use crate::workflow::percent::Percent;
use crate::workflow::refusal::{Limit, WorkflowRefusal};
use crate::workflow::setting::{LockedPath, Setting};
use crate::yaml::Node;
use crate::yaml::fields::{KeyPath, Section};

/// The fields the section knows.
const FIELDS: [&str; 6] = [
    "gates",
    "hidden_scenarios",
    "edits",
    "review",
    "locked",
    "overrides",
];

/// The most characters of an override's reason.
const REASON_LONGEST: usize = 500;

/// A list of agent names as a layer wrote it.
pub type AgentEdit = ListEdit<AgentName>;

/// What a layer wrote for one gate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GateDeclaration {
    agents: Option<AgentEdit>,
    checks: Option<AgentEdit>,
    owner: Option<bool>,
    coverage: BTreeMap<Measure, Percent>,
}

impl GateDeclaration {
    /// The edit of `agents`, when the layer wrote it.
    #[must_use]
    pub const fn agents(&self) -> Option<&AgentEdit> {
        self.agents.as_ref()
    }

    /// The edit of `checks`, when the layer wrote it.
    #[must_use]
    pub const fn checks(&self) -> Option<&AgentEdit> {
        self.checks.as_ref()
    }

    /// The value of `owner`, when the layer wrote it.
    #[must_use]
    pub const fn owner(&self) -> Option<bool> {
        self.owner
    }

    /// The thresholds the layer wrote, by measure.
    #[must_use]
    pub const fn coverage(&self) -> &BTreeMap<Measure, Percent> {
        &self.coverage
    }
}

/// What a layer wrote under `hidden_scenarios`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HiddenDeclaration {
    readers: Option<AgentEdit>,
    main_session: Option<bool>,
}

impl HiddenDeclaration {
    /// The edit of `readers`, when the layer wrote it.
    #[must_use]
    pub const fn readers(&self) -> Option<&AgentEdit> {
        self.readers.as_ref()
    }

    /// The value of `main_session`, when the layer wrote it.
    #[must_use]
    pub const fn main_session(&self) -> Option<bool> {
        self.main_session
    }
}

/// An entry of `overrides`: the setting it names, at its index in the list. The reason is checked
/// and dropped, since alz never prints it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OverrideEntry {
    setting: Setting,
    index: usize,
}

impl OverrideEntry {
    /// The setting the entry names.
    #[must_use]
    pub const fn setting(&self) -> Setting {
        self.setting
    }

    /// The entry's place in the layer's `overrides`, counted from 0.
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }
}

/// The `workflow` section of one layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkflowDeclaration {
    gates: BTreeMap<Gate, GateDeclaration>,
    hidden: HiddenDeclaration,
    edits: Option<Edits>,
    locked: Vec<LockedPath>,
    overrides: Vec<OverrideEntry>,
}

impl WorkflowDeclaration {
    /// What the layer wrote for `gate`, `None` when it wrote nothing for it.
    #[must_use]
    pub fn gate(&self, gate: Gate) -> Option<&GateDeclaration> {
        self.gates.get(&gate)
    }

    /// What the layer wrote under `hidden_scenarios`.
    #[must_use]
    pub const fn hidden(&self) -> &HiddenDeclaration {
        &self.hidden
    }

    /// The `edits` value, when the layer wrote it.
    #[must_use]
    pub const fn edits(&self) -> Option<Edits> {
        self.edits
    }

    /// The paths the layer locks.
    #[must_use]
    pub fn locked(&self) -> &[LockedPath] {
        &self.locked
    }

    /// The layer's override entries, in the order written.
    #[must_use]
    pub fn overrides(&self) -> &[OverrideEntry] {
        &self.overrides
    }

    /// Whether the layer set a key of `gates`, `hidden_scenarios` or `edits`: the part of the
    /// workflow that takes effect when some layer does (§7.15 "Two parts").
    #[must_use]
    pub fn sets_gates_part(&self) -> bool {
        self.edits.is_some()
            || self.hidden.readers.is_some()
            || self.hidden.main_session.is_some()
            || self.gates.values().any(|gate| {
                gate.agents.is_some()
                    || gate.checks.is_some()
                    || gate.owner.is_some()
                    || !gate.coverage.is_empty()
            })
    }

    /// Reads the section at `path`.
    ///
    /// # Errors
    ///
    /// Every problem of the section at once, in document order. No error holds a value.
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        let section = Section::new(node, path).map_err(SchemaErrors::from)?;
        zip3(
            zip(
                unknown_fields(&section, &FIELDS),
                gates(&section).map(Option::unwrap_or_default),
            ),
            zip3(
                hidden(&section).map(Option::unwrap_or_default),
                refine::<Edits>(&section, "edits"),
                review(&section),
            ),
            zip(locked(&section), overrides(&section)),
        )
        .map(
            |(((), gates), (hidden, edits, ()), (locked, overrides))| Self {
                gates,
                hidden,
                edits,
                locked,
                overrides,
            },
        )
    }
}

/// The error for a list written with more entries than `limit` allows, at the field.
fn too_many(section: &Section<'_>, field: &'static str, limit: Limit) -> SchemaErrors {
    SchemaError::refused(
        section.field_path(field),
        WorkflowRefusal::TooMany(limit).into(),
        section.node(field).map_or(section.at(), Node::at),
    )
    .into()
}

/// The list of agent names at `field` as an edit, at most 32 items as written. A bare list
/// replaces; `+[..]`, `-[..]` and `[..]` edit, as an overlay's lists do (§7.2).
fn agent_edit(section: &Section<'_>, field: &'static str) -> Checked<Option<AgentEdit>> {
    let written: usize = written_edit(section, field).map_or(0, |edit| {
        edit.segments()
            .iter()
            .map(|segment| segment.items().len())
            .sum()
    });
    let within = if written > Limit::Agents.max() {
        Err(too_many(section, field, Limit::Agents))
    } else {
        Ok(())
    };
    zip(refine_edit(section, field, ListEdit::Replace), within).map(|(edit, ())| edit)
}

/// The coverage thresholds the gate takes, at `coverage`.
fn coverage(gate: Gate, section: &Section<'_>) -> Checked<BTreeMap<Measure, Percent>> {
    section.node("coverage").map_or_else(
        || Ok(BTreeMap::new()),
        |node| {
            let coverage =
                Section::new(node, section.field_path("coverage")).map_err(SchemaErrors::from)?;
            let known: Vec<&str> = gate.measures().iter().map(|measure| measure.id()).collect();
            zip(
                unknown_fields(&coverage, &known),
                all(gate.measures().iter().map(|measure| {
                    coverage
                        .whole_number(measure.id())
                        .map_err(SchemaErrors::from)
                        .and_then(|number| {
                            number
                                .map(|number| {
                                    Percent::try_from(number)
                                        .map(|percent| (*measure, percent))
                                        .map_err(|refusal| {
                                            SchemaError::refused(
                                                coverage.field_path(measure.id()),
                                                refusal.into(),
                                                coverage
                                                    .node(measure.id())
                                                    .map_or(coverage.at(), Node::at),
                                            )
                                            .into()
                                        })
                                })
                                .transpose()
                        })
                })),
            )
            .map(|((), found)| found.into_iter().flatten().collect())
        },
    )
}

fn gate_declaration(gate: Gate, node: &Node, path: KeyPath) -> Checked<GateDeclaration> {
    let section = Section::new(node, path).map_err(SchemaErrors::from)?;
    zip3(
        zip(
            unknown_fields(&section, &["agents", "checks", "owner", "coverage"]),
            zip(
                agent_edit(&section, "agents"),
                agent_edit(&section, "checks"),
            ),
        ),
        section.boolean("owner").map_err(SchemaErrors::from),
        coverage(gate, &section),
    )
    .map(
        |(((), (agents, checks)), owner, coverage)| GateDeclaration {
            agents,
            checks,
            owner,
            coverage,
        },
    )
}

/// `gates`: a mapping whose keys are gate ids. `None` when it is absent.
fn gates(section: &Section<'_>) -> Checked<Option<BTreeMap<Gate, GateDeclaration>>> {
    section
        .node("gates")
        .map(|node| {
            let gates =
                Section::new(node, section.field_path("gates")).map_err(SchemaErrors::from)?;
            let ids: Vec<&str> = Gate::ALL.iter().map(|gate| gate.id()).collect();
            zip(
                unknown_fields(&gates, &ids),
                all(Gate::ALL.into_iter().filter_map(|gate| {
                    gates.node(gate.id()).map(|node| {
                        gate_declaration(gate, node, gates.field_path(gate.id()))
                            .map(|declaration| (gate, declaration))
                    })
                })),
            )
            .map(|((), found)| found.into_iter().collect())
        })
        .transpose()
}

/// `hidden_scenarios`, `None` when it is absent.
fn hidden(section: &Section<'_>) -> Checked<Option<HiddenDeclaration>> {
    section
        .node("hidden_scenarios")
        .map(|node| {
            let hidden = Section::new(node, section.field_path("hidden_scenarios"))
                .map_err(SchemaErrors::from)?;
            zip3(
                unknown_fields(&hidden, &["readers", "main_session"]),
                agent_edit(&hidden, "readers"),
                hidden.boolean("main_session").map_err(SchemaErrors::from),
            )
            .map(|((), readers, main_session)| HiddenDeclaration {
                readers,
                main_session,
            })
        })
        .transpose()
}

/// `review` is a key of the section, and its schema is not read by this version (§7.15 "Review").
fn review(section: &Section<'_>) -> Checked<()> {
    section.node("review").map_or(Ok(()), |node| {
        Err(SchemaError::refused(
            section.field_path("review"),
            WorkflowRefusal::ReviewNotRead.into(),
            node.at(),
        )
        .into())
    })
}

/// `locked`: at most 64 key paths.
fn locked(section: &Section<'_>) -> Checked<Vec<LockedPath>> {
    let items = section.items("locked").map_err(SchemaErrors::from)?;
    items.map_or_else(
        || Ok(Vec::new()),
        |items| {
            if items.len() > Limit::Locked.max() {
                return Err(too_many(section, "locked", Limit::Locked));
            }
            all(items.into_iter().map(|(path, node)| {
                let text = Section::text_of(node, path.clone()).map_err(SchemaErrors::from)?;
                LockedPath::try_from(text).map_err(|refusal| {
                    SchemaErrors::from(SchemaError::refused(path, refusal.into(), node.at()))
                })
            }))
        },
    )
}

/// The reason of an override entry: checked and dropped, since alz never prints it.
fn reason(entry: &Section<'_>) -> Checked<()> {
    let at = entry.node("reason").map_or(entry.at(), Node::at);
    entry
        .text("reason")
        .map_err(SchemaErrors::from)?
        .map_or_else(
            || Err(SchemaError::missing(entry.field_path("reason"), entry.at()).into()),
            |text| {
                let plain = !text.trim().is_empty()
                    && text.chars().count() <= REASON_LONGEST
                    && !has_control_or_format(text);
                if plain {
                    Ok(())
                } else {
                    Err(SchemaError::refused(
                        entry.field_path("reason"),
                        WorkflowRefusal::Reason.into(),
                        at,
                    )
                    .into())
                }
            },
        )
}

/// One entry of `overrides`: the setting and its index. The key's position is kept for the report
/// of a key that an earlier entry names.
fn override_entry(
    index: usize,
    path: KeyPath,
    node: &Node,
) -> Checked<(OverrideEntry, KeyPath, crate::diagnostic::Position)> {
    let entry = Section::new(node, path).map_err(SchemaErrors::from)?;
    zip3(
        unknown_fields(&entry, &["key", "reason"]),
        require::<Setting>(&entry, "key"),
        reason(&entry),
    )
    .map(|((), setting, ())| {
        (
            OverrideEntry { setting, index },
            entry.field_path("key"),
            entry.node("key").map_or(entry.at(), Node::at),
        )
    })
}

/// `overrides`: at most 64 entries, no key path twice.
fn overrides(section: &Section<'_>) -> Checked<Vec<OverrideEntry>> {
    let items = section.items("overrides").map_err(SchemaErrors::from)?;
    items.map_or_else(
        || Ok(Vec::new()),
        |items| {
            if items.len() > Limit::Overrides.max() {
                return Err(too_many(section, "overrides", Limit::Overrides));
            }
            let entries = all(items
                .into_iter()
                .enumerate()
                .map(|(index, (path, node))| override_entry(index, path, node)))?;
            let repeated = entries
                .iter()
                .enumerate()
                .filter(|(place, (entry, _, _))| {
                    entries
                        .iter()
                        .take(*place)
                        .any(|(earlier, _, _)| earlier.setting == entry.setting)
                })
                .map(|(_, (_, path, at))| {
                    SchemaError::refused(
                        path.clone(),
                        WorkflowRefusal::OverrideRepeated.into(),
                        *at,
                    )
                });
            SchemaErrors::from_vec(repeated.collect()).map_or_else(
                || Ok(entries.iter().map(|(entry, _, _)| *entry).collect()),
                Err,
            )
        },
    )
}
