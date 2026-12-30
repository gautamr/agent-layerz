//! `alz spec lint` (spec §9.6, §10): checks the spec store of the repository in the working
//! directory. It reads only the repository, through the repository-root capability, never follows a
//! link, starts no process and writes nothing. Each finding goes to standard error as the error
//! `spec`, in the fixed order of the report; the summary goes to standard output.
//!
//! Exit 0 when no error was found, 1 on any finding or when the store cannot be read, 2 for a usage
//! error (an unknown option, or a `--change` that names no open change).

use std::io::Write;

use alz_core::spec::{LintError, LintOptions, Report, Scope, lint};
use alz_core::{Code, Diagnostic, Diagnostics, Message, Stripped, Where};
use clap::CommandFactory;
use clap::error::ErrorKind;

use crate::cli::{Cli, SpecLintArgs};
use crate::command::Surroundings;
use crate::command::pipeline;
use crate::report::{Rendered, emit_diagnostics};

/// Runs `alz spec lint`.
pub fn run(
    args: &SpecLintArgs,
    surroundings: Surroundings<'_>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    let repository = match pipeline::open_repository(surroundings) {
        Ok(repository) => repository,
        Err(diagnostic) => return emit_diagnostics(&Diagnostics::new().with(diagnostic), stderr),
    };
    let options = LintOptions {
        scope: args.change.clone().map(|change| Scope {
            change,
            gate: args.gate.map(Into::into),
        }),
        scenarios: args.scenarios,
    };
    match lint(&mut repository.spec_reader(), &options) {
        Ok(report) => print(&report, stdout, stderr),
        Err(LintError::NoSuchChange(change)) => Rendered::of(Cli::command().error(
            ErrorKind::ValueValidation,
            format!("no open change {change} in specs/changes/"),
        ))
        .emit(stdout, stderr),
        Err(LintError::Unreadable(failure)) => emit_diagnostics(
            &Diagnostics::new().with(Diagnostic::error(
                Code::Spec,
                Some(Where::repository_file(Stripped::from_untrusted(
                    &failure.path,
                ))),
                Message::new("cannot be read: ")
                    .then(Stripped::from_untrusted(&failure.kind.to_string())),
            )),
            stderr,
        )
        .max(1),
    }
}

/// The summary line and the files with open markers, for standard output.
fn summary(report: &Report) -> String {
    let findings = report.findings().len();
    let open: usize = report.open_markers().iter().map(|(_, count)| count).sum();
    let head = format!(
        "spec lint: {} files read, {findings} {}, {open} open clarification {}\n",
        report.files_read(),
        if findings == 1 { "finding" } else { "findings" },
        if open == 1 { "marker" } else { "markers" },
    );
    report
        .open_markers()
        .iter()
        .fold(head, |text, (path, count)| {
            format!(
                "{text}  {}: {count} open clarification {}\n",
                Stripped::from_untrusted(path),
                if *count == 1 { "marker" } else { "markers" }
            )
        })
}

fn print(report: &Report, stdout: &mut impl Write, stderr: &mut impl Write) -> u8 {
    let diagnostics: Diagnostics = report
        .findings()
        .iter()
        .cloned()
        .map(alz_core::spec::Finding::into_diagnostic)
        .collect();
    let printed = emit_diagnostics(&diagnostics, stderr);
    let summarised = stdout
        .write_all(summary(report).as_bytes())
        .and_then(|()| stdout.flush());
    match summarised {
        Ok(()) => printed,
        Err(failure) => {
            // An unwritable output is a condition of the environment: exit 1, not 70, which
            // decision-26 keeps for a bug in alz. If standard error is the broken stream there is
            // nowhere left to say so, and the exit code still does.
            writeln!(stderr, "alz: cannot write its output: {failure}").unwrap_or_default();
            printed.max(1)
        }
    }
}
