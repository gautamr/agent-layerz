//! `alz check --lock-only` (spec §10.4): the repository against `layer.lock` alone. It reads
//! `layer.yaml`, the lock, the files the lock lists, the managed folders and the in-repository
//! layers through the repository root, and never builds a stack resolver, a cache location, a git
//! runner or an identity step. It writes nothing.
//!
//! It is a drift check, not a security check: the lock is repository content, so an edited lock
//! with edited files passes.

use std::io::{self, Write};

use alz_core::lock::ContentHash;
use alz_core::render::lock_check::{
    Evidence, check_against_lock, paths_to_observe, refuse_uncommitted,
};
use alz_core::render::territory::Territory;
use alz_core::stack::Source;
use alz_core::target::Registry;
use alz_core::{Code, Diagnostic, Diagnostics, Message, Stripped, Where};
use alz_io::working_tree_layer;

use crate::command::Surroundings;
use crate::command::pipeline::{self, StackInputs};
use crate::report::emit_diagnostics;

/// The file that hides the generated `AGENTS.md` from Codex (target-facts §8.4).
const OVERRIDE_FILE: &str = "AGENTS.override.md";

/// Runs `alz check --lock-only` and returns the exit code.
pub fn run(surroundings: Surroundings<'_>, stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    match compare(surroundings) {
        Verdict::Stopped(diagnostics) => emit_diagnostics(&diagnostics, stderr),
        Verdict::Drifted(diagnostics) => {
            let code = emit_diagnostics(&diagnostics, stderr);
            write_text(
                stderr,
                "check failed: run `alz build` and commit the result\n",
            )
            .map_or(1, |()| code.max(1))
        }
        Verdict::Passed { files } => write_text(
            stdout,
            &format!(
                "check passed (lock only): {files} generated files match layer.lock; the layers were not read\n"
            ),
        )
        .map_or(1, |()| 0),
    }
}

/// How the comparison ended.
enum Verdict {
    /// A file could not be read or the manifest refuses the comparison: the problems, and no
    /// comparison was made.
    Stopped(Diagnostics),
    /// The repository differs from the lock: every difference.
    Drifted(Diagnostics),
    /// The repository matches the lock, which lists `files` files.
    Passed { files: usize },
}

fn compare(surroundings: Surroundings<'_>) -> Verdict {
    let directory = match pipeline::working_directory(surroundings) {
        Ok(directory) => directory,
        Err(diagnostic) => return Verdict::Stopped(Diagnostics::new().with(diagnostic)),
    };
    let repository = match pipeline::open_repository(surroundings) {
        Ok(repository) => repository,
        Err(diagnostic) => return Verdict::Stopped(Diagnostics::new().with(diagnostic)),
    };
    let StackInputs {
        files, lock_bytes, ..
    } = match pipeline::read_inputs(surroundings) {
        Ok(inputs) => inputs,
        Err(diagnostics) => return Verdict::Stopped(diagnostics),
    };
    let manifest = files.manifest;
    if let Some(refusal) = refuse_uncommitted(&manifest) {
        return Verdict::Stopped(Diagnostics::new().with(refusal));
    }
    let (Some(lock), Some(lock_bytes)) = (files.lock, lock_bytes) else {
        return Verdict::Drifted(Diagnostics::new().with(lock_missing()));
    };
    let territory = Territory::of(&manifest, &Registry::builtin());
    let disk = match repository.observe_paths(
        &paths_to_observe(&lock, &territory),
        territory.managed_folders(),
    ) {
        Ok(disk) => disk,
        Err(error) => {
            return Verdict::Stopped(Diagnostics::new().with(pipeline::write_failure(&error)));
        }
    };
    let layers = manifest
        .stack()
        .iter()
        .filter(|entry| entry.pin().is_none())
        .filter_map(|entry| match entry.source() {
            Source::Path { dir } if entry.source().repository_folder().is_some() => {
                Some((entry.source().clone(), dir))
            }
            Source::Path { .. } | Source::Git { .. } | Source::GitHub { .. } => None,
        })
        .map(|(source, dir)| {
            working_tree_layer(
                surroundings.env,
                directory,
                dir,
                &Stripped::from_untrusted(&source.to_string()),
            )
            .map(|contents| (source, ContentHash::of(&contents.files())))
        })
        .fold(
            (Vec::new(), Diagnostics::new()),
            |(layers, problems), walked| match walked {
                Ok(layer) => (layers.into_iter().chain([layer]).collect(), problems),
                Err(more) => (layers, problems.merge(more)),
            },
        );
    let (layers, walk_problems) = layers;
    if walk_problems.has_errors() {
        return Verdict::Stopped(walk_problems);
    }
    let shadowing = match repository.files_named(OVERRIDE_FILE) {
        Ok(found) => found,
        Err(error) => {
            return Verdict::Stopped(Diagnostics::new().with(pipeline::write_failure(&error)));
        }
    };
    let checked = check_against_lock(&Evidence {
        lock: &lock,
        lock_bytes: &lock_bytes,
        manifest: &manifest,
        territory: &territory,
        disk: &disk,
        repo_layers: &layers,
        shadowing: &shadowing,
    });
    if checked.passed() {
        Verdict::Passed {
            files: checked.files(),
        }
    } else {
        Verdict::Drifted(checked.diagnostics())
    }
}

/// The error `check` at `layer.lock` for a repository without one.
fn lock_missing() -> Diagnostic {
    Diagnostic::error(
        Code::Check,
        Some(Where::repository_file(Stripped::from_untrusted(
            "layer.lock",
        ))),
        Message::new("missing"),
    )
}

fn write_text(stream: &mut impl Write, text: &str) -> io::Result<()> {
    stream.write_all(text.as_bytes())?;
    stream.flush()
}
