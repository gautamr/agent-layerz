//! `alz spec archive <id> [--dry-run]` (spec §9.6 "Archive", §10): merges one open change into the
//! living specs and architectures and moves its folder to `specs/archive/`.
//!
//! The command only wires. The plan is `alz_core::spec::archive`, which decides what is written and
//! why a run refuses; the history it needs is read through git by `alz_io::SpecHistory`, started
//! only when a block asks for it; and every read and write of the store goes through the locked
//! `specs/` handle of `alz-io`. Findings go to standard error, the diff and the summary to
//! standard output, and nothing reaches standard output before the checks that precede the first
//! write have passed.
//!
//! Exit 0 when the change was archived (or a dry run found nothing), 1 on a refusal or a failure, 2
//! for a usage error (an id that names no open change), 69 on Windows, where the command is not
//! available (§10.1).

use std::cell::OnceCell;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use alz_core::spec::{
    ArchiveError, ArchivePlan, CommitId, Finding, History, HistoryFailure, LivingFile, archive,
};
use alz_core::{Code, Diagnostic, Diagnostics, Message, Stripped, UtcDay, Where};
use alz_io::{
    ArchiveError as StoreError, CHANGED_SINCE_WRITTEN, Deadlines, GitRunner, GitRunnerError, Left,
    LockedSpecs, RepoRoot, SpecHistory, SpecsFolder, Undone, Unremoved, WriteFailure,
};
use clap::CommandFactory;
use clap::error::ErrorKind;

use crate::cli::{Cli, SpecArchiveArgs};
use crate::command::Surroundings;
use crate::command::pipeline;
use crate::report::{Rendered, emit_diagnostics};

/// Exit code of a command that is not available on this platform (§10.1).
pub const UNAVAILABLE: u8 = 69;

/// Runs `alz spec archive`.
pub fn run(
    args: &SpecArchiveArgs,
    surroundings: Surroundings<'_>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    if let Some(code) = refuse_on_windows(cfg!(windows), stderr) {
        return code;
    }
    let repository = match pipeline::open_repository(surroundings) {
        Ok(repository) => repository,
        Err(diagnostic) => return emit_diagnostics(&Diagnostics::new().with(diagnostic), stderr),
    };
    let day = match day_or_error(today()) {
        Ok(day) => day,
        Err(diagnostic) => return fail(diagnostic, stderr),
    };
    let root = match pipeline::working_directory(surroundings) {
        Ok(directory) => Path::new(directory.as_str()),
        Err(diagnostic) => return fail(diagnostic, stderr),
    };
    let run = Run {
        args,
        day,
        root,
        env: surroundings.env,
    };
    match repository.open_specs() {
        // A run that writes opens the folder only to lock it, and says so.
        Err(error) if args.dry_run => fail(store_error(&error), stderr),
        Err(error) => fail(store_error(&error.while_locking()), stderr),
        Ok(None) => run.without_specs(&repository, stdout, stderr),
        Ok(Some(specs)) if args.dry_run => run.dry(&specs, stdout, stderr),
        Ok(Some(specs)) => match specs.lock() {
            Ok(locked) => run.writing(&locked, stdout, stderr),
            Err(error) => fail(store_error(&error), stderr),
        },
    }
}

/// The refusal on Windows, before anything is read: the error `spec` and exit 69. `None` on any
/// other platform.
fn refuse_on_windows(is_windows: bool, stderr: &mut impl Write) -> Option<u8> {
    is_windows.then(|| {
        emit_diagnostics(
            &Diagnostics::new().with(Diagnostic::error(
                Code::Spec,
                None,
                Message::new("alz spec archive is not available on Windows"),
            )),
            stderr,
        );
        UNAVAILABLE
    })
}

/// The day of the run, or the error `spec` of a clock that gives none (spec §9.6 "Archive").
fn day_or_error(day: Option<UtcDay>) -> Result<UtcDay, Diagnostic> {
    day.ok_or_else(|| {
        Diagnostic::error(
            Code::Spec,
            None,
            Message::new(
                "cannot read the date: the clock of the system is before 1970 or too far ahead",
            ),
        )
    })
}

/// The UTC day of the run, read once when it starts.
fn today() -> Option<UtcDay> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| UtcDay::from_unix_seconds(elapsed.as_secs()))
}

/// What a run is given.
struct Run<'a> {
    args: &'a SpecArchiveArgs,
    day: UtcDay,
    root: &'a Path,
    env: &'a alz_io::EnvSnapshot,
}

/// Git, started when the first block needs the history of a file and not before, so that a change
/// that only adds runs no git and needs none on `PATH`.
struct LazyHistory<'a> {
    env: &'a alz_io::EnvSnapshot,
    root: &'a Path,
    runner: &'a OnceCell<Result<GitRunner, GitRunnerError>>,
    history: Option<SpecHistory<'a>>,
}

impl<'a> LazyHistory<'a> {
    /// The runner, started on the first call; a git that is refused stays refused for the run.
    fn runner(&self) -> Result<&'a GitRunner, HistoryFailure> {
        let cell: &'a OnceCell<Result<GitRunner, GitRunnerError>> = self.runner;
        cell.get_or_init(|| GitRunner::new(self.env, Deadlines::STANDARD))
            .as_ref()
            .map_err(|_refused| HistoryFailure::GitMissing)
    }
}

impl History for LazyHistory<'_> {
    fn file_at(
        &mut self,
        commit: &CommitId,
        file: &LivingFile,
    ) -> Result<alz_core::spec::AtCommit, HistoryFailure> {
        let runner = self.runner()?;
        let root = self.root;
        self.history
            .get_or_insert_with(|| SpecHistory::new(runner, root))
            .file_at(commit, file)
    }
}

impl Run<'_> {
    /// The plan, or the exit code of a run that has none, with everything printed.
    fn plan(
        &self,
        source: &mut impl alz_core::spec::SpecSource,
        stdout: &mut impl Write,
        stderr: &mut impl Write,
    ) -> Result<ArchivePlan, u8> {
        let runner = OnceCell::new();
        let mut history = LazyHistory {
            env: self.env,
            root: self.root,
            runner: &runner,
            history: None,
        };
        archive(source, &mut history, &self.args.change, self.day).map_err(|error| match error {
            ArchiveError::NoSuchChange(change) => Rendered::of(Cli::command().error(
                ErrorKind::ValueValidation,
                format!("no open change {change} in specs/changes/"),
            ))
            .emit(stdout, stderr),
            ArchiveError::Refused(findings) => {
                refused(&self.args.change.to_string(), findings, stdout, stderr)
            }
            ArchiveError::Unreadable(failure) => fail(
                Diagnostic::error(
                    Code::Spec,
                    Some(Where::repository_file(Stripped::from_untrusted(
                        &failure.path,
                    ))),
                    Message::new("cannot be read: ")
                        .then(Stripped::from_untrusted(&failure.kind.to_string())),
                ),
                stderr,
            ),
            ArchiveError::History(failure) => fail(
                // A git that was refused says why, as §6 does; any other failure says what it is.
                match runner.get() {
                    Some(Err(refused)) => refused.diagnostic(),
                    Some(Ok(_)) | None => Diagnostic::error(
                        Code::Git,
                        None,
                        Message::new(Stripped::from_untrusted(&failure.to_string())),
                    ),
                },
                stderr,
            ),
        })
    }

    /// `specs/` is missing, so no change is open: the usage error of an id that names none.
    fn without_specs(
        &self,
        repository: &RepoRoot,
        stdout: &mut impl Write,
        stderr: &mut impl Write,
    ) -> u8 {
        match self.plan(&mut repository.spec_reader(), stdout, stderr) {
            Ok(_plan) => fail(
                Diagnostic::error(
                    Code::Spec,
                    Some(Where::repository_file(Stripped::from_untrusted("specs/"))),
                    Message::new("cannot be read: the folder is missing"),
                ),
                stderr,
            ),
            Err(code) => code,
        }
    }

    /// `--dry-run`: the same reads and checks, no lock, and nothing written.
    fn dry(&self, specs: &SpecsFolder, stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
        let plan = match self.plan(&mut specs.reader(), stdout, stderr) {
            Ok(plan) => plan,
            Err(code) => return code,
        };
        if let Err(error) = specs.check(&plan) {
            return fail(store_error(&error), stderr);
        }
        print_findings(&plan, stderr);
        let summary = format!(
            "spec archive: dry run; {} would be archived to specs/archive/{}/ and {} would change; nothing written\n",
            self.args.change,
            plan.target().as_str(),
            files(plan.files_changed()),
        );
        show(&format!("{}{summary}", plan.patch()), stdout, stderr)
    }

    /// The run that writes, holding the lock.
    fn writing(
        &self,
        locked: &LockedSpecs,
        stdout: &mut impl Write,
        stderr: &mut impl Write,
    ) -> u8 {
        let plan = match self.plan(&mut locked.reader(), stdout, stderr) {
            Ok(plan) => plan,
            Err(code) => return code,
        };
        let prepared = match locked.prepare(&plan) {
            Ok(prepared) => prepared,
            Err(error) => return fail(store_error(&error), stderr),
        };
        print_findings(&plan, stderr);
        let change = self.args.change.to_string();
        if show(&plan.patch(), stdout, stderr) != 0 {
            // The folder it made stays only when it cannot be removed, and then it is said.
            if let Err(error) = prepared.abandon() {
                fail(store_error(&error), stderr);
            }
            return 1;
        }
        match prepared.write() {
            Ok(left) => {
                // The run is complete; a temporary name it could not remove is the person's to delete.
                emit_diagnostics(&left_warnings(&left), stderr);
                show(
                    &format!(
                        "spec archive: {change} archived to specs/archive/{}/; {} changed\n",
                        plan.target().as_str(),
                        files(plan.files_changed()),
                    ),
                    stdout,
                    stderr,
                )
            }
            Err(failure) => {
                emit_diagnostics(&write_failure(failure), stderr);
                show(&not_archived(&change), stdout, stderr).max(1)
            }
        }
    }
}

/// The summary of a write that failed and was undone.
fn not_archived(change: &str) -> String {
    format!("spec archive: {change} not archived; the change is still open\n")
}

/// `<n> file` or `<n> files`.
fn files(count: usize) -> String {
    format!("{count} file{}", if count == 1 { "" } else { "s" })
}

/// The notes and warnings of a plan, on standard error, before its diff.
fn print_findings(plan: &ArchivePlan, stderr: &mut impl Write) {
    let diagnostics: Diagnostics = plan
        .warnings()
        .iter()
        .cloned()
        .map(Finding::into_warning)
        .chain(plan.notes().iter().cloned().map(Finding::into_note))
        .collect();
    emit_diagnostics(&diagnostics, stderr);
}

/// A refusal: each finding on standard error, the count on standard output, exit 1.
fn refused(
    change: &str,
    findings: Vec<Finding>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    let count = findings.len();
    let diagnostics: Diagnostics = findings.into_iter().map(Finding::into_diagnostic).collect();
    let printed = emit_diagnostics(&diagnostics, stderr);
    let line = format!(
        "spec archive: {change} refused with {count} finding{}; nothing written\n",
        if count == 1 { "" } else { "s" }
    );
    show(&line, stdout, stderr).max(printed).max(1)
}

/// Writes `text` to standard output and returns 0, or says why it cannot and returns 1. An
/// unwritable output is a condition of the environment, not a bug in alz (decision-26).
fn show(text: &str, stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => 0,
        Err(failure) => {
            writeln!(stderr, "alz: cannot write its output: {failure}").unwrap_or_default();
            1
        }
    }
}

/// One error on standard error, exit 1, and nothing on standard output.
fn fail(diagnostic: Diagnostic, stderr: &mut impl Write) -> u8 {
    emit_diagnostics(&Diagnostics::new().with(diagnostic), stderr).max(1)
}

/// The error `spec` of a store error, at its path.
fn store_error(error: &StoreError) -> Diagnostic {
    Diagnostic::error(
        Code::Spec,
        Some(Where::repository_file(Stripped::from_untrusted(
            error.path(),
        ))),
        Message::new(Stripped::from_untrusted(&error.to_string())),
    )
}

/// What a failed write prints: the error at its path, what became of each file it wrote, then
/// each temporary file or folder it made and could not remove.
fn write_failure(failure: WriteFailure) -> Diagnostics {
    let WriteFailure {
        error,
        undone,
        left,
    } = failure;
    std::iter::once(store_error(&error))
        .chain(undone.iter().map(undone_line))
        .chain(left.iter().map(|left| left_line(left, Diagnostic::error)))
        .collect()
}

fn at(path: &str) -> Where {
    Where::repository_file(Stripped::from_untrusted(path))
}

/// What became of one file: restored, or what to do with it.
fn undone_line(file: &Undone) -> Diagnostic {
    let path = Some(at(file.path()));
    match file {
        Undone::Restored { .. } | Undone::Removed { .. } => {
            Diagnostic::note(Code::Spec, path, Message::new("restored"))
        }
        Undone::NotRestored { cause, .. } => Diagnostic::error(
            Code::Spec,
            path,
            Message::new("could not be restored: ")
                .then(Stripped::from_untrusted(cause))
                .then("; run git restore -- ")
                .then(Stripped::from_untrusted(file.path())),
        ),
        // Someone else edited a file the run created: it is theirs now, so no advice to delete it.
        Undone::NotRemoved {
            cause: Unremoved::Edited,
            ..
        } => Diagnostic::error(
            Code::Spec,
            path,
            Message::new("could not be restored: ").then(CHANGED_SINCE_WRITTEN),
        ),
        Undone::NotRemoved {
            cause: Unremoved::Failed(cause),
            ..
        } => Diagnostic::error(
            Code::Spec,
            path,
            Message::new("could not be removed: ")
                .then(Stripped::from_untrusted(cause))
                .then("; delete it"),
        ),
    }
}

/// What is left after a run that was complete: each a warning, as the archive is there.
fn left_warnings(left: &[Left]) -> Diagnostics {
    left.iter()
        .map(|left| left_line(left, Diagnostic::warning))
        .collect()
}

/// A temporary file or folder that a run made and could not remove, at the level `level` gives.
fn left_line(left: &Left, level: fn(Code, Option<Where>, Message) -> Diagnostic) -> Diagnostic {
    level(
        Code::Spec,
        Some(at(&left.path)),
        Message::new("could not be removed: ")
            .then(Stripped::from_untrusted(&left.cause))
            .then("; delete it"),
    )
}

#[cfg(test)]
mod tests {
    use alz_io::{ArchiveError, CHANGED_SINCE_WRITTEN, Left, Undone, Unremoved, WriteFailure};

    use alz_core::UtcDay;

    use super::{UNAVAILABLE, day_or_error, left_warnings, refuse_on_windows, write_failure};

    /// Spec §9.6 "Archive", §10.1: on Windows the command refuses before it reads anything, with
    /// the error `spec` and exit 69; on any other platform it does not refuse.
    #[test]
    fn on_windows_the_command_is_unavailable_with_exit_69_and_elsewhere_it_is_not() {
        let mut stderr = Vec::new();
        assert_eq!(refuse_on_windows(true, &mut stderr), Some(UNAVAILABLE));
        assert_eq!(UNAVAILABLE, 69);
        assert_eq!(
            String::from_utf8(stderr).expect("text"),
            "error [spec] alz spec archive is not available on Windows\n"
        );
        let mut silent = Vec::new();
        assert_eq!(refuse_on_windows(false, &mut silent), None);
        assert_eq!(silent.len(), 0);
    }

    /// Spec §9.6 "Archive": a clock that gives no date is the error `spec` `cannot read the date: the
    /// clock of the system is before 1970 or too far ahead`; one that gives a day gives it back.
    #[test]
    fn a_clock_that_gives_no_date_is_the_error_spec_with_its_message() {
        let day = UtcDay::from_unix_seconds(0).expect("a day");
        assert_eq!(day_or_error(Some(day)).expect("the day"), day);
        assert_eq!(
            day_or_error(None).expect_err("no day").to_string(),
            "error [spec] cannot read the date: the clock of the system is before 1970 or too far ahead"
        );
    }

    /// Spec §9.6 "Archive": a temporary file that a complete run could not remove is a warning at its
    /// path, with the advice to delete it, and the run still exits 0.
    #[test]
    fn a_temporary_file_left_by_a_complete_run_is_a_warning_to_delete_it() {
        let left = [Left {
            path: "specs/orders/.alz-1-1.tmp".to_owned(),
            cause: "permission denied".to_owned(),
        }];
        assert_eq!(
            left_warnings(&left)
                .iter()
                .map(|diagnostic| diagnostic.to_string() + "\n")
                .collect::<String>(),
            "warning [spec] specs/orders/.alz-1-1.tmp: could not be removed: permission denied; delete it\n"
        );
    }

    #[test]
    fn a_failed_write_ends_with_the_summary_that_the_change_is_still_open() {
        assert_eq!(
            super::not_archived("refunds"),
            "spec archive: refunds not archived; the change is still open\n"
        );
    }

    fn text(failure: WriteFailure) -> String {
        write_failure(failure)
            .iter()
            .map(|diagnostic| diagnostic.to_string() + "\n")
            .collect()
    }

    /// Spec §9.6 "Archive": after a write that failed, the error is printed at its path, then a line
    /// for each file: restored; could not be restored with the command that restores it; could not
    /// be removed with the advice to delete it; and, for a created file that someone edited, could
    /// not be restored with no advice to delete it. A temporary file or folder that was left is
    /// told the same way as a file that could not be removed.
    #[test]
    fn a_failed_write_prints_the_error_and_a_line_for_each_file_and_each_thing_left() {
        let failure = WriteFailure {
            error: ArchiveError::Write {
                path: "specs/orders/spec.md".to_owned(),
                source: std::io::Error::other("disk full"),
            },
            undone: vec![
                Undone::Restored {
                    path: "specs/orders/architecture.md".to_owned(),
                },
                Undone::NotRestored {
                    path: "specs/orders/spec.md".to_owned(),
                    cause: "permission denied".to_owned(),
                },
                Undone::Removed {
                    path: "specs/returns/spec.md".to_owned(),
                },
                Undone::NotRemoved {
                    path: "specs/returns/architecture.md".to_owned(),
                    cause: Unremoved::Failed("permission denied".to_owned()),
                },
                Undone::NotRemoved {
                    path: "specs/returns/notes.md".to_owned(),
                    cause: Unremoved::Edited,
                },
            ],
            left: vec![Left {
                path: "specs/orders/.alz-1234".to_owned(),
                cause: "permission denied".to_owned(),
            }],
        };
        assert_eq!(
            text(failure),
            format!(
                "error [spec] specs/orders/spec.md: cannot be written: disk full\n\
                 note [spec] specs/orders/architecture.md: restored\n\
                 error [spec] specs/orders/spec.md: could not be restored: permission denied; run git restore -- specs/orders/spec.md\n\
                 note [spec] specs/returns/spec.md: restored\n\
                 error [spec] specs/returns/architecture.md: could not be removed: permission denied; delete it\n\
                 error [spec] specs/returns/notes.md: could not be restored: {CHANGED_SINCE_WRITTEN}\n\
                 error [spec] specs/orders/.alz-1234: could not be removed: permission denied; delete it\n"
            )
        );
    }
}
