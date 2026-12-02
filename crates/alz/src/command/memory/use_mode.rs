//! `alz memory use account|project` (spec §7.14 "Memory mode", §10, decision-52): prints the line to
//! add to, or the key to remove from, the person's `.claude/settings.local.json`, and writes
//! nothing. alz never writes that file (§4.5): Claude writes approved permission rules into it, and
//! a person has to keep it out of git.
//!
//! The command reads the local file as untrusted repository content (`alz-io`: opened without
//! following a link, a regular file of at most 1 MiB) and reads no account folder, so anyone may
//! run it, an agent included. The command is handed no capability that writes.
//!
//! Exit 0 when the answer was printed, 1 when there is no `memory.id` or no usable repository,
//! 2 for a usage error.

use std::io::Write;

use alz_core::account::HomeFact;
use alz_core::memory::{MemoryStore, SettingsFile, Switch, SwitchFacts, UseRefusal, switch_lines};
use alz_core::{Code, Diagnostic, Diagnostics};
use alz_io::{CachedLayers, ManifestState, RepoRoot, Repository, read_settings_file};

use crate::cli::{ModeArg, UseArgs};
use crate::command::Surroundings;
use crate::command::account::facts::gather;
use crate::command::memory::mode;
use crate::report::emit_diagnostics;

/// Runs `alz memory use`.
pub fn run(
    args: &UseArgs,
    surroundings: Surroundings<'_>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    let switch = match args.mode {
        ModeArg::Account => Switch::Account,
        ModeArg::Project => Switch::Project,
    };
    match answer(switch, surroundings) {
        Ok(lines) => {
            let text: String = lines
                .iter()
                .flat_map(|line| [line.as_str(), "\n"])
                .collect();
            match stdout
                .write_all(text.as_bytes())
                .and_then(|()| stdout.flush())
            {
                Ok(()) => 0,
                Err(_unwritable) => 1,
            }
        }
        Err(refusal) => emit_diagnostics(
            &Diagnostics::new().with(Diagnostic::error(Code::MemoryUse, None, refusal.message())),
            stderr,
        )
        .max(1),
    }
}

/// The lines to print, or why the command refuses.
fn answer(switch: Switch, surroundings: Surroundings<'_>) -> Result<Vec<String>, UseRefusal> {
    let env = surroundings.env;
    let gathered =
        gather(env, surroundings.directory, &[]).map_err(|_unfound| UseRefusal::NoRepository)?;
    let Repository::Root(root) = gathered.search.repository() else {
        return Err(UseRefusal::NoRepository);
    };
    let ManifestState::Read(manifest) = root.manifest() else {
        return Err(UseRefusal::Repair);
    };
    let setting = manifest.memory().ok_or(UseRefusal::NoMemoryId)?;
    let repository =
        RepoRoot::at(env, root.path()).map_err(|_unopened| UseRefusal::NoRepository)?;
    let store = if matches!(gathered.facts.home, HomeFact::NotAbsolute) {
        Err("HOME is not an absolute path")
    } else {
        CachedLayers::of(
            gathered.search.repository(),
            &gathered.folders,
            &gathered.home,
            env,
        )
        .memory_clients()
        .map_err(|_miss| "the layer cache cannot be verified; run alz build")
        .and_then(|clients| {
            MemoryStore::decide(setting.id().clone(), &clients)
                .map_err(|_several| "several client layers may declare an account")
        })
    };
    let (local, mode_line) = match &store {
        Ok(store) => {
            let found = mode::find(surroundings, &repository, root.path(), store);
            let line = found.report.headline();
            (found.local, line)
        }
        Err(why) => (
            read_settings_file(&repository, root.path(), SettingsFile::Local),
            format!("memory mode: unknown ({why})"),
        ),
    };
    let tracking = mode::tracking(surroundings, &repository, root.path(), &local);
    Ok(switch_lines(&SwitchFacts {
        switch,
        local: &local,
        tracking,
        mode: &mode_line,
    }))
}
