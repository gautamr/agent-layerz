//! The effective workflow of a stack (spec §7.15 "Defaults", "Merging", "Locks", "Two parts"):
//! each setting's value with the layer that set it, the locks and the overrides. Layers are
//! absorbed in stack order, most general first. The fold is pure, every collection is ordered, and
//! so the same layers always give the same value.

use std::collections::BTreeMap;

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message, MessagePart, Where};
use crate::item::AgentName;
use crate::layer::LayerName;
use crate::merge::{OrderedSet, Origin};
use crate::untrusted_text::Stripped;
use crate::workflow::declaration::{
    AgentEdit, GateDeclaration, OverrideEntry, WorkflowDeclaration,
};
use crate::workflow::edits::Edits;
use crate::workflow::gate::{Gate, Measure};
use crate::workflow::percent::Percent;
use crate::workflow::setting::{LockedPath, Setting};
use crate::workflow::strength::{
    Direction, MainSessionReads, OwnerApproval, Readers, Staffing, Strength,
};

/// A setting's value and the `layer.yaml` that set it, `None` while the value is the default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell<T> {
    value: T,
    set_by: Option<Origin>,
}

impl<T> Cell<T> {
    fn default_of(value: T) -> Self {
        Self {
            value,
            set_by: None,
        }
    }

    /// The value.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// The `layer.yaml` of the layer that set the value, `None` when it is the default.
    #[must_use]
    pub const fn set_by(&self) -> Option<&Origin> {
        self.set_by.as_ref()
    }
}

/// The settings of one gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateCells {
    agents: Cell<Staffing>,
    checks: Cell<Staffing>,
    owner: Cell<OwnerApproval>,
    coverage: BTreeMap<Measure, Cell<Percent>>,
}

impl GateCells {
    fn defaults(gate: Gate) -> Self {
        Self {
            agents: Cell::default_of(Staffing::default()),
            checks: Cell::default_of(Staffing::default()),
            owner: Cell::default_of(OwnerApproval(gate.owner_default())),
            coverage: gate
                .measures()
                .iter()
                .map(|measure| (*measure, Cell::default_of(Percent::FULL)))
                .collect(),
        }
    }

    /// The agents that work in the gate's phase.
    #[must_use]
    pub fn agents(&self) -> &[AgentName] {
        self.agents.value.0.as_slice()
    }

    /// The agents that review the phase's work in a fresh context.
    #[must_use]
    pub fn checks(&self) -> &[AgentName] {
        self.checks.value.0.as_slice()
    }

    /// Whether the gate needs the owner's approval.
    #[must_use]
    pub const fn owner(&self) -> bool {
        self.owner.value.0
    }

    /// The coverage thresholds the gate takes, in measure order.
    pub fn coverage(&self) -> impl Iterator<Item = (Measure, Percent)> + '_ {
        self.coverage
            .iter()
            .map(|(measure, cell)| (*measure, cell.value))
    }
}

/// A lock: the path and the layer that locked it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Lock {
    path: LockedPath,
    origin: Origin,
}

/// An override that a layer used to weaken a setting.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Applied {
    setting: Setting,
    origin: Origin,
}

/// The effective workflow after some layers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveWorkflow {
    gates: BTreeMap<Gate, GateCells>,
    readers: Cell<Readers>,
    main_session: Cell<MainSessionReads>,
    edits: Cell<Edits>,
    locks: Vec<Lock>,
    overrides: Vec<Applied>,
    contributors: Vec<Origin>,
}

impl Default for EffectiveWorkflow {
    /// No layer has set anything: every setting has its default.
    fn default() -> Self {
        Self {
            gates: Gate::ALL
                .into_iter()
                .map(|gate| (gate, GateCells::defaults(gate)))
                .collect(),
            readers: Cell::default_of(Readers::default()),
            main_session: Cell::default_of(MainSessionReads(false)),
            edits: Cell::default_of(Edits::Warn),
            locks: Vec::new(),
            overrides: Vec::new(),
            contributors: Vec::new(),
        }
    }
}

/// What one layer is doing to the workflow: who it is and what the layers before it locked.
struct Turn<'a> {
    origin: &'a Origin,
    locks: &'a [Lock],
    listed: &'a [OverrideEntry],
}

impl Turn<'_> {
    fn layer(&self) -> &LayerName {
        self.origin.layer()
    }

    fn lock_of(&self, setting: Setting) -> Option<&Lock> {
        self.locks.iter().find(|lock| lock.path.covers(setting))
    }

    fn lists(&self, setting: Setting) -> bool {
        self.listed.iter().any(|entry| entry.setting() == setting)
    }
}

/// What deciding one setting found: the problems, and whether an override entry was used or a
/// lock stopped the change.
struct Verdict {
    found: Diagnostics,
    spent: Option<Setting>,
    overridden: Option<Applied>,
}

impl Verdict {
    fn quiet() -> Self {
        Self {
            found: Diagnostics::new(),
            spent: None,
            overridden: None,
        }
    }
}

fn place(layer: &LayerName) -> Where {
    Where::layer_file(
        Stripped::from_untrusted(layer.as_str()),
        Stripped::from_untrusted("layer.yaml"),
    )
}

fn path_part(setting: Setting) -> MessagePart {
    MessagePart::from(Stripped::from_untrusted(&setting.path()))
}

fn layer_quoted(message: Message, layer: &LayerName) -> Message {
    message
        .then("layer '")
        .then(MessagePart::printable(layer))
        .then("'")
}

/// Settles `proposed` as the new value of the setting in `cell`, by the rules of §7.15 "Merging"
/// and "Locks". A value that is refused leaves the cell as it was.
fn settle<T: Strength + Clone>(
    cell: &mut Cell<T>,
    proposed: T,
    setting: Setting,
    turn: &Turn<'_>,
) -> Verdict {
    let direction = cell.value.compare(&proposed);
    let accept = |cell: &mut Cell<T>, keep_setter: bool, proposed: T| {
        let keeps = keep_setter && cell.set_by.is_some();
        cell.value = proposed;
        if !keeps {
            cell.set_by = Some(turn.origin.clone());
        }
    };
    match (direction, turn.lock_of(setting), cell.set_by.clone()) {
        (Direction::Same | Direction::Tighter, _, _) => {
            accept(cell, direction == Direction::Same, proposed);
            Verdict::quiet()
        }
        (Direction::Weaker, Some(lock), _) => Verdict {
            found: Diagnostics::new().with(Diagnostic::error(
                Code::Workflow,
                Some(place(turn.layer())),
                layer_quoted(Message::new(""), turn.layer())
                    .then(" cannot change ")
                    .then(path_part(setting))
                    .then(": ")
                    .then("layer '")
                    .then(MessagePart::printable(lock.origin.layer()))
                    .then("' locked it, and a locked key can only be tightened"),
            )),
            spent: Some(setting),
            overridden: None,
        },
        (Direction::Weaker, None, None) => {
            accept(cell, false, proposed);
            Verdict::quiet()
        }
        (Direction::Weaker, None, Some(earlier)) if turn.lists(setting) => {
            accept(cell, false, proposed);
            Verdict {
                found: Diagnostics::new().with(Diagnostic::warning(
                    Code::Workflow,
                    Some(place(turn.layer())),
                    layer_quoted(Message::new("override: "), turn.layer())
                        .then(" weakens ")
                        .then(path_part(setting))
                        .then(", which layer '")
                        .then(MessagePart::printable(earlier.layer()))
                        .then("' set"),
                )),
                spent: Some(setting),
                overridden: Some(Applied {
                    setting,
                    origin: turn.origin.clone(),
                }),
            }
        }
        (Direction::Weaker, None, Some(earlier)) => Verdict {
            found: Diagnostics::new().with(Diagnostic::error(
                Code::Workflow,
                Some(place(turn.layer())),
                layer_quoted(Message::new(""), turn.layer())
                    .then(" weakens ")
                    .then(path_part(setting))
                    .then(", which layer '")
                    .then(MessagePart::printable(earlier.layer()))
                    .then("' set; list it in workflow.overrides with a reason"),
            )),
            spent: None,
            overridden: None,
        },
    }
}

/// The agents after the layer's edit.
fn edited(base: &OrderedSet<AgentName>, edit: &AgentEdit) -> OrderedSet<AgentName> {
    edit.apply(base)
}

impl EffectiveWorkflow {
    /// The state after one more, more specific, layer: its keys settled in the order of
    /// [`Setting::all`], then its stale override entries, then its locks, which bind later layers.
    #[must_use]
    pub fn absorb(self, origin: &Origin, declaration: &WorkflowDeclaration) -> (Self, Diagnostics) {
        let locks = self.locks.clone();
        let turn = Turn {
            origin,
            locks: &locks,
            listed: declaration.overrides(),
        };
        let mut state = self;
        let verdicts: Vec<Verdict> = Setting::all()
            .into_iter()
            .filter_map(|setting| state.settle_setting(setting, declaration, &turn))
            .collect();
        let spent: Vec<Setting> = verdicts
            .iter()
            .filter_map(|verdict| verdict.spent)
            .collect();
        let unused = declaration
            .overrides()
            .iter()
            .filter(|entry| !spent.contains(&entry.setting()))
            .map(|entry| {
                Diagnostic::warning(
                    Code::Workflow,
                    Some(place(origin.layer())),
                    Message::new("overrides[")
                        .then(entry.index())
                        .then("] changes nothing an earlier layer set; remove it"),
                )
            });
        let found = verdicts
            .iter()
            .fold(Diagnostics::new(), |found, verdict| {
                found.merge(verdict.found.clone())
            })
            .merge(unused.collect());
        state.overrides.extend(
            verdicts
                .into_iter()
                .filter_map(|verdict| verdict.overridden),
        );
        state
            .locks
            .extend(declaration.locked().iter().map(|path| Lock {
                path: path.clone(),
                origin: origin.clone(),
            }));
        if declaration.sets_gates_part() {
            state.contributors.push(origin.clone());
        }
        (state, found)
    }

    /// Settles the value the layer wrote for `setting`, `None` when it wrote none.
    fn settle_setting(
        &mut self,
        setting: Setting,
        declaration: &WorkflowDeclaration,
        turn: &Turn<'_>,
    ) -> Option<Verdict> {
        match setting {
            Setting::Agents(gate) => declaration
                .gate(gate)
                .and_then(|written| written.agents())
                .zip(self.gates.get_mut(&gate))
                .map(|(edit, cells)| {
                    let next = Staffing(edited(&cells.agents.value.0, edit));
                    settle(&mut cells.agents, next, setting, turn)
                }),
            Setting::Checks(gate) => declaration
                .gate(gate)
                .and_then(|written| written.checks())
                .zip(self.gates.get_mut(&gate))
                .map(|(edit, cells)| {
                    let next = Staffing(edited(&cells.checks.value.0, edit));
                    settle(&mut cells.checks, next, setting, turn)
                }),
            Setting::Owner(gate) => declaration
                .gate(gate)
                .and_then(GateDeclaration::owner)
                .zip(self.gates.get_mut(&gate))
                .map(|(owner, cells)| {
                    settle(&mut cells.owner, OwnerApproval(owner), setting, turn)
                }),
            Setting::Coverage(gate, measure) => declaration
                .gate(gate)
                .and_then(|written| written.coverage().get(&measure).copied())
                .zip(
                    self.gates
                        .get_mut(&gate)
                        .and_then(|cells| cells.coverage.get_mut(&measure)),
                )
                .map(|(percent, cell)| settle(cell, percent, setting, turn)),
            Setting::Readers => declaration.hidden().readers().map(|edit| {
                let next = Readers(edited(&self.readers.value.0, edit));
                settle(&mut self.readers, next, setting, turn)
            }),
            Setting::MainSession => declaration.hidden().main_session().map(|reads| {
                settle(
                    &mut self.main_session,
                    MainSessionReads(reads),
                    setting,
                    turn,
                )
            }),
            Setting::Edits => declaration
                .edits()
                .map(|edits| settle(&mut self.edits, edits, setting, turn)),
        }
    }

    /// Whether the gates part takes effect: some layer set a key of `gates`, `hidden_scenarios`
    /// or `edits`. When it does not, the build writes nothing about the workflow (§7.15 "Two
    /// parts").
    #[must_use]
    pub fn gates_take_effect(&self) -> bool {
        !self.contributors.is_empty()
    }

    /// The `layer.yaml` of each layer that set a key of the gates part, in stack order.
    #[must_use]
    pub fn contributors(&self) -> &[Origin] {
        &self.contributors
    }

    /// The settings of `gate`.
    #[must_use]
    pub fn gate(&self, gate: Gate) -> Option<&GateCells> {
        self.gates.get(&gate)
    }

    /// The agents that may read hidden scenarios.
    #[must_use]
    pub fn readers(&self) -> &[AgentName] {
        self.readers.value.0.as_slice()
    }

    /// Whether the main session may read hidden scenarios too.
    #[must_use]
    pub const fn main_session_reads(&self) -> bool {
        self.main_session.value.0
    }

    /// What a code edit under an unapproved change does.
    #[must_use]
    pub const fn edits(&self) -> Edits {
        self.edits.value
    }

    /// The layer that set the setting, `None` when it is the default.
    #[must_use]
    pub fn set_by(&self, setting: Setting) -> Option<&Origin> {
        match setting {
            Setting::Agents(gate) => self.gates.get(&gate).and_then(|c| c.agents.set_by()),
            Setting::Checks(gate) => self.gates.get(&gate).and_then(|c| c.checks.set_by()),
            Setting::Owner(gate) => self.gates.get(&gate).and_then(|c| c.owner.set_by()),
            Setting::Coverage(gate, measure) => self
                .gates
                .get(&gate)
                .and_then(|cells| cells.coverage.get(&measure))
                .and_then(Cell::set_by),
            Setting::Readers => self.readers.set_by(),
            Setting::MainSession => self.main_session.set_by(),
            Setting::Edits => self.edits.set_by(),
        }
    }

    /// The layer that locks the setting, the first to do so, `None` when it is not locked.
    #[must_use]
    pub fn locked_by(&self, setting: Setting) -> Option<&Origin> {
        self.locks
            .iter()
            .find(|lock| lock.path.covers(setting))
            .map(|lock| &lock.origin)
    }

    /// The locks, in stack order: the path as written and the layer.
    pub fn locks(&self) -> impl Iterator<Item = (String, &Origin)> + '_ {
        self.locks
            .iter()
            .map(|lock| (lock.path.text(), &lock.origin))
    }

    /// The overrides that weakened a setting, in stack order.
    pub fn overrides(&self) -> impl Iterator<Item = (Setting, &Origin)> + '_ {
        self.overrides
            .iter()
            .map(|applied| (applied.setting, &applied.origin))
    }
}
