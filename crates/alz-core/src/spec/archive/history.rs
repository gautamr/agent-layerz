//! The port through which archive reads the history (spec §9.6 "Archive" 3). `alz-core` asks and
//! does no I/O: `alz-io` implements it over the git runner, with one `git cat-file blob` for each
//! pair of a file and a commit.

use thiserror::Error;

use crate::spec::archive::file::LivingFile;
use crate::spec::names::CommitId;

/// Why git could not give a file at a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Git exited with an error: an unknown commit, a file the commit lacks, a commit or blob that a
    /// shallow or partial clone does not hold.
    ExitedWithError,
    /// The file is larger than 1 MiB.
    TooLarge,
    /// The file is not valid UTF-8.
    NotUtf8,
}

/// A living file as it was at a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AtCommit {
    /// The whole file.
    Text(String),
    /// Git could not give it (SPEC302).
    Unavailable(Why),
}

/// Why the history cannot be read at all, which ends the run with no plan and no finding of a rule.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HistoryFailure {
    /// The folder is not one that git takes as a repository.
    #[error("cannot read the history of specs/: git does not take this folder as a repository")]
    NotARepository,
    /// Git cannot be started: the message of §6, which is what the command prints.
    #[error("alz needs git 2.30 or later; found none")]
    GitMissing,
    /// The budget of 300 seconds for all the reads of the run is spent.
    #[error("cannot read the history of specs/: git did not finish within 300 seconds")]
    BudgetSpent,
    /// The preflight outlived its deadline.
    #[error("cannot read the history of specs/: git did not finish within 120 seconds")]
    PreflightTimedOut,
    /// The output of the preflight could not be read: a pipe failed, or the output did not end.
    #[error("cannot read the history of specs/: the output of git could not be read")]
    PreflightUnreadable,
    /// The output of one read could not be read: a pipe failed, or the output did not end after git
    /// did, so it may be only a part of the file.
    #[error("cannot read {file} at {commit}: the output of git could not be read", commit = .commit.as_str())]
    Unreadable {
        /// The file that was read.
        file: LivingFile,
        /// The commit it was read at.
        commit: CommitId,
    },
    /// One read outlived its deadline.
    #[error("cannot read {file} at {commit}: git did not finish within 120 seconds", commit = .commit.as_str())]
    TimedOut {
        /// The file that was read.
        file: LivingFile,
        /// The commit it was read at.
        commit: CommitId,
    },
}

/// Gives a living file as it was at a commit.
pub trait History {
    /// The text of `file` at `commit`, asked once for each pair of a file and a commit. The limit of
    /// 1 MiB for a file is the implementation's: it answers `Unavailable(TooLarge)` for a larger one,
    /// and archive takes whatever text it is given to be within it.
    ///
    /// # Errors
    ///
    /// [`HistoryFailure`] when the history cannot be read at all.
    fn file_at(&mut self, commit: &CommitId, file: &LivingFile)
    -> Result<AtCommit, HistoryFailure>;
}

#[cfg(test)]
mod tests {
    use crate::git::VersionRefusal;

    use super::HistoryFailure;

    /// Spec §9.6 "Archive": a git that cannot be started is the error `git` of §6, and the history
    /// failure says the same words, so it is the same message whichever of the two reports it.
    #[test]
    fn a_git_that_cannot_be_started_says_what_section_6_says() {
        assert_eq!(
            VersionRefusal::NotStarted.diagnostic().to_string(),
            format!("error [git] {}", HistoryFailure::GitMissing),
        );
    }
}
