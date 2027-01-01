//! `alz spec archive`, the pure part (spec §9.6 "Archive"; decision-58, decision-59, decision-60):
//! everything the command decides before it touches git or the disk. It reads the store through the
//! [`SpecSource`] port and the old files through the [`History`] port, and returns an
//! [`ArchivePlan`] or the reason there is none.
//!
//! The steps run in order and each runs only when the one before found no error, and each is
//! reached only through the function before it, so no plan exists without its checks:
//!
//! 1. [`check`]: the lint of the whole store and the rules of the design gate for the change, then
//!    SPEC306 and SPEC303, with no history asked;
//! 2. [`Checked::reconcile`]: SPEC301, SPEC302 and SPEC304 against the history;
//! 3. [`Reconciled::merge`]: the merge, the link rewrite (SPEC307), the read-back (SPEC305) and the
//!    lint of the merged store (steps 4 to 6 count as one).
//!
//! Every file of the store is untrusted. Every function here is linear, or n log n, in the size of
//! the store: a file is scanned a fixed number of times, a block is looked up in an ordered map, and
//! the merge copies bytes once.

mod delta;
mod file;
mod history;
mod link_rewrite;
mod living;
mod merge;
mod merged_store;
mod needs;
mod origin;
mod plan;
mod read_back;
mod reconcile;
pub(in crate::spec) mod recorded;
mod text;

use std::collections::{BTreeMap, BTreeSet};

use crate::calendar::UtcDay;
use crate::diagnostic::Message;
use crate::spec::finding::{Finding, Problem};
use crate::spec::lint::{LintError, ordered, whole_store_at_gate};
use crate::spec::names::{ArchiveName, KebabName};
use crate::spec::rule::Rule;
use crate::spec::source::{Listing, SpecSource};
use crate::spec::survey::survey;
use crate::workflow::Gate;

use delta::{ChangeDeltas, Delta, DeltaFile, of_change};
use living::{LivingFiles, living_file};
use merge::{Merged, merge_file};
use merged_store::lint_merged;
use needs::{Need, needs};
use read_back::read_back;
use reconcile::reconcile;
use recorded::Recorded;

pub use file::{LivingFile, LivingKind};
pub use history::{AtCommit, History, HistoryFailure, Why};
pub use plan::{
    ArchiveError, ArchivePlan, ChangeFileName, ChangeFileNameError, FilePlan, FolderMove,
};

fn unreadable(error: LintError) -> ArchiveError {
    match error {
        LintError::Unreadable(failure) => ArchiveError::Unreadable(failure),
        LintError::NoSuchChange(change) => ArchiveError::NoSuchChange(change),
    }
}

/// The store after step 1 and step 2: linted, with the deltas read and the history it needs worked
/// out, and nothing of the history asked yet.
pub(super) struct Checked<'s, S> {
    recorded: Recorded<'s, S>,
    change: KebabName,
    archive: ArchiveName,
    deltas: ChangeDeltas,
    needs: Vec<Need>,
    living: LivingFiles,
}

/// The store after step 3: no change of a block conflicts with the history.
pub(super) struct Reconciled<'s, S> {
    checked: Checked<'s, S>,
}

/// SPEC303: an archive folder of the same name exists already.
fn archive_exists(listing: Option<&Listing>, archive: &ArchiveName) -> Option<Finding> {
    let exists = match listing {
        Some(Listing::Entries(entries)) => {
            entries.iter().any(|entry| entry.name == archive.as_str())
        }
        Some(Listing::Missing | Listing::NotAFolder(_) | Listing::TooMany) | None => false,
    };
    exists.then(|| {
        Finding::new(
            &format!("specs/archive/{}/", archive.as_str()),
            Problem::whole(
                Rule::ArchiveExists,
                Message::new("the archive folder exists already"),
            ),
        )
    })
}

/// Steps 1 and 2: lints the store, reads the deltas of `change` and refuses on SPEC306 and SPEC303.
/// The history is not asked.
///
/// # Errors
///
/// [`ArchiveError`] when the change is not open, the store cannot be read, or a rule refuses.
pub(super) fn check<'s, S: SpecSource>(
    source: &'s mut S,
    change: &KebabName,
    day: UtcDay,
) -> Result<Checked<'s, S>, ArchiveError> {
    let archive = ArchiveName::new(day, change);
    let mut recorded = Recorded::open(source, change)?;
    let surveyed = survey(&mut recorded, false).map_err(unreadable)?;
    if !surveyed.store.changes.contains_key(change) {
        return Err(ArchiveError::NoSuchChange(change.clone()));
    }
    let step_one = whole_store_at_gate(&surveyed, change, Gate::Design);
    if !step_one.is_empty() {
        return Err(ArchiveError::Refused(step_one));
    }
    let deltas = of_change(
        &surveyed.store,
        change,
        &archive,
        recorded.text(&DeltaFile::Deltas.path(change)),
        recorded.text(&DeltaFile::Design.path(change)),
    )?;
    let (needs, cap) = match needs(change, &deltas) {
        Ok(found) => (found, None),
        Err(finding) => (Vec::new(), Some(finding)),
    };
    let step_two: Vec<Finding> = cap
        .into_iter()
        .chain(archive_exists(recorded.listing("specs/archive"), &archive))
        .collect();
    if !step_two.is_empty() {
        return Err(ArchiveError::Refused(ordered(step_two)));
    }
    let files: BTreeSet<&LivingFile> = deltas.items.iter().map(Delta::file).collect();
    let living = files
        .into_iter()
        .map(|file| {
            living_file(&surveyed.store, file, |path| recorded.text(path))
                .map(|found| (file.clone(), found))
        })
        .collect::<Result<LivingFiles, _>>()?;
    Ok(Checked {
        recorded,
        change: change.clone(),
        archive,
        deltas,
        needs,
        living,
    })
}

impl<'s, S: SpecSource> Checked<'s, S> {
    /// Step 3: compares each MODIFIED and REMOVED block with the history, once for each pair of a
    /// file and a commit.
    ///
    /// # Errors
    ///
    /// [`ArchiveError`] on SPEC301, SPEC302 or SPEC304, or when the history cannot be read.
    pub(super) fn reconcile(
        self,
        history: &mut impl History,
    ) -> Result<Reconciled<'s, S>, ArchiveError> {
        let findings = reconcile(
            history,
            &self.change,
            &self.deltas,
            &self.needs,
            &self.living,
        )?;
        if findings.is_empty() {
            Ok(Reconciled { checked: self })
        } else {
            Err(ArchiveError::Refused(ordered(findings)))
        }
    }
}

impl<S: SpecSource> Reconciled<'_, S> {
    /// Steps 4 to 6: the merge, the link rewrite, the read-back and the lint of the merged store.
    ///
    /// # Errors
    ///
    /// [`ArchiveError`] on SPEC305, SPEC307 or an error of the merged store.
    pub(super) fn merge(self) -> Result<ArchivePlan, ArchiveError> {
        let Checked {
            mut recorded,
            change,
            archive,
            deltas,
            living,
            ..
        } = self.checked;
        let mut by_file: BTreeMap<&LivingFile, Vec<&Delta>> = BTreeMap::new();
        for delta in &deltas.items {
            by_file.entry(delta.file()).or_default().push(delta);
        }
        let mut merged: Vec<Merged> = by_file
            .iter()
            .map(|(file, members)| {
                merge_file(file, living.get(*file).and_then(Option::as_ref), members)
            })
            .collect();
        merged.sort_by_key(|file| file.file.path_text());
        let after = lint_merged(&mut recorded, &change, &archive, &merged)?;
        let refusals: Vec<Finding> = deltas
            .link_findings
            .iter()
            .cloned()
            .chain(merged.iter().filter_map(read_back))
            .chain(after.errors)
            .collect();
        if !refusals.is_empty() {
            return Err(ArchiveError::Refused(ordered(refusals)));
        }
        let folder = FolderMove::new(recorded.change_files()?);
        let files = merged
            .into_iter()
            .filter(|file| file.before.as_deref() != Some(file.after.as_str()))
            .map(|file| FilePlan::new(file.file, file.before, file.after))
            .collect();
        Ok(ArchivePlan::new(
            change,
            archive,
            files,
            folder,
            after.notes,
            Vec::new(),
        ))
    }
}

/// Archives `change`: the plan of what `alz spec archive` writes on `day`, or why there is none.
/// It asks `history` only for a MODIFIED or REMOVED block, once for each pair of a living file and
/// a commit, and only when nothing before it refused. It writes nothing and reads no clock.
///
/// # Errors
///
/// [`ArchiveError`]: the change is not open, a step refused (with the findings of that step only),
/// or the store or the history cannot be read.
pub fn archive<S: SpecSource>(
    source: &mut S,
    history: &mut impl History,
    change: &KebabName,
    day: UtcDay,
) -> Result<ArchivePlan, ArchiveError> {
    check(source, change, day)?.reconcile(history)?.merge()
}
