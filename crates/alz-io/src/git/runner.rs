//! The runner: the one way alz runs git for a layer source.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use alz_core::env::EnvVars;
use alz_core::git::{
    CloneTransport, GitVersion, ObjectCheck, ObjectContent, TreeEntry, UnreadableOutput,
    VersionRefusal, child_environment, history_environment, repository_environment,
};
use alz_core::lock::ObjectId;
use alz_core::path::SafeRelPath;
use alz_core::stack::GitRef;
use alz_core::{Code, Diagnostic, Message};
use thiserror::Error;

use super::call::{GitCall, Outcome, ReadScope};
use super::deadlines::Deadlines;
use super::detach::{COULD_NOT_RUN_GIT, Launcher};
use super::executable::find_git;
use super::failure::GitFailure;
use super::repository::{Answer, RepositoryCall};
use super::spawn::{self, Invocation};
use crate::EnvSnapshot;

/// A runner that could not be made.
#[derive(Debug, Error)]
pub enum GitRunnerError {
    /// The running executable, which starts git without a terminal, cannot be found or started.
    #[error("cannot find or start the running executable")]
    Executable(#[source] io::Error),
    /// The git on `PATH` is refused (spec §6 "Version").
    #[error("{0}")]
    Refused(#[from] VersionRefusal),
}

impl GitRunnerError {
    /// The error `git` that the spec gives for it, with no location (§6 "Git subprocesses").
    #[must_use]
    pub fn diagnostic(&self) -> Diagnostic {
        match self {
            Self::Refused(refusal) => refusal.diagnostic(),
            Self::Executable(_) => Diagnostic::error(
                Code::Git,
                None,
                Message::new("alz cannot find its own executable, which it needs to run git"),
            ),
        }
    }
}

/// Runs git for the sources of a stack. A runner exists only for a git that is at least
/// [`GitVersion::MINIMUM`], so no call can run before the version is checked. Each call is typed:
/// the caller names objects and paths by their types, never by a string of arguments.
#[derive(Debug)]
pub struct GitRunner {
    launcher: Launcher,
    /// The absolute path of the git that was checked, and that every call runs.
    git: PathBuf,
    environment: EnvVars,
    deadlines: Deadlines,
}

fn mismatch() -> GitFailure {
    GitFailure::Unreadable(UnreadableOutput::new("a result of another kind"))
}

impl GitRunner {
    /// A runner that starts git through the running executable, after checking the git version.
    ///
    /// # Errors
    ///
    /// [`GitRunnerError::Refused`] when git is older than 2.30, prints no version or cannot be
    /// found; [`GitRunnerError::Executable`] when the running executable is not known or cannot
    /// be started.
    pub fn new(environment: &EnvSnapshot, deadlines: Deadlines) -> Result<Self, GitRunnerError> {
        let launcher = Launcher::current_exe().map_err(GitRunnerError::Executable)?;
        Self::with_launcher(launcher, environment, deadlines)
    }

    /// A runner that starts git through `launcher`, after checking the git version. The git is
    /// the first executable `git` in an absolute folder of the snapshot's `PATH`, found once; the
    /// version check runs that git, and so does every later call.
    ///
    /// # Errors
    ///
    /// [`GitRunnerError::Refused`] with the [`VersionRefusal`] when no git is found, or git is
    /// older than 2.30 or prints no version; [`GitRunnerError::Executable`] when `launcher`
    /// cannot be started.
    pub fn with_launcher(
        launcher: Launcher,
        environment: &EnvSnapshot,
        deadlines: Deadlines,
    ) -> Result<Self, GitRunnerError> {
        let git = find_git(environment.vars().get("PATH")).ok_or(VersionRefusal::NotStarted)?;
        let runner = Self {
            launcher,
            git,
            environment: environment.vars().clone(),
            deadlines,
        };
        match runner.run(&GitCall::Version) {
            Ok(Outcome::Version(output)) => Ok(GitVersion::accept(&output).map(|_| runner)?),
            Ok(_)
            | Err(
                GitFailure::Io(_)
                | GitFailure::TimedOut { .. }
                | GitFailure::OutputTooLarge
                | GitFailure::Unreadable(_),
            ) => Err(VersionRefusal::Unreadable.into()),
            Err(GitFailure::Spawn(error)) => Err(GitRunnerError::Executable(error)),
            Err(GitFailure::Exited { status, .. }) => {
                Err(if status.code() == Some(i32::from(COULD_NOT_RUN_GIT)) {
                    VersionRefusal::NotStarted
                } else {
                    VersionRefusal::Unreadable
                }
                .into())
            }
        }
    }

    fn run(&self, call: &GitCall<'_>) -> Result<Outcome, GitFailure> {
        let arguments = call.arguments();
        let environment = child_environment(call.operation(), &self.environment);
        let completed = spawn::run(Invocation {
            launcher: &self.launcher,
            git: &self.git,
            arguments: &arguments,
            environment: &environment,
            directory: call.directory(),
            input: call.input(),
            deadline: if call.is_clone() {
                self.deadlines.clone
            } else {
                self.deadlines.other
            },
            stdout_limit: call.limit().bytes(),
            end_at_limit: false,
        })?;
        if completed.status.success() {
            if completed.stdout_truncated {
                return Err(GitFailure::OutputTooLarge);
            }
            call.read(&completed.stdout).map_err(GitFailure::from)
        } else if call.status_one_is_no_answer()
            && completed.status.code() == Some(1)
            && completed.stdout.is_empty()
        {
            Ok(Outcome::Object(None))
        } else {
            Err(GitFailure::Exited {
                status: completed.status,
                stderr: completed.stderr,
            })
        }
    }

    /// Runs a call on the repository being built (spec §9.4): its environment is
    /// [`repository_environment`], and the answer is whatever git did, success or not. A call
    /// that could not be started, outran its deadline or wrote more than alz accepts has no exit
    /// status in the answer.
    pub(super) fn run_repository(&self, call: &RepositoryCall<'_>) -> Answer {
        let arguments = call.arguments();
        let environment = repository_environment(&self.environment, call.messages());
        let finished = spawn::run(Invocation {
            launcher: &self.launcher,
            git: &self.git,
            arguments: &arguments,
            environment: &environment,
            directory: Some(call.directory()),
            input: None,
            deadline: self.deadlines.other,
            stdout_limit: call.limit(),
            end_at_limit: false,
        });
        match finished {
            Ok(done) if !done.stdout_truncated => Answer {
                code: done.status.code(),
                stdout: done.stdout,
                stderr: done.stderr,
            },
            Ok(_) | Err(_) => Answer::not_run(),
        }
    }

    /// How long one ordinary git call may take: the deadline of each history read is the shorter of
    /// this and what is left of the budget of the run.
    pub(super) const fn call_deadline(&self) -> Duration {
        self.deadlines.other
    }

    /// Runs a call that reads the history (spec §9.6 "Archive") on the repository being built: its
    /// environment is [`history_environment`], its deadline is `deadline`, and git's whole process
    /// group is ended once its output passes the call's limit. The answer is whatever git did,
    /// success or not.
    ///
    /// # Errors
    ///
    /// [`GitFailure`] when git cannot be started, a pipe fails, the deadline passes or the output
    /// passes the limit; git's standard error is never part of it.
    pub(super) fn run_history(
        &self,
        call: &RepositoryCall<'_>,
        deadline: Duration,
    ) -> Result<Answer, GitFailure> {
        let arguments = call.arguments();
        let environment = history_environment(&self.environment, call.messages());
        let done = spawn::run(Invocation {
            launcher: &self.launcher,
            git: &self.git,
            arguments: &arguments,
            environment: &environment,
            directory: Some(call.directory()),
            input: None,
            deadline,
            stdout_limit: call.limit(),
            end_at_limit: call.ends_at_limit(),
        })?;
        if done.stdout_truncated {
            Err(GitFailure::OutputTooLarge)
        } else if !done.stdout_ended {
            // A blob that was cut short would read as a changed or missing block.
            Err(GitFailure::Io(io::Error::other(
                "the output of git did not end after git did",
            )))
        } else {
            Ok(Answer {
                code: done.status.code(),
                stdout: done.stdout,
                stderr: done.stderr,
            })
        }
    }

    /// Clones `source` into `destination` without a checkout (`--no-checkout`): the files are
    /// read from the objects. A remote source is limited to `https` and `ssh`.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn clone_source(
        &self,
        transport: CloneTransport,
        source: &OsStr,
        destination: &Path,
    ) -> Result<(), GitFailure> {
        self.run(&GitCall::Clone {
            transport,
            source,
            destination,
        })
        .map(|_| ())
    }

    /// The commit that `rev` names in `repository`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn rev_parse_commit(
        &self,
        repository: &Path,
        scope: ReadScope,
        rev: &GitRef,
    ) -> Result<Option<ObjectId>, GitFailure> {
        match self.run(&GitCall::RevParseCommit {
            repository,
            scope,
            rev,
        })? {
            Outcome::Object(commit) => Ok(commit),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The tree of `commit` in `repository`, or `None` when there is none.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn rev_parse_tree(
        &self,
        repository: &Path,
        commit: &ObjectId,
    ) -> Result<Option<ObjectId>, GitFailure> {
        match self.run(&GitCall::RevParseTree { repository, commit })? {
            Outcome::Object(tree) => Ok(tree),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The top level of the work tree that holds `directory`.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn show_toplevel(&self, directory: &Path) -> Result<PathBuf, GitFailure> {
        match self.run(&GitCall::ShowToplevel { directory })? {
            Outcome::Path(path) => Ok(path),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The path of `directory` below the top level of its work tree, with a trailing `/`, or
    /// empty at the top.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn show_prefix(&self, directory: &Path) -> Result<OsString, GitFailure> {
        match self.run(&GitCall::ShowPrefix { directory })? {
            Outcome::Prefix(prefix) => Ok(prefix),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Path(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The entry of `path` in the tree of `commit`: none when the commit has no such path.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn ls_tree_at(
        &self,
        repository: &Path,
        commit: &ObjectId,
        path: &SafeRelPath,
    ) -> Result<Vec<TreeEntry>, GitFailure> {
        self.tree(&GitCall::LsTreeAt {
            repository,
            commit,
            path,
        })
    }

    /// Every file of `tree`, recursively, in git's order.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn ls_tree_recursive(
        &self,
        repository: &Path,
        tree: &ObjectId,
    ) -> Result<Vec<TreeEntry>, GitFailure> {
        self.tree(&GitCall::LsTreeRecursive { repository, tree })
    }

    fn tree(&self, call: &GitCall<'_>) -> Result<Vec<TreeEntry>, GitFailure> {
        match self.run(call)? {
            Outcome::Tree(entries) => Ok(entries),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// Whether `repository` holds each of `objects`, in the order asked.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn cat_file_batch_check(
        &self,
        repository: &Path,
        objects: &[ObjectId],
    ) -> Result<Vec<ObjectCheck>, GitFailure> {
        match self.run(&GitCall::CatFileBatchCheck {
            repository,
            objects,
        })? {
            Outcome::Checks(checks) => Ok(checks),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Contents(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The content of each of `objects`, in the order asked.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call.
    pub fn cat_file_batch(
        &self,
        repository: &Path,
        objects: &[ObjectId],
    ) -> Result<Vec<ObjectContent>, GitFailure> {
        match self.run(&GitCall::CatFileBatch {
            repository,
            objects,
        })? {
            Outcome::Contents(contents) => Ok(contents),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Lines(_) => Err(mismatch()),
        }
    }

    /// The tags named `layer-v*` in the repository that holds `directory`, the newest version
    /// first (`git tag --list 'layer-v*' --sort=-v:refname`), each as git printed it.
    ///
    /// # Errors
    ///
    /// The [`GitFailure`] of the call, such as `directory` not being in a repository.
    pub fn layer_tags(&self, directory: &Path) -> Result<Vec<OsString>, GitFailure> {
        match self.run(&GitCall::LayerTags { directory })? {
            Outcome::Lines(tags) => Ok(tags),
            Outcome::Nothing
            | Outcome::Version(_)
            | Outcome::Object(_)
            | Outcome::Path(_)
            | Outcome::Prefix(_)
            | Outcome::Tree(_)
            | Outcome::Checks(_)
            | Outcome::Contents(_) => Err(mismatch()),
        }
    }
}
