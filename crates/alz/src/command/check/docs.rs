//! `alz check docs` (spec §9.5, §10.3): the documentation rules of the repository's `docs.role`.
//! It reads `layer.yaml` and `layer.lock` as every command does, walks the repository through the
//! repository-root capability, and writes nothing. Only this module decides its exit code.

use std::io::{self, BufWriter, Write};

use alz_core::docs_check::{Check, Outcome, Scope};
use alz_core::stack::docs::DocsSection;
use alz_core::{Code, Diagnostic, Diagnostics, Message, Stripped, Where};
use alz_io::RepoError;

use crate::command::Surroundings;
use crate::command::pipeline::{self, StackInputs};
use crate::report::emit_diagnostics;

/// How much output is gathered before it is written: findings are many small lines.
const OUTPUT_BUFFER: usize = 64 * 1024;

/// Runs `alz check docs` and returns the exit code: 0 when no rule found anything, 1 for any
/// finding or error.
pub fn run(surroundings: Surroundings<'_>, stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    match check(surroundings) {
        Err(diagnostics) => emit_diagnostics(&diagnostics, stderr),
        Ok((role, outcome)) => {
            let printed = print_findings(&outcome, stderr);
            let findings = outcome.findings().len();
            if findings == 0 {
                write_text(
                    stdout,
                    &format!(
                        "docs check passed: role {role}, {} files read\n",
                        outcome.files_read()
                    ),
                )
                .map_or(1, |()| printed)
            } else {
                let noun = if findings == 1 { "finding" } else { "findings" };
                write_text(stderr, &format!("docs check failed: {findings} {noun}\n"))
                    .map_or(1, |()| printed.max(1))
            }
        }
    }
}

/// Writes each finding to `stderr` as it is formatted, straight from the path and message it
/// shares, then the warnings: no diagnostic and no string is built for the whole list. The bytes
/// are those of `Outcome::diagnostics`. Returns the exit code of the diagnostics: 1 when a finding
/// was printed or the stream failed, else 0.
fn print_findings(outcome: &Outcome, stderr: &mut impl Write) -> u8 {
    let mut buffered = BufWriter::with_capacity(OUTPUT_BUFFER, &mut *stderr);
    let written = outcome
        .findings()
        .iter()
        .try_for_each(|finding| writeln!(buffered, "{finding}"))
        .and_then(|()| buffered.flush());
    drop(buffered);
    match written {
        Ok(()) => emit_diagnostics(&outcome.warnings(), stderr)
            .max(u8::from(!outcome.findings().is_empty())),
        Err(_) => 1,
    }
}

/// The role of the repository and what the rules found, or the problems that stopped the check.
fn check(surroundings: Surroundings<'_>) -> Result<(&'static str, Outcome), Diagnostics> {
    let StackInputs { files, .. } = pipeline::read_inputs(surroundings)?;
    let Some(section) = files.manifest.docs() else {
        return Err(Diagnostics::new().with(no_docs_section()));
    };
    let repository = pipeline::open_repository(surroundings)
        .map_err(|diagnostic| Diagnostics::new().with(diagnostic))?;
    let scope = Scope::of(
        section,
        files.lock.iter().flat_map(|lock| lock.files.keys()),
    );
    repository
        .scan_docs(&scope, Check::new(section, &scope), |check, entry| {
            check.see(&entry)
        })
        .map(Check::finish)
        .map(|outcome| (role_name(section), outcome))
        .map_err(|error| Diagnostics::new().with(listing_failure(&error)))
}

/// The error `docs` for a repository root that cannot be listed: the check cannot say anything
/// about the docs, so it stops.
fn listing_failure(error: &RepoError) -> Diagnostic {
    Diagnostic::error(
        Code::Docs,
        None,
        Message::new(Stripped::from_untrusted(&pipeline::chain(error))),
    )
}

fn role_name(section: &DocsSection) -> &'static str {
    section.role().as_str()
}

/// The error `docs` at `layer.yaml` for a manifest without a `docs` section, so that a CI step that
/// asks for the check cannot pass without running it.
fn no_docs_section() -> Diagnostic {
    Diagnostic::error(
        Code::Docs,
        Some(Where::repository_file(Stripped::from_untrusted(
            "layer.yaml",
        ))),
        Message::new("no docs section; add docs.role to check the docs (§9.5)"),
    )
}

fn write_text(stream: &mut impl Write, text: &str) -> io::Result<()> {
    stream.write_all(text.as_bytes())?;
    stream.flush()
}
