//! The history of the living spec files, read through git (spec §9.6 "Archive" 3): one
//! `git cat-file blob` for each pair of a file and a commit, after one preflight that tells a
//! folder git does not take as a repository from a file a commit lacks.
//!
//! The calls run through the runner of §6 with [`history_environment`](alz_core::git::history_environment):
//! no replace ref, no lazy fetch, no transport, no index, hook, filter, textconv or pager. Each
//! call ends git's whole process group once its output passes 1 MiB. All the calls of one run,
//! the preflight included, share a budget of 300 seconds.

use std::path::Path;
use std::time::{Duration, Instant};

use alz_core::spec::{AtCommit, CommitId, History, HistoryFailure, LivingFile, Why};

use super::failure::GitFailure;
use super::repository::{Answer, RepositoryCall};
use super::runner::GitRunner;

/// What a run of `alz spec archive` may spend on git in all: 300 seconds.
pub const HISTORY_BUDGET: Duration = Duration::from_secs(300);

/// The exit status of the launcher copy that could not run git, as a shell's "command not found".
const COULD_NOT_RUN_GIT: i32 = 127;

/// How one call ended, when it ended by itself.
enum Called {
    /// Git ran and exited.
    Answered(Answer),
    /// Git wrote more than the call accepts, and its process group was ended.
    TooLarge,
}

/// The history of the spec files of the repository at `root`, as a [`History`]. The clock of the
/// budget starts at the first read.
#[derive(Debug)]
pub struct SpecHistory<'a> {
    runner: &'a GitRunner,
    root: &'a Path,
    budget: Duration,
    started: Option<Instant>,
    preflight_passed: bool,
}

impl<'a> SpecHistory<'a> {
    /// The history of the repository at `root`, read by `runner`, with the budget of 300 seconds.
    #[must_use]
    pub const fn new(runner: &'a GitRunner, root: &'a Path) -> Self {
        Self {
            runner,
            root,
            budget: HISTORY_BUDGET,
            started: None,
            preflight_passed: false,
        }
    }

    /// The same history with another budget, so that a test need not wait 300 seconds.
    #[must_use]
    pub const fn with_budget(self, budget: Duration) -> Self {
        Self { budget, ..self }
    }

    /// The deadline of the next call, and whether the budget and not the call's own limit set it.
    /// The clock starts with the first call.
    fn next_deadline(&mut self) -> Result<(Duration, bool), HistoryFailure> {
        let started = *self.started.get_or_insert_with(Instant::now);
        let left = self
            .budget
            .checked_sub(started.elapsed())
            .filter(|left| !left.is_zero())
            .ok_or(HistoryFailure::BudgetSpent)?;
        let each = self.runner.call_deadline();
        Ok(if left < each {
            (left, true)
        } else {
            (each, false)
        })
    }

    /// Runs one call within the budget.
    fn run(
        &mut self,
        call: &RepositoryCall<'_>,
        at: Option<(&CommitId, &LivingFile)>,
    ) -> Result<Called, HistoryFailure> {
        let (deadline, by_budget) = self.next_deadline()?;
        match self.runner.run_history(call, deadline) {
            Ok(answer) => Ok(Called::Answered(answer)),
            Err(GitFailure::OutputTooLarge) => Ok(Called::TooLarge),
            Err(GitFailure::Spawn(_)) => Err(HistoryFailure::GitMissing),
            Err(GitFailure::TimedOut { .. }) if by_budget => Err(HistoryFailure::BudgetSpent),
            Err(GitFailure::TimedOut { .. }) => Err(at.map_or(
                HistoryFailure::PreflightTimedOut,
                |(commit, file)| HistoryFailure::TimedOut {
                    file: file.clone(),
                    commit: commit.clone(),
                },
            )),
            Err(GitFailure::Io(_) | GitFailure::Exited { .. } | GitFailure::Unreadable(_)) => Err(
                at.map_or(HistoryFailure::PreflightUnreadable, |(commit, file)| {
                    HistoryFailure::Unreadable {
                        file: file.clone(),
                        commit: commit.clone(),
                    }
                }),
            ),
        }
    }

    /// The preflight: `git rev-parse --git-dir` in the root, once, before the first read.
    fn preflight(&mut self) -> Result<(), HistoryFailure> {
        if self.preflight_passed {
            return Ok(());
        }
        let called = self.run(&RepositoryCall::GitDir { root: self.root }, None)?;
        match called {
            Called::Answered(Answer { code: Some(0), .. }) => {
                self.preflight_passed = true;
                Ok(())
            }
            Called::Answered(Answer {
                code: Some(COULD_NOT_RUN_GIT),
                ..
            }) => Err(HistoryFailure::GitMissing),
            Called::Answered(_) | Called::TooLarge => Err(HistoryFailure::NotARepository),
        }
    }
}

impl History for SpecHistory<'_> {
    fn file_at(
        &mut self,
        commit: &CommitId,
        file: &LivingFile,
    ) -> Result<AtCommit, HistoryFailure> {
        self.preflight()?;
        let called = self.run(
            &RepositoryCall::BlobAt {
                root: self.root,
                commit,
                file,
            },
            Some((commit, file)),
        )?;
        // More than 1 MiB on standard output ended the call: the file is too large there.
        let Called::Answered(answer) = called else {
            return Ok(AtCommit::Unavailable(Why::TooLarge));
        };
        Ok(match answer.code {
            Some(0) => String::from_utf8(answer.stdout)
                .map_or(AtCommit::Unavailable(Why::NotUtf8), AtCommit::Text),
            Some(COULD_NOT_RUN_GIT) => return Err(HistoryFailure::GitMissing),
            Some(_) | None => AtCommit::Unavailable(Why::ExitedWithError),
        })
    }
}
