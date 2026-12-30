//! The effective workflow as `alz doctor` shows it (spec §7.15 "Rendering"): each setting's value
//! with the layer that set it, then each lock and override with its layer. Reasons are never
//! printed.

use crate::item::AgentName;
use crate::merge::Origin;
use crate::workflow::effective::EffectiveWorkflow;
use crate::workflow::setting::Setting;

fn names(agents: &[AgentName]) -> String {
    if agents.is_empty() {
        "none".to_owned()
    } else {
        agents
            .iter()
            .map(AgentName::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn who(origin: Option<&Origin>) -> String {
    origin.map_or_else(
        || "default".to_owned(),
        |origin| format!("layer {}", origin.layer()),
    )
}

impl EffectiveWorkflow {
    fn value_text(&self, setting: Setting) -> String {
        match setting {
            Setting::Agents(gate) => self
                .gate(gate)
                .map_or_else(String::new, |cells| names(cells.agents())),
            Setting::Checks(gate) => self
                .gate(gate)
                .map_or_else(String::new, |cells| names(cells.checks())),
            Setting::Owner(gate) => self
                .gate(gate)
                .map_or_else(String::new, |cells| cells.owner().to_string()),
            Setting::Coverage(gate, measure) => self
                .gate(gate)
                .and_then(|cells| cells.coverage().find(|(found, _)| *found == measure))
                .map_or_else(String::new, |(_, percent)| percent.get().to_string()),
            Setting::Readers => names(self.readers()),
            Setting::MainSession => self.main_session_reads().to_string(),
            Setting::Edits => self.edits().id().to_owned(),
        }
    }

    /// The lines of the report, `None`-free: empty when no layer sets a key of the gates part.
    #[must_use]
    pub fn report_lines(&self) -> Vec<String> {
        if !self.gates_take_effect() {
            return Vec::new();
        }
        let settings = Setting::all().into_iter().map(|setting| {
            let locked = self
                .locked_by(setting)
                .map(|origin| format!(", locked by layer {}", origin.layer()));
            format!(
                "  {}: {} ({}{})",
                setting.path(),
                self.value_text(setting),
                who(self.set_by(setting)),
                locked.unwrap_or_default()
            )
        });
        let locks = self
            .locks()
            .map(|(path, origin)| format!("  lock: {path} (layer {})", origin.layer()));
        let overrides = self.overrides().map(|(setting, origin)| {
            format!("  override: {} (layer {})", setting.path(), origin.layer())
        });
        std::iter::once("workflow:".to_owned())
            .chain(settings)
            .chain(locks)
            .chain(overrides)
            .collect()
    }
}
