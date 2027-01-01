//! Which way a change to a setting goes (spec §7.15 "Merging"): towards stricter, nowhere, or
//! towards looser. A later layer may make a setting stricter or leave it; a looser value is an
//! override. Each type here says what stricter means for its setting.

use crate::item::AgentName;
use crate::merge::OrderedSet;
use crate::workflow::edits::Edits;
use crate::workflow::percent::Percent;

/// How a later value compares with the value before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// The same value.
    Same,
    /// A stricter value.
    Tighter,
    /// A looser value, which only an override may set.
    Weaker,
}

/// A value of a setting, with the order of strictness of its setting.
pub trait Strength {
    /// How `later` compares with `self`.
    fn compare(&self, later: &Self) -> Direction;
}

/// The direction of a change among values ordered from loose to strict.
fn by_order<T: Ord>(earlier: &T, later: &T) -> Direction {
    match later.cmp(earlier) {
        std::cmp::Ordering::Equal => Direction::Same,
        std::cmp::Ordering::Greater => Direction::Tighter,
        std::cmp::Ordering::Less => Direction::Weaker,
    }
}

impl Strength for Percent {
    fn compare(&self, later: &Self) -> Direction {
        by_order(self, later)
    }
}

impl Strength for Edits {
    fn compare(&self, later: &Self) -> Direction {
        by_order(self, later)
    }
}

/// Whether the owner approves a gate: approval is stricter than none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OwnerApproval(pub bool);

impl Strength for OwnerApproval {
    fn compare(&self, later: &Self) -> Direction {
        by_order(&self.0, &later.0)
    }
}

/// Whether the main session may read hidden scenarios: reading is looser than not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MainSessionReads(pub bool);

impl Strength for MainSessionReads {
    fn compare(&self, later: &Self) -> Direction {
        by_order(&later.0, &self.0)
    }
}

/// The agents of a phase, or the agents that check it: another agent is stricter.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Staffing(pub OrderedSet<AgentName>);

/// The agents that may read hidden scenarios: another reader is looser.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Readers(pub OrderedSet<AgentName>);

/// Whether every item of `part` is in `whole`.
fn within(part: &OrderedSet<AgentName>, whole: &OrderedSet<AgentName>) -> bool {
    part.iter().all(|item| whole.contains(item))
}

impl Strength for Staffing {
    fn compare(&self, later: &Self) -> Direction {
        match (within(&later.0, &self.0), within(&self.0, &later.0)) {
            (true, true) => Direction::Same,
            (false, true) => Direction::Tighter,
            (_, false) => Direction::Weaker,
        }
    }
}

impl Strength for Readers {
    fn compare(&self, later: &Self) -> Direction {
        match (within(&later.0, &self.0), within(&self.0, &later.0)) {
            (true, true) => Direction::Same,
            (true, false) => Direction::Tighter,
            (false, _) => Direction::Weaker,
        }
    }
}
