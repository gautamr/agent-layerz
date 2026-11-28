//! A pseudo-terminal driver for tests of programs that run only for a person at a terminal.
//!
//! [`run`] gives a program a pseudo-terminal as its standard input, with the terminal as its
//! controlling terminal in a session of its own, and forwards the bytes of an input stream to that
//! terminal. The program's standard output and standard error stay the driver's own, so a test
//! that starts the `pty-run` binary with pipes still tells the two streams apart; a
//! [`StandardError`] other than the driver's puts the program's standard error on that terminal
//! or on a second one, as in a person's window, and forwards what is written there to the
//! driver's standard error. The bytes a test
//! sends are what a person types: a line, Ctrl-C (`0x03`), or the end of input, which the driver
//! sends as the terminal's end-of-file character (`0x04`) once the input stream ends.
//!
//! The terminal's echo of what is typed is read and dropped, so a full terminal buffer never
//! blocks the program. Everything is rustix and the standard library; there is no `unsafe` code.

mod invocation;
mod outcome;
mod terminal;

pub use invocation::{DEFAULT_DEADLINE, Invocation, StandardError, UsageError};
pub use outcome::{DEADLINE_CODE, Outcome};

use std::fs::File;
use std::io::{self, Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use rustix::process::{Pid, Signal, kill_process_group};
use rustix::termios::{OptionalActions, OutputModes, tcgetattr, tcsetattr, tcsetpgrp};

/// The terminal's end-of-file character in its default settings.
const END_OF_FILE: u8 = 0x04;

/// What stops the driver from running the program.
#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    /// The terminal pair or the session could not be made.
    #[error("cannot set up the pseudo-terminal: {0}")]
    Terminal(#[source] io::Error),
    /// The program could not be started.
    #[error("cannot start the program: {0}")]
    Start(#[source] io::Error),
    /// The terminal could not be handed to the program's process group.
    #[error("cannot give the terminal to the program: {0}")]
    Foreground(#[source] io::Error),
    /// Waiting for the program failed.
    #[error("cannot wait for the program: {0}")]
    Wait(#[source] io::Error),
}

/// What stops the driver from running the program, as [`run`] reports it.
///
/// The driver's end of the terminal stays open until the process ends, so the error can be
/// reported and the exit code chosen before any hangup of the terminal.
#[derive(Debug, thiserror::Error)]
#[error("{error}")]
pub struct Failure {
    #[source]
    error: PtyError,
}

impl Failure {
    /// What went wrong.
    #[must_use]
    pub fn error(&self) -> &PtyError {
        &self.error
    }
}

/// Runs the program on a new pseudo-terminal, feeding it the bytes of `input`, and reports how it
/// ended. At the end of `input` the terminal's end-of-file character is sent once. The program's
/// process group is killed if it runs past the invocation's deadline.
///
/// This makes the calling process the leader of a new session. Call it from a process made for
/// the purpose, as `pty-run` is, never from a test process.
///
/// # Errors
///
/// A [`Failure`] for each step that can fail before the program ends.
pub fn run(invocation: &Invocation, input: impl Read + Send + 'static) -> Result<Outcome, Failure> {
    let pair = terminal::open_pair().map_err(PtyError::Terminal);
    pair.and_then(|pair| {
        terminal::keep_open_until_exit(&pair.master).map_err(PtyError::Terminal)?;
        let errors =
            ErrorStream::of(invocation.standard_error(), &pair).map_err(PtyError::Terminal)?;
        let child = start(invocation, &pair, &errors)?;
        wait_for(invocation, input, pair, errors, child)
    })
    .map_err(|error| Failure { error })
}

/// Where the program's standard error goes, with the terminal it needs made.
enum ErrorStream {
    Driver,
    SameTerminal,
    /// The same terminal, opened again by its path.
    ReopenedTerminal(std::os::fd::OwnedFd),
    AnotherTerminal(terminal::Pair),
}

impl ErrorStream {
    fn of(wanted: StandardError, pair: &terminal::Pair) -> io::Result<Self> {
        match wanted {
            StandardError::Driver => Ok(Self::Driver),
            StandardError::Terminal => Ok(Self::SameTerminal),
            StandardError::ReopenedTerminal => {
                terminal::reopen_slave(&pair.master).map(Self::ReopenedTerminal)
            }
            StandardError::AnotherTerminal => terminal::open_pair().map(Self::AnotherTerminal),
        }
    }
}

/// Starts the program on the terminal and makes its group the foreground group.
fn start(
    invocation: &Invocation,
    pair: &terminal::Pair,
    errors: &ErrorStream,
) -> Result<Child, PtyError> {
    terminal::take_as_controlling_terminal(&pair.slave).map_err(PtyError::Terminal)?;
    let program_input = pair.slave.try_clone().map_err(PtyError::Terminal)?;
    let program_errors = match errors {
        ErrorStream::Driver => Stdio::inherit(),
        ErrorStream::SameTerminal => written_as_is(&pair.slave)?,
        ErrorStream::ReopenedTerminal(slave) => written_as_is(slave)?,
        ErrorStream::AnotherTerminal(other) => written_as_is(&other.slave)?,
    };
    let mut child = Command::new(invocation.program())
        .args(invocation.arguments())
        .stdin(Stdio::from(program_input))
        .stderr(program_errors)
        // Its own process group, so that the interrupt key reaches the program and not the driver.
        .process_group(0)
        .spawn()
        .map_err(PtyError::Start)?;
    let group = Pid::from_child(&child);
    give_foreground(&pair.slave, group, &mut child).inspect_err(|_| kill_group(group))?;
    Ok(child)
}

/// The program's end of a terminal as its standard error, set to write a line feed as it is, not
/// as a carriage return and a line feed, so what the program writes reaches a test as written.
fn written_as_is(slave: &std::os::fd::OwnedFd) -> Result<Stdio, PtyError> {
    let mut settings = tcgetattr(slave).map_err(|error| PtyError::Terminal(error.into()))?;
    settings.output_modes.remove(OutputModes::OPOST);
    tcsetattr(slave, OptionalActions::Now, &settings)
        .map_err(|error| PtyError::Terminal(error.into()))?;
    slave
        .try_clone()
        .map(Stdio::from)
        .map_err(PtyError::Terminal)
}

/// How long the driver waits, after the program ended, for the terminal's last output to be
/// forwarded.
const LAST_OUTPUT: Duration = Duration::from_secs(2);

/// Feeds the terminal, drains its echo and waits for the program until the deadline. What the
/// program writes to a terminal that is its standard error is forwarded to the driver's own.
fn wait_for(
    invocation: &Invocation,
    input: impl Read + Send + 'static,
    pair: terminal::Pair,
    errors: ErrorStream,
    child: Child,
) -> Result<Outcome, PtyError> {
    let group = Pid::from_child(&child);
    let terminal::Pair { master, slave } = pair;
    let typed = File::from(master.try_clone().map_err(PtyError::Terminal)?);
    let echoed = File::from(master);
    thread::spawn(move || type_into(input, typed));
    let (written, last_output) = mpsc::channel();
    let (other_slave, waits) = match errors {
        ErrorStream::Driver => {
            spawn_drain(echoed, false, None);
            (None, false)
        }
        ErrorStream::SameTerminal => {
            spawn_drain(echoed, true, Some(written));
            (None, true)
        }
        ErrorStream::ReopenedTerminal(reopened) => {
            spawn_drain(echoed, true, Some(written));
            (Some(reopened), true)
        }
        ErrorStream::AnotherTerminal(other) => {
            spawn_drain(echoed, false, None);
            spawn_drain(File::from(other.master), true, Some(written));
            (Some(other.slave), true)
        }
    };

    let (ended, waited) = mpsc::channel();
    let mut child = child;
    thread::spawn(move || {
        // The receiver is gone only after the deadline, when nobody wants the status any more.
        drop(ended.send(child.wait()));
    });
    match waited.recv_timeout(invocation.deadline()) {
        Ok(status) => {
            // With the driver's own ends of the program's terminals closed, each drain ends once
            // everything written has been read.
            drop((slave, other_slave));
            if waits {
                last_output.recv_timeout(LAST_OUTPUT).unwrap_or_default();
            }
            status.map(Outcome::of).map_err(PtyError::Wait)
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            kill_group(group);
            Ok(Outcome::KilledAtDeadline)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(PtyError::Wait(io::Error::other(
            "the thread that waits for the program ended",
        ))),
    }
}

/// Reads a terminal on a thread of its own; `done` is told when the terminal has hung up.
fn spawn_drain(terminal: File, forward: bool, done: Option<mpsc::Sender<()>>) {
    thread::spawn(move || {
        drain(terminal, forward);
        // Nobody listens once the driver has stopped waiting for the last output.
        if let Some(done) = done {
            done.send(()).unwrap_or_default();
        }
    });
}

/// Makes the program's group the foreground group of the terminal, then wakes it in case it
/// already tried to read before it was and was stopped for it.
fn give_foreground(
    slave: &std::os::fd::OwnedFd,
    group: Pid,
    child: &mut Child,
) -> Result<(), PtyError> {
    match tcsetpgrp(slave, group) {
        Ok(()) => {}
        // A program that has already ended has no group left to give the terminal to.
        Err(error) => {
            if child.try_wait().map_err(PtyError::Wait)?.is_none() {
                return Err(PtyError::Foreground(error.into()));
            }
        }
    }
    // A group that has already ended cannot be woken, and has no need of it.
    kill_process_group(group, Signal::CONT).unwrap_or_default();
    Ok(())
}

/// Kills the program and everything it started in its group.
fn kill_group(group: Pid) {
    // The group may have ended in the meantime, which is the aim.
    kill_process_group(group, Signal::KILL).unwrap_or_default();
}

/// Writes what the test sends to the terminal, then the end-of-file character when it ends.
fn type_into(mut input: impl Read, mut terminal: File) {
    let mut chunk = [0_u8; 4096];
    loop {
        match input.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                let Some(bytes) = chunk.get(..read) else {
                    break;
                };
                if terminal.write_all(bytes).is_err() {
                    return;
                }
            }
        }
    }
    // The program may already have ended and closed its end.
    drop(terminal.write_all(&[END_OF_FILE]));
}

/// Reads what the terminal gives back (the echo of what was typed and, when the program's
/// standard error is the terminal, what it wrote there) and drops it, or forwards it to standard
/// error when `forward` is set.
fn drain(mut terminal: File, forward: bool) {
    let mut chunk = [0_u8; 4096];
    let mut errors = io::stderr();
    while let Ok(read) = terminal.read(&mut chunk) {
        let Some(bytes) = chunk.get(..read).filter(|bytes| !bytes.is_empty()) else {
            break;
        };
        if forward
            && errors
                .write_all(bytes)
                .and_then(|()| errors.flush())
                .is_err()
        {
            break;
        }
    }
}
