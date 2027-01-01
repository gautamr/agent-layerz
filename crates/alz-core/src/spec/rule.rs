//! The rules of the spec catalogue that `alz spec lint` runs (spec §9.6 "Rule catalogue"). A rule
//! keeps its id while it exists, and a retired id is never given to another rule.

/// One rule of the catalogue: the lint rules (`SPEC1xx`) and the files no command can read
/// (`SPEC9xx`).
/// The archive rules (`SPEC3xx`) are run by `alz spec archive`. Trace and the contract check add their
/// own variants when they are built.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// SPEC101: `specs/README.md` or its context table is missing or malformed, or a context and
    /// its folder do not match.
    ContextTable,
    /// SPEC102: an entry of the store outside the layout, or a name outside its grammar.
    StoreLayout,
    /// SPEC110: a text where an id belongs that breaks the grammar, or a heading without an id.
    IdGrammar,
    /// SPEC111: an id defined twice among the living specs.
    IdDefinedTwice,
    /// SPEC112: an ADDED id that is used already.
    IdReused,
    /// SPEC113: an id whose prefix is not its context's, or no context's.
    IdPrefix,
    /// SPEC114: a sentence in none of the EARS shapes.
    EarsShape,
    /// SPEC115: an unmeasurable word in a sentence.
    UnmeasurableWord,
    /// SPEC116: a requirement without a scenario.
    NoScenario,
    /// SPEC117: a scenario that is not well formed.
    ScenarioForm,
    /// SPEC120: a clarification marker that is not well formed.
    MarkerForm,
    /// SPEC121: an open clarification marker at the spec gate.
    OpenMarker,
    /// SPEC130: a `deltas.md` outside the delta grammar.
    DeltaGrammar,
    /// SPEC131: a MODIFIED or REMOVED id that the living spec lacks.
    DeltaTarget,
    /// SPEC132: a MODIFIED or REMOVED block without a valid `Based on:` line.
    BasedOn,
    /// SPEC133: a MODIFIED block without `Was:`, or a REMOVED block without `Reason:`.
    WasOrReason,
    /// SPEC134: an id that appears twice in one change.
    IdTwiceInChange,
    /// SPEC135: a change folder without `deltas.md`, or a `proposal.md` without its heading or
    /// its `Board:` line.
    ChangeFiles,
    /// SPEC136: a change without `proposal.md` that is not on the fast lane.
    FastLane,
    /// SPEC140: the front matter of an intake file.
    IntakeFrontMatter,
    /// SPEC141: an intake table missing, with another header or another number of cells.
    IntakeTable,
    /// SPEC142: an item without its source.
    ItemSource,
    /// SPEC143: an item mapped to neither one id, `needs requirement` nor one marker.
    ItemMapping,
    /// SPEC144: an id that no living spec and no open change defines.
    IdNotDefined,
    /// SPEC145: a Status cell outside the four statuses.
    ItemStatus,
    /// SPEC146: `needs requirement` left at the spec gate.
    NeedsRequirement,
    /// SPEC147: a state image that is missing or named for another screen.
    StateImage,
    /// SPEC150: a relative link that does not resolve inside the repository.
    LinkTarget,
    /// SPEC151: a link into `specs/scenarios/` from a file outside it.
    HiddenLink,
    /// SPEC160: a hidden scenario without its heading, lines or sections.
    HiddenScenarioForm,
    /// SPEC170: a change that is not on the fast lane and has no `design.md`.
    DesignMissing,
    /// SPEC171: a `design.md` outside its grammar.
    DesignGrammar,
    /// SPEC172: a prose `Addresses:` line naming a requirement the change does not touch.
    ProseCitation,
    /// SPEC173: an ADDED or MODIFIED requirement that no `Addresses:` line names.
    RequirementUnaddressed,
    /// SPEC174: a removed requirement that an element of a living architecture still addresses.
    RemovedStillAddressed,
    /// SPEC175: an element's `Addresses:` line naming a requirement it may not.
    ElementCitation,
    /// SPEC180: an element block outside its grammar, or a heading without an id and a title.
    ElementForm,
    /// SPEC181: an element id defined twice among the living architectures.
    ElementDefinedTwice,
    /// SPEC182: an ADDED element id that is used already.
    ElementReused,
    /// SPEC183: an element id whose prefix is not its context's, or no context's.
    ElementPrefix,
    /// SPEC184: a MODIFIED or REMOVED element id that the living architecture lacks.
    ElementTarget,
    /// SPEC185: an element id that appears twice in one change.
    ElementTwiceInChange,
    /// SPEC301: a MODIFIED or REMOVED requirement whose block changed after its `Based on` commit.
    ArchiveConflict,
    /// SPEC302: a `Based on` commit at which git cannot give the living file.
    BasedOnUnreadable,
    /// SPEC303: an archive folder of the same name that exists already.
    ArchiveExists,
    /// SPEC304: a MODIFIED or REMOVED element whose block changed after its `Based on` commit.
    ElementConflict,
    /// SPEC305: a merged `spec.md` or `architecture.md` that does not read back as planned.
    MergeReadBack,
    /// SPEC306: a change that needs more than 64 distinct reads of the history.
    HistoryCap,
    /// SPEC307: a link in a merged block into another open change's folder or `specs/changes/`.
    LinkIntoOpenChange,
    /// SPEC901: a link, which no command follows.
    Link,
    /// SPEC902: a file larger than 1048576 bytes.
    TooLarge,
    /// SPEC903: a file that is not valid UTF-8.
    NotUtf8,
    /// SPEC904: a store of more than 10000 entries.
    TooManyEntries,
}

impl Rule {
    /// Whether the rule is about a file or entry that could not be read or is not part of the
    /// layout, so a rule that needs it cannot be decided (SPEC102 and SPEC901 to SPEC904).
    #[must_use]
    pub const fn is_unread_or_stray(self) -> bool {
        matches!(
            self,
            Self::StoreLayout | Self::Link | Self::TooLarge | Self::NotUtf8 | Self::TooManyEntries
        )
    }

    /// The id as printed in a finding, such as `SPEC114`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ContextTable => "SPEC101",
            Self::StoreLayout => "SPEC102",
            Self::IdGrammar => "SPEC110",
            Self::IdDefinedTwice => "SPEC111",
            Self::IdReused => "SPEC112",
            Self::IdPrefix => "SPEC113",
            Self::EarsShape => "SPEC114",
            Self::UnmeasurableWord => "SPEC115",
            Self::NoScenario => "SPEC116",
            Self::ScenarioForm => "SPEC117",
            Self::MarkerForm => "SPEC120",
            Self::OpenMarker => "SPEC121",
            Self::DeltaGrammar => "SPEC130",
            Self::DeltaTarget => "SPEC131",
            Self::BasedOn => "SPEC132",
            Self::WasOrReason => "SPEC133",
            Self::IdTwiceInChange => "SPEC134",
            Self::ChangeFiles => "SPEC135",
            Self::FastLane => "SPEC136",
            Self::IntakeFrontMatter => "SPEC140",
            Self::IntakeTable => "SPEC141",
            Self::ItemSource => "SPEC142",
            Self::ItemMapping => "SPEC143",
            Self::IdNotDefined => "SPEC144",
            Self::ItemStatus => "SPEC145",
            Self::NeedsRequirement => "SPEC146",
            Self::StateImage => "SPEC147",
            Self::LinkTarget => "SPEC150",
            Self::HiddenLink => "SPEC151",
            Self::HiddenScenarioForm => "SPEC160",
            Self::DesignMissing => "SPEC170",
            Self::DesignGrammar => "SPEC171",
            Self::ProseCitation => "SPEC172",
            Self::RequirementUnaddressed => "SPEC173",
            Self::RemovedStillAddressed => "SPEC174",
            Self::ElementCitation => "SPEC175",
            Self::ElementForm => "SPEC180",
            Self::ElementDefinedTwice => "SPEC181",
            Self::ElementReused => "SPEC182",
            Self::ElementPrefix => "SPEC183",
            Self::ElementTarget => "SPEC184",
            Self::ElementTwiceInChange => "SPEC185",
            Self::ArchiveConflict => "SPEC301",
            Self::BasedOnUnreadable => "SPEC302",
            Self::ArchiveExists => "SPEC303",
            Self::ElementConflict => "SPEC304",
            Self::MergeReadBack => "SPEC305",
            Self::HistoryCap => "SPEC306",
            Self::LinkIntoOpenChange => "SPEC307",
            Self::Link => "SPEC901",
            Self::TooLarge => "SPEC902",
            Self::NotUtf8 => "SPEC903",
            Self::TooManyEntries => "SPEC904",
        }
    }
}
