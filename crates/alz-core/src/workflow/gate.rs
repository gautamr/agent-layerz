//! The gates of a change and the coverage measures a gate takes (spec §7.15 "Gates"). Their set,
//! ids and order are fixed: a layer configures a gate and cannot add, remove or reorder one, so the
//! gates are an enum and never a list read from a file.

/// One of the eight gates of a change, in the order a change passes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gate {
    /// Gate 1, Sources ready.
    Sources,
    /// Gate 2, Spec ready.
    Spec,
    /// Gate 3, Design ready.
    Design,
    /// Gate 4, Contract ready.
    Contract,
    /// Gate 5, Plan ready.
    Plan,
    /// Gate 6, Build.
    Build,
    /// Gate 7, Verified.
    Verify,
    /// Gate 8, Released.
    Release,
}

impl Gate {
    /// Every gate, in order.
    pub const ALL: [Self; 8] = [
        Self::Sources,
        Self::Spec,
        Self::Design,
        Self::Contract,
        Self::Plan,
        Self::Build,
        Self::Verify,
        Self::Release,
    ];

    /// The gate's id, the key of `workflow.gates`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Sources => "sources",
            Self::Spec => "spec",
            Self::Design => "design",
            Self::Contract => "contract",
            Self::Plan => "plan",
            Self::Build => "build",
            Self::Verify => "verify",
            Self::Release => "release",
        }
    }

    /// The gate's name, as the gr-spec skill gives it.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Sources => "Sources ready",
            Self::Spec => "Spec ready",
            Self::Design => "Design ready",
            Self::Contract => "Contract ready",
            Self::Plan => "Plan ready",
            Self::Build => "Build",
            Self::Verify => "Verified",
            Self::Release => "Released",
        }
    }

    /// The gate's number, from 1 to 8.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Sources => 1,
            Self::Spec => 2,
            Self::Design => 3,
            Self::Contract => 4,
            Self::Plan => 5,
            Self::Build => 6,
            Self::Verify => 7,
            Self::Release => 8,
        }
    }

    /// Whether the gate needs the owner's approval when no layer says (§7.15 "Defaults").
    #[must_use]
    pub const fn owner_default(self) -> bool {
        matches!(self, Self::Spec | Self::Design | Self::Plan)
    }

    /// The coverage measures the gate takes, in the order they are listed.
    #[must_use]
    pub const fn measures(self) -> &'static [Measure] {
        match self {
            Self::Plan => &[Measure::Tasks],
            Self::Verify => &Measure::ALL,
            Self::Sources
            | Self::Spec
            | Self::Design
            | Self::Contract
            | Self::Build
            | Self::Release => &[],
        }
    }

    /// The gate with this id, `None` for any other text.
    #[must_use]
    pub fn from_id(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|gate| gate.id() == text)
    }
}

/// What a coverage threshold counts: the share of the change's requirements that the measure
/// covers (§9.6 "Trace").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Measure {
    /// Requirements that a task covers.
    Tasks,
    /// Requirements that a test covers.
    Tests,
    /// Requirements that a contract operation covers.
    Operations,
    /// Requirements that a journey covers.
    Journeys,
    /// Requirements that a scenario covers.
    Scenarios,
}

impl Measure {
    /// Every measure, in the order they are listed.
    pub const ALL: [Self; 5] = [
        Self::Tasks,
        Self::Tests,
        Self::Operations,
        Self::Journeys,
        Self::Scenarios,
    ];

    /// The measure's id, a key of `coverage`.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Tasks => "tasks",
            Self::Tests => "tests",
            Self::Operations => "operations",
            Self::Journeys => "journeys",
            Self::Scenarios => "scenarios",
        }
    }

    /// The measure with this id, `None` for any other text.
    #[must_use]
    pub fn from_id(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|measure| measure.id() == text)
    }
}
