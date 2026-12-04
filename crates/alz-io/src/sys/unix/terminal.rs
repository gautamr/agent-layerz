//! The terminal: what it is, its settings and one read of it (spec §7.13 "Trust and `alz account
//! allow`", decision-27's amendment of 2026-11-24).

use std::io::{self, Stderr, StderrLock, Stdin};

use alz_core::account::TerminalFault;
use rustix::fs::fstat;
use rustix::io::{Errno, read};
use rustix::termios::{
    LocalModes, OptionalActions, QueueSelector, SpecialCodeIndex, Termios, isatty, tcdrain,
    tcflush, tcgetattr, tcsetattr,
};

/// Whether standard input is a terminal.
pub(crate) fn input_is_terminal(input: &Stdin) -> bool {
    isatty(input)
}

/// Whether the question, written to `errors`, is shown where the answer is typed: both are
/// terminals and they are the same device. The devices are compared by what the open descriptors
/// are (device number, node and file number), never by a name, so a link or a renamed node
/// cannot make two terminals look alike or one look like two.
///
/// # Errors
///
/// The [`TerminalFault`] that says which of the two is not the terminal.
pub(crate) fn one_terminal(input: &Stdin, errors: &Stderr) -> Result<(), TerminalFault> {
    if !isatty(input) {
        return Err(TerminalFault::InputNotATerminal);
    }
    let same_device = isatty(errors)
        && matches!(
            (fstat(input), fstat(errors)),
            (Ok(input), Ok(errors))
                if input.st_rdev == errors.st_rdev
                    && input.st_dev == errors.st_dev
                    && input.st_ino == errors.st_ino
        );
    if same_device {
        Ok(())
    } else {
        Err(TerminalFault::ErrorNotThatTerminal)
    }
}

/// The terminal's settings, as they were read or as they are to be set.
#[derive(Debug, Clone)]
pub(crate) struct Settings(Termios);

impl Settings {
    /// The settings of the terminal on standard input.
    ///
    /// # Errors
    ///
    /// The failure of the system.
    pub(crate) fn read(input: &Stdin) -> io::Result<Self> {
        tcgetattr(input).map(Self).map_err(io::Error::from)
    }

    /// These settings with signal generation off, and the interrupt character also the
    /// end-of-line character, so it ends the line it is typed in. Line editing and echo are
    /// untouched, and line mode is made certain, so that a read delivers one line.
    #[must_use]
    pub(crate) fn interrupt_ends_the_line(&self) -> Self {
        let mut changed = self.0.clone();
        changed.local_modes.remove(LocalModes::ISIG);
        // Line mode, so that one read delivers one line whatever mode the terminal was left in.
        changed.local_modes.insert(LocalModes::ICANON);
        let interrupt = changed.special_codes[SpecialCodeIndex::VINTR];
        changed.special_codes[SpecialCodeIndex::VEOL] = interrupt;
        Self(changed)
    }

    /// Sets these settings on the terminal on standard input, now.
    ///
    /// # Errors
    ///
    /// The failure of the system.
    pub(crate) fn apply(&self, input: &Stdin) -> io::Result<()> {
        tcsetattr(input, OptionalActions::Now, &self.0).map_err(io::Error::from)
    }
}

/// Waits until what was written to `errors` has left, then throws away what was typed before: the
/// type-ahead of a question is not an answer.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn discard_type_ahead(input: &Stdin, errors: &StderrLock<'_>) -> io::Result<()> {
    tcdrain(errors)
        .and_then(|()| tcflush(input, QueueSelector::IFlush))
        .map_err(io::Error::from)
}

/// One read of the terminal, on the descriptor itself and never through the buffer of [`Stdin`],
/// retried when a signal interrupts it. It gives the number of bytes put in `chunk`.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn read_some(input: &Stdin, chunk: &mut [u8]) -> io::Result<usize> {
    loop {
        match read(input, &mut *chunk) {
            Ok(count) => return Ok(count),
            Err(Errno::INTR) => {}
            Err(error) => return Err(error.into()),
        }
    }
}
