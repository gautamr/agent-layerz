//! The lane of a change (spec §9.6 "Design"): the fast lane, or the full one. It is told by the
//! change's folder, never passed as a flag, so a change cannot be put on the fast lane by saying so.

use crate::spec::model::{Deltas, Section};

/// The lane of a change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lane {
    /// No `proposal.md`, one ADDED or MODIFIED requirement and a `Board:` line.
    Fast,
    /// Any other change.
    Full,
}

/// The lane of a change whose `deltas.md` is `deltas` and whose folder holds a `proposal.md` or not.
pub(super) fn lane(has_proposal: bool, deltas: &Deltas) -> Lane {
    let one_block = matches!(
        deltas.blocks.as_slice(),
        [(Section::Added | Section::Modified, _)]
    );
    if !has_proposal && one_block && deltas.board.is_some() {
        Lane::Fast
    } else {
        Lane::Full
    }
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU32;

    use super::{Lane, lane};
    use crate::spec::model::{Block, Deltas, Section};
    use crate::spec::names::{BoardId, ReqId};

    fn deltas(sections: &[Section], board: bool) -> Deltas {
        Deltas {
            blocks: sections
                .iter()
                .map(|section| {
                    (
                        *section,
                        Block {
                            id: ReqId::try_from("REQ-ORD-001").expect("an id"),
                            line: NonZeroU32::MIN,
                        },
                    )
                })
                .collect(),
            board: board.then(|| BoardId::try_from("TASK-1").expect("a board id")),
        }
    }

    #[test]
    fn one_added_or_modified_block_a_board_line_and_no_proposal_is_the_fast_lane() {
        for section in [Section::Added, Section::Modified] {
            assert_eq!(lane(false, &deltas(&[section], true)), Lane::Fast);
        }
    }

    #[test]
    fn every_other_change_is_on_the_full_lane() {
        let one = deltas(&[Section::Added], true);
        assert_eq!(lane(true, &one), Lane::Full);
        assert_eq!(lane(false, &deltas(&[Section::Added], false)), Lane::Full);
        assert_eq!(lane(false, &deltas(&[Section::Removed], true)), Lane::Full);
        assert_eq!(lane(false, &deltas(&[], true)), Lane::Full);
        assert_eq!(
            lane(false, &deltas(&[Section::Added, Section::Added], true)),
            Lane::Full
        );
        assert_eq!(
            lane(false, &deltas(&[Section::Added, Section::Modified], true)),
            Lane::Full
        );
    }
}
