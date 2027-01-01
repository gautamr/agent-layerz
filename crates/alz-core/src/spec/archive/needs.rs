//! The history archive must read (spec §9.6 "Archive" 2 and 3): the MODIFIED and REMOVED blocks
//! grouped by the pair of a living file and a `Based on` commit, which is one read of the history
//! each, and the cap of 64 pairs (SPEC306).

use std::collections::BTreeMap;

use crate::diagnostic::Message;
use crate::spec::archive::delta::{ChangeDeltas, DeltaFile};
use crate::spec::archive::file::LivingFile;
use crate::spec::finding::{Finding, Problem};
use crate::spec::names::{CommitId, KebabName};
use crate::spec::rule::Rule;

/// The most distinct pairs of a living file and a commit that one change may need.
pub(super) const MAX_PAIRS: usize = 64;

/// One read of the history, and the deltas that compare against what it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Need {
    pub file: LivingFile,
    pub commit: CommitId,
    /// The indexes into `ChangeDeltas::items`, in order.
    pub deltas: Vec<usize>,
}

/// The pairs the change needs, in the order they are first needed (the order of the files of the
/// change and then of their lines), or SPEC306 at the `Based on:` line of the first block that
/// needs a 65th pair.
pub(super) fn needs(change: &KebabName, deltas: &ChangeDeltas) -> Result<Vec<Need>, Finding> {
    let mut found: Vec<Need> = Vec::new();
    let mut at: BTreeMap<(LivingFile, CommitId), usize> = BTreeMap::new();
    for (index, delta) in deltas.items.iter().enumerate() {
        let Some(based_on) = delta.based_on() else {
            continue;
        };
        let key = (delta.file().clone(), based_on.commit.clone());
        let slot = match at.get(&key) {
            Some(slot) => *slot,
            None if found.len() >= MAX_PAIRS => {
                return Err(Finding::new(
                    &DeltaFile::of_kind(delta.file().kind()).path(change),
                    Problem::at(
                        based_on.line,
                        Rule::HistoryCap,
                        Message::new(
                            "the change needs more than 64 reads of the history; rebase the deltas onto fewer commits",
                        ),
                    ),
                ));
            }
            None => {
                let slot = found.len();
                found.push(Need {
                    file: key.0.clone(),
                    commit: key.1.clone(),
                    deltas: Vec::new(),
                });
                at.insert(key, slot);
                slot
            }
        };
        if let Some(need) = found.get_mut(slot) {
            need.deltas.push(index);
        }
    }
    Ok(found)
}
