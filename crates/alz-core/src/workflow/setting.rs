//! The settings of the workflow section by key path (spec §7.15 "The section"): the key path of an
//! `overrides` entry, and the start of one that `locked` may name. A key path is parsed once into
//! these types, and no code reads the text again.

use crate::workflow::gate::{Gate, Measure};
use crate::workflow::refusal::WorkflowRefusal;

/// The most bytes of a key path that is read at all. The longest setting is under 64.
const LONGEST_PATH: usize = 128;

/// One setting of the workflow section: a key that a layer sets and the merge tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Setting {
    /// `gates.<gate>.agents`.
    Agents(Gate),
    /// `gates.<gate>.checks`.
    Checks(Gate),
    /// `gates.<gate>.owner`.
    Owner(Gate),
    /// `gates.<gate>.coverage.<measure>`.
    Coverage(Gate, Measure),
    /// `hidden_scenarios.readers`.
    Readers,
    /// `hidden_scenarios.main_session`.
    MainSession,
    /// `edits`.
    Edits,
}

impl Setting {
    /// Every setting, in the order the report lists them: the gates in order, each with its agents,
    /// checks, owner and coverage, then the hidden scenarios, then `edits`.
    #[must_use]
    pub fn all() -> Vec<Self> {
        Gate::ALL
            .into_iter()
            .flat_map(|gate| {
                [Self::Agents(gate), Self::Checks(gate), Self::Owner(gate)]
                    .into_iter()
                    .chain(
                        gate.measures()
                            .iter()
                            .map(move |measure| Self::Coverage(gate, *measure)),
                    )
            })
            .chain([Self::Readers, Self::MainSession, Self::Edits])
            .collect()
    }

    /// The segments of the key path, such as `["gates", "spec", "owner"]`.
    #[must_use]
    pub fn segments(self) -> Vec<&'static str> {
        match self {
            Self::Agents(gate) => vec!["gates", gate.id(), "agents"],
            Self::Checks(gate) => vec!["gates", gate.id(), "checks"],
            Self::Owner(gate) => vec!["gates", gate.id(), "owner"],
            Self::Coverage(gate, measure) => vec!["gates", gate.id(), "coverage", measure.id()],
            Self::Readers => vec!["hidden_scenarios", "readers"],
            Self::MainSession => vec!["hidden_scenarios", "main_session"],
            Self::Edits => vec!["edits"],
        }
    }

    /// The key path as text, segments joined by `.`.
    #[must_use]
    pub fn path(self) -> String {
        self.segments().join(".")
    }

    /// The setting a list of segments names, `None` when it names no setting. A pattern match over
    /// the slice, so no regular expression and no index.
    fn of_segments(segments: &[&str]) -> Option<Self> {
        match segments {
            ["gates", gate, "agents"] => Gate::from_id(gate).map(Self::Agents),
            ["gates", gate, "checks"] => Gate::from_id(gate).map(Self::Checks),
            ["gates", gate, "owner"] => Gate::from_id(gate).map(Self::Owner),
            ["gates", gate, "coverage", measure] => Gate::from_id(gate)
                .zip(Measure::from_id(measure))
                .filter(|(gate, measure)| gate.measures().contains(measure))
                .map(|(gate, measure)| Self::Coverage(gate, measure)),
            ["hidden_scenarios", "readers"] => Some(Self::Readers),
            ["hidden_scenarios", "main_session"] => Some(Self::MainSession),
            ["edits"] => Some(Self::Edits),
            _ => None,
        }
    }
}

impl TryFrom<&str> for Setting {
    type Error = WorkflowRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        (text.len() <= LONGEST_PATH)
            .then(|| text.split('.').take(5).collect::<Vec<_>>())
            .and_then(|segments| Self::of_segments(&segments))
            .ok_or(WorkflowRefusal::KeyPath)
    }
}

/// A key path of `locked`: a setting, or the start of one, which stands for every setting below it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LockedPath(Vec<&'static str>);

impl LockedPath {
    /// Whether the path stands for `setting`: it is the setting's key path or the start of it.
    #[must_use]
    pub fn covers(&self, setting: Setting) -> bool {
        setting.segments().starts_with(&self.0)
    }

    /// The path as text.
    #[must_use]
    pub fn text(&self) -> String {
        self.0.join(".")
    }
}

impl TryFrom<&str> for LockedPath {
    type Error = WorkflowRefusal;

    fn try_from(text: &str) -> Result<Self, Self::Error> {
        let parts: Vec<&str> = text.split('.').take(5).collect();
        let found = (text.len() <= LONGEST_PATH)
            .then(|| {
                Setting::all()
                    .into_iter()
                    .map(Setting::segments)
                    .find(|segments| segments.starts_with(&parts))
                    .map(|segments| segments.into_iter().take(parts.len()).collect())
            })
            .flatten();
        found.map(Self).ok_or(WorkflowRefusal::LockedPath)
    }
}
