//! What `alz memory migrate` prints and records (spec §7.14 "Dry run, then apply", "Output"): the
//! lines of a plan, the ledger of a run and the name of its backup folder. Pure text: nothing here
//! touches the file system or the clock.
//!
//! Names come from the account folders, so they are untrusted: a note name is printed escaped
//! (§10.1 class 2, the text a person decides on), a folder path stripped (class 1). A secret
//! finding is printed by the rule's name and never its text.

use crate::memory::migrate::{
    Action, IndexChange, MigrationPlan, PlannedEntry, ProjectKey, SkipReason, Subject, TildePath,
};
use crate::untrusted_text::{Escaped, Stripped};

/// The lines Claude loads of `MEMORY.md` (target-facts §19.1).
pub const INDEX_LINES_LOADED: usize = 200;

/// Whether the plan is printed as a preview or as what was done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// Without `--apply`: nothing is written.
    DryRun,
    /// With `--apply`.
    Apply,
}

/// How many lines `bytes` has: each `\n` ends one, and text after the last `\n` is one more.
#[must_use]
pub fn line_count(bytes: &[u8]) -> usize {
    bytes.split_inclusive(|byte| *byte == b'\n').count()
}

/// The warning for a merged index longer than [`INDEX_LINES_LOADED`] lines, which Claude only
/// partly loads (spec §7.14 "The plan").
#[must_use]
pub fn long_index_warning(lines: usize) -> Option<String> {
    (lines > INDEX_LINES_LOADED).then(|| {
        format!("warning: MEMORY.md has {lines} lines; Claude loads the first {INDEX_LINES_LOADED}")
    })
}

fn escaped(text: &str) -> Escaped {
    Escaped::from_untrusted(text)
}

fn shown(path: &TildePath) -> Stripped {
    Stripped::from_untrusted(path.as_str())
}

fn subject_text(subject: &Subject) -> String {
    match subject {
        Subject::Note(name) => escaped(name.as_str()).to_string(),
        Subject::Entry(name) => escaped(name).to_string(),
        Subject::Folder => "the memory folder".to_owned(),
    }
}

/// The line of one planned entry (spec §7.14 "Output").
fn entry_line(entry: &PlannedEntry) -> String {
    let subject = subject_text(entry.subject());
    let from = shown(entry.from());
    match entry.action() {
        Action::Copy(_) => format!("copy {subject} (from {from})"),
        Action::Same => format!("same {subject} (from {from})"),
        Action::KeepBoth(new) => {
            format!(
                "keep both {subject} as {} (from {from})",
                escaped(new.name().as_str())
            )
        }
        Action::Skip(why) => format!("skip {subject} (from {from}): {}", reason_text(why)),
    }
}

fn reason_text(why: &SkipReason) -> String {
    why.to_string()
}

/// Every line a run prints on standard output, in order. `store` is the store's folder written
/// from `~/`, `sources` the memory folders that were read, `not_read` the lines for the folders
/// that exist and were not (already worded), `key` the project key.
///
/// A dry run ends with `to apply: alz memory migrate --apply <plan>`, or with `nothing to
/// migrate` when the plan writes nothing; an applied run is followed by the lines of its result,
/// which the caller adds.
#[must_use]
pub fn plan_lines(
    run: Run,
    store: &str,
    key: &ProjectKey,
    sources: &[TildePath],
    not_read: &[String],
    plan: &MigrationPlan,
) -> Vec<String> {
    let header = match run {
        Run::DryRun => format!(
            "memory migrate: {} (dry run)",
            Stripped::from_untrusted(store)
        ),
        Run::Apply => format!("memory migrate: {}", Stripped::from_untrusted(store)),
    };
    let key_line = format!("key: {}", escaped(key.as_str()));
    let source_lines = sources
        .iter()
        .map(|folder| format!("source: {}", shown(folder)));
    let not_read_lines = not_read.iter().cloned();
    let entry_lines = plan.entries().iter().map(entry_line);
    let index_lines = index_lines(plan);
    let tail = match (run, plan.is_nothing_to_migrate()) {
        (Run::DryRun, false) => Some(format!(
            "to apply: alz memory migrate --apply {}",
            plan.digest()
        )),
        (_, true) => Some("nothing to migrate".to_owned()),
        (Run::Apply, false) => None,
    };
    std::iter::once(header)
        .chain([key_line])
        .chain(source_lines)
        .chain(not_read_lines)
        .chain(entry_lines)
        .chain(index_lines)
        .chain(tail)
        .collect()
}

/// The lines about `MEMORY.md`: what is added, the warning about its length, and why it was left
/// as it is.
fn index_lines(plan: &MigrationPlan) -> Vec<String> {
    match plan.index() {
        IndexChange::Unchanged => Vec::new(),
        IndexChange::Create(write) | IndexChange::Merge(write) => std::iter::once(format!(
            "merge {}: {} lines added",
            Stripped::from_untrusted(write.name().as_str()),
            write.merged().added()
        ))
        .chain(long_index_warning(line_count(write.merged().bytes())))
        .collect(),
        IndexChange::Refused(why) => vec![format!("index: {why}")],
    }
}

/// The text of `ledger.txt` in the backup folder: one line for each file the run adds, the name
/// and the path it came from written from `~/`, separated by a tab, and for an index that did not
/// exist before, its name and `(new index)`. Undoing a run is restoring the backed-up `MEMORY.md`
/// and removing what the ledger lists.
#[must_use]
pub fn ledger(plan: &MigrationPlan) -> String {
    let files = plan.entries().iter().filter_map(|entry| {
        let new = match entry.action() {
            Action::Copy(new) | Action::KeepBoth(new) => Some(new),
            Action::Same | Action::Skip(_) => None,
        }?;
        let from = match entry.subject() {
            Subject::Note(name) => entry.from().join(name).to_string(),
            Subject::Entry(_) | Subject::Folder => entry.from().to_string(),
        };
        Some(format!("{}\t{from}\n", new.name()))
    });
    let created_index = match plan.index() {
        IndexChange::Create(write) => Some(format!("{}\t(new index)\n", write.name())),
        IndexChange::Unchanged | IndexChange::Merge(_) | IndexChange::Refused(_) => None,
    };
    files.chain(created_index).collect()
}

/// The name of a backup folder: the UTC time of the run as `YYYYMMDDTHHMMSSZ`, from seconds since
/// the Unix epoch.
#[must_use]
pub fn backup_folder_name(unix_seconds: u64) -> String {
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(i64::MAX / 2);
    let of_day = unix_seconds % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        of_day / 3600,
        of_day % 3600 / 60,
        of_day % 60
    )
}

/// The proleptic Gregorian date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = if month_part < 10 {
        month_part + 3
    } else {
        month_part - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::{INDEX_LINES_LOADED, backup_folder_name, line_count, long_index_warning};

    /// Spec §7.14 "Dry run, then apply": the backup folder is named by the UTC time.
    #[test]
    fn the_backup_folder_is_named_by_the_utc_time() {
        assert_eq!(backup_folder_name(0), "19700101T000000Z");
        assert_eq!(backup_folder_name(951_782_400 + 86_399), "20000229T235959Z");
        assert_eq!(backup_folder_name(1_796_136_844), "20261201T145404Z");
    }

    /// Spec §7.14 "The plan": a merged index longer than 200 lines gets the warning.
    #[test]
    fn an_index_over_200_lines_gets_the_warning_and_200_does_not() {
        let at_limit = "x\n".repeat(INDEX_LINES_LOADED);
        assert_eq!(long_index_warning(line_count(at_limit.as_bytes())), None);
        let over = format!("{at_limit}last");
        assert_eq!(
            long_index_warning(line_count(over.as_bytes())).as_deref(),
            Some("warning: MEMORY.md has 201 lines; Claude loads the first 200")
        );
    }

    #[test]
    fn lines_are_counted_with_or_without_a_final_line_feed() {
        assert_eq!(line_count(b""), 0);
        assert_eq!(line_count(b"a"), 1);
        assert_eq!(line_count(b"a\n"), 1);
        assert_eq!(line_count(b"a\n\nb"), 3);
    }
}
