//! Test helpers for agent-layerz: scratch directories and the file kinds a test needs to plant.
//!
//! The helpers use only the standard library and the `mkfifo` tool, so no test depends on a
//! third-party temporary-directory crate. They never read the real home directory.

pub mod facts;
// rustix has no process signals or pseudo-terminals on Windows, so these two are Unix only.
#[cfg(unix)]
mod processes;
#[cfg(unix)]
pub mod pty;
mod scratch_dir;
mod tree;

use std::io;
use std::path::PathBuf;

#[cfg(unix)]
pub use processes::process_is_gone_within;
pub use scratch_dir::{ScratchDir, make_symlink};
pub use tree::{Entry, TreeFile, copy_tree, folder_names, read_tree, snapshot};

/// The root of this repository, where `docs/target-facts.md` is, for the facts harness of an
/// adapter's test (see [`facts`]). It is the folder two levels above this crate, fixed when the
/// crate is built, so it is the repository the tests were built from.
#[must_use]
pub fn workspace_root() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The path of the running test executable, so that a test can start itself again, for instance
/// under a pseudo-terminal.
///
/// # Errors
///
/// The error of finding the executable.
pub fn test_executable() -> io::Result<PathBuf> {
    std::env::current_exe()
}

/// The path of the `pty-run` driver that was built with the workspace, so that a test of another
/// crate can run a program under a pseudo-terminal. Cargo puts the driver in the profile folder
/// (`target/debug`), and the test executable lies below it, in `deps` or in `build/<crate>/..`
/// depending on the layout, so this looks in each folder above the test executable.
///
/// # Errors
///
/// The error of finding the test executable, or `NotFound` when no folder above it holds a
/// `pty-run`: build it with `cargo build -p alz-test-support --bin pty-run`, or run the tests of
/// the whole workspace, which builds it.
#[cfg(unix)]
pub fn pty_run_executable() -> io::Result<PathBuf> {
    let test = test_executable()?;
    test.ancestors()
        .skip(1)
        .map(|folder| folder.join("pty-run"))
        .find(|candidate| candidate.is_file())
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "no pty-run next to the test executable; run cargo build -p alz-test-support --bin pty-run",
            )
        })
}

/// Starts `program` with `args` and `environment` added to this process's own, with no standard
/// streams, and gives the child to wait for or to signal.
///
/// # Errors
///
/// The error of starting the program.
pub fn start_silently(
    program: &std::path::Path,
    args: &[&str],
    environment: &[(&str, &std::ffi::OsStr)],
) -> io::Result<std::process::Child> {
    std::process::Command::new(program)
        .args(args)
        .envs(environment.iter().copied())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
}

/// Whether the tests run as the superuser. The superuser reads and writes whatever its mode says,
/// so a test that takes a permission away cannot show what it claims and returns early.
#[must_use]
pub fn running_as_root() -> bool {
    std::process::Command::new("id")
        .arg("-u")
        .output()
        .is_ok_and(|output| output.stdout.trim_ascii() == b"0")
}
