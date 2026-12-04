//! The terminal on Windows: not a person's terminal yet (decision-46, TASK-175).
//!
//! No settings can be read, so no question is asked, and `alz account allow` never gets the
//! confirmation it needs: it refuses.

use std::io::{self, Stderr, StderrLock, Stdin};

use alz_core::account::TerminalFault;

use crate::sys::windows::fault::Fault;

/// Whether standard input is a terminal: never, until the console API is ported.
pub(crate) const fn input_is_terminal(_input: &Stdin) -> bool {
    false
}

/// Whether standard input and standard error are one terminal.
///
/// # Errors
///
/// Always: standard input is not a terminal.
pub(crate) const fn one_terminal(_input: &Stdin, _errors: &Stderr) -> Result<(), TerminalFault> {
    Err(TerminalFault::InputNotATerminal)
}

/// The terminal's settings. They have no value on Windows yet.
#[derive(Debug, Clone)]
pub(crate) enum Settings {}

impl Settings {
    /// The settings of the terminal on standard input: refused.
    ///
    /// # Errors
    ///
    /// Always: not supported on Windows yet.
    pub(crate) fn read(_input: &Stdin) -> io::Result<Self> {
        Err(Fault::unsupported().into())
    }

    /// These settings with the interrupt key ending the line.
    #[must_use]
    pub(crate) const fn interrupt_ends_the_line(&self) -> Self {
        match *self {}
    }

    /// Sets these settings on the terminal on standard input.
    pub(crate) fn apply(&self, _input: &Stdin) -> io::Result<()> {
        match *self {}
    }
}

/// Throws away what was typed before a question: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) fn discard_type_ahead(_input: &Stdin, _errors: &StderrLock<'_>) -> io::Result<()> {
    Err(Fault::unsupported().into())
}

/// One read of the terminal: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) fn read_some(_input: &Stdin, _chunk: &mut [u8]) -> io::Result<usize> {
    Err(Fault::unsupported().into())
}
