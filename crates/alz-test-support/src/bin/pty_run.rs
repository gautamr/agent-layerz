//! `pty-run [--deadline-ms N] [--stderr-on-terminal | --stderr-on-reopened-terminal |
//! --stderr-on-another-terminal] [--] program [argument...]`: runs the program with a
//! pseudo-terminal as its standard input and this process's own standard output and standard
//! error. With `--stderr-on-terminal` the terminal is the program's standard error too, as in a
//! person's window (`--stderr-on-reopened-terminal`: the same terminal opened again by its path;
//! `--stderr-on-another-terminal`: a second terminal), and what the program writes there is
//! forwarded to this process's standard error. What arrives on this process's standard input is typed into the terminal, and its end
//! is the terminal's end of file. The exit code is the program's, `128 + signal` for a signal,
//! 124 when the program was killed at the deadline and 125 for a usage or set-up error. The driver
//! keeps its end of the terminal open until it exits, so the terminal's hangup never ends it by a
//! signal in place of its code, whatever the order of its input closing and the program ending.

use std::io::Write;
use std::process::ExitCode;

#[cfg(unix)]
use alz_test_support::pty::{Invocation, run};

/// The exit code for an error of `pty-run` itself.
const DRIVER_ERROR: u8 = 125;

/// Writes one line to standard error; nowhere is left to report a failure to write it.
fn report(message: &dyn std::fmt::Display) {
    writeln!(std::io::stderr(), "pty-run: {message}").unwrap_or_default();
}

#[cfg(unix)]
fn main() -> ExitCode {
    match Invocation::parse(std::env::args_os().skip(1)) {
        Err(error) => {
            report(&error);
            ExitCode::from(DRIVER_ERROR)
        }
        Ok(invocation) => match run(&invocation, std::io::stdin()) {
            Ok(outcome) => ExitCode::from(outcome.exit_code()),
            Err(failure) => {
                report(&failure);
                ExitCode::from(DRIVER_ERROR)
            }
        },
    }
}

/// Pseudo-terminals are a Unix facility: on Windows the driver only says so (TASK-175.11), and the
/// tests that need it are `cfg(unix)`.
#[cfg(not(unix))]
fn main() -> ExitCode {
    report(&"not supported on Windows: there is no pseudo-terminal driver");
    ExitCode::from(DRIVER_ERROR)
}
