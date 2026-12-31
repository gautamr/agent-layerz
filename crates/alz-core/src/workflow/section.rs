//! The generated Workflow section of `AGENTS.md` (spec §7.15 "Rendering"): the gates in order with
//! their agents, checks, owner approval and thresholds, the readers of hidden scenarios and what a
//! code edit under an unapproved change does. The text is composed from the effective workflow
//! alone, so the same layers give the same bytes.

use crate::item::AgentName;
use crate::workflow::edits::Edits;
use crate::workflow::effective::{EffectiveWorkflow, GateCells};
use crate::workflow::gate::Gate;

/// The agents as `a`, `b`, or `none`.
fn agents(agents: &[AgentName]) -> String {
    if agents.is_empty() {
        "none".to_owned()
    } else {
        agents
            .iter()
            .map(|agent| format!("`{}`", agent.as_str()))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// One gate: `<n>. <title> (`<id>`): agents …; checks …; owner approval …`, then its thresholds.
fn gate_line(gate: Gate, cells: &GateCells) -> String {
    let approval = if cells.owner() {
        "owner approval required"
    } else {
        "owner approval not needed"
    };
    let coverage = cells
        .coverage()
        .map(|(measure, percent)| format!("{} {}%", measure.id(), percent.get()))
        .collect::<Vec<_>>();
    let thresholds = if coverage.is_empty() {
        String::new()
    } else {
        format!("; coverage: {}", coverage.join(", "))
    };
    format!(
        "{}. {} (`{}`): agents {}; checks {}; {approval}{thresholds}",
        gate.number(),
        gate.title(),
        gate.id(),
        agents(cells.agents()),
        agents(cells.checks()),
    )
}

fn edits_line(edits: Edits) -> &'static str {
    match edits {
        Edits::Off => {
            "- Code edits under a task whose change has not passed the design gate: not checked."
        }
        Edits::Warn => {
            "- Code edits under a task whose change has not passed the design gate: warn."
        }
        Edits::Block => {
            "- Code edits under a task whose change has not passed the design gate: refused."
        }
    }
}

impl EffectiveWorkflow {
    /// The Workflow section, `None` when no layer sets a key of the gates part (§7.15 "Two
    /// parts"), so a stack without a workflow builds the bytes it built before.
    #[must_use]
    pub fn section(&self) -> Option<String> {
        self.gates_take_effect().then(|| {
            let gates = Gate::ALL
                .into_iter()
                .filter_map(|gate| self.gate(gate).map(|cells| gate_line(gate, cells)));
            let main_session = if self.main_session_reads() {
                "the main session may read them too"
            } else {
                "the main session may not read them"
            };
            [
                "## Workflow".to_owned(),
                String::new(),
                "A change passes these gates in order. A gate passes only when each agent of its checks reports no blocker and, where it needs the owner, the owner has approved it.".to_owned(),
                String::new(),
            ]
            .into_iter()
            .chain(gates)
            .chain([
                String::new(),
                format!(
                    "- Hidden scenarios (`specs/scenarios/`): agents that may read them: {}; {main_session}.",
                    agents(self.readers())
                ),
                edits_line(self.edits()).to_owned(),
            ])
            .collect::<Vec<_>>()
            .join("\n")
        })
    }
}
