//! `alz memory migrate [--apply <plan>]` (spec §7.14 "Moving existing memory", §10, decision-51):
//! copies a developer's existing Claude auto memory from the account folders into the project
//! store, for a person at a terminal.
//!
//! The order is the spec's. A person at a terminal is checked first, before any file system call,
//! the dry run included ([`PersonAtTerminal`]; there is no `--yes`). Then the repository and its
//! manifest, the stack from the layer cache alone (nothing is fetched), the key, the notes, and
//! the store's names and index. The plan is made by `alz-core`; without `--apply` it is printed
//! and nothing is written. With `--apply <plan>` the plan is made again and applied only when its
//! digest is the one given, through the store's one writer, which takes the lock and the backup
//! first and creates files only where none exists.
//!
//! Standard output gets the plan and the result, standard error the refusals. Exit 0 when the
//! plan was printed or applied in full or there was nothing to migrate; 1 when a note was skipped
//! for a secret finding, when the command refuses, when the plan changed or when a write fails.

use std::io::{self, Write};

use alz_core::account::{HomeFact, person_refusal};
use alz_core::memory::MemoryStore;
use alz_core::memory::migrate::{
    MigrationPlan, PlanDigest, Refusal, Run, SourceRead, TildePath, plan, plan_lines,
};
use alz_core::{Code, Diagnostic, Diagnostics, Escaped, Message, Stripped};
use alz_io::{
    ApplyError, CachedLayers, ManifestState, MemorySources, MemoryStoreDir, PersonAtTerminal,
    RepoRoot, Repository, RepositoryPaths, Unusable, Written, migration_key, read_memory_sources,
};

use crate::cli::MigrateArgs;
use crate::command::Surroundings;
use crate::command::account::facts::gather;
use crate::report::emit_diagnostics;

/// The end of a run before its normal end: the exit code, after the reason was printed.
#[derive(Debug, Clone, Copy)]
struct Exit(u8);

struct Streams<'a, O, E> {
    stdout: &'a mut O,
    stderr: &'a mut E,
}

impl<O: Write, E: Write> Streams<'_, O, E> {
    /// Each line on standard output; a stream that cannot be written ends the run with 1.
    fn say(&mut self, lines: &[String]) -> Result<(), Exit> {
        let text: String = lines
            .iter()
            .flat_map(|line| [line.as_str(), "\n"])
            .collect();
        self.stdout
            .write_all(text.as_bytes())
            .and_then(|()| self.stdout.flush())
            .map_err(|_unwritable: io::Error| Exit(1))
    }

    /// `error [memory-migrate] <text>`, and the exit that follows.
    fn refuse(&mut self, refusal: &Refusal<'_>) -> Exit {
        self.error(refusal.message())
    }

    fn error(&mut self, message: Message) -> Exit {
        let diagnostic = Diagnostic::error(Code::MemoryMigrate, None, message);
        Exit(emit_diagnostics(&Diagnostics::new().with(diagnostic), self.stderr).max(1))
    }

    /// The diagnostics on standard error; an error among them ends the run.
    fn report(&mut self, diagnostics: &Diagnostics) -> Result<(), Exit> {
        match emit_diagnostics(diagnostics, self.stderr) {
            0 => Ok(()),
            code => Err(Exit(code)),
        }
    }

    fn fail(&mut self, diagnostic: Diagnostic) -> Exit {
        Exit(emit_diagnostics(&Diagnostics::new().with(diagnostic), self.stderr).max(1))
    }
}

/// Runs `alz memory migrate`.
pub fn run(
    args: &MigrateArgs,
    surroundings: Surroundings<'_>,
    stdout: &mut impl Write,
    stderr: &mut impl Write,
) -> u8 {
    let mut streams = Streams { stdout, stderr };
    match attempt(args.apply, surroundings, &mut streams) {
        Ok(code) | Err(Exit(code)) => code,
    }
}

fn attempt<O: Write, E: Write>(
    apply: Option<PlanDigest>,
    surroundings: Surroundings<'_>,
    streams: &mut Streams<'_, O, E>,
) -> Result<u8, Exit> {
    let env = surroundings.env;
    // Before any file system call: nothing below runs without a person at a terminal.
    let person = PersonAtTerminal::check(env).map_err(|reason| {
        let refusal = person_refusal("alz memory migrate", "alz memory migrate", &reason);
        let exit = streams.error(refusal.headline);
        let following: Vec<String> = refusal.following.iter().map(ToString::to_string).collect();
        // The refusal is already told; a stream that cannot be written changes the exit only.
        match streams
            .stderr
            .write_all((following.join("\n") + "\n").as_bytes())
        {
            Ok(()) => exit,
            Err(_unwritable) => Exit(1),
        }
    })?;
    let gathered = gather(env, surroundings.directory, &[]).map_err(|d| streams.fail(d))?;
    streams.report(gathered.search.warnings())?;
    if matches!(gathered.facts.home, HomeFact::NotAbsolute) {
        return Err(streams.refuse(&Refusal::HomeNotAbsolute));
    }
    let Repository::Root(root) = gathered.search.repository() else {
        return Err(streams.refuse(&Refusal::NoRepository));
    };
    let ManifestState::Read(manifest) = root.manifest() else {
        return Err(streams.refuse(&Refusal::Repair));
    };
    let Some(setting) = manifest.memory() else {
        return Err(streams.refuse(&Refusal::NoMemoryId));
    };
    // The stack comes from the layer cache alone: a miss says to run `alz build`.
    let clients = CachedLayers::of(
        gathered.search.repository(),
        &gathered.folders,
        &gathered.home,
        env,
    )
    .memory_clients()
    .map_err(|miss| streams.refuse(&Refusal::CacheMiss(miss.reason().phrase())))?;
    let store = MemoryStore::decide(setting.id().clone(), &clients)
        .map_err(|several| streams.refuse(&Refusal::SeveralClients(several.layers())))?;
    let repository = RepoRoot::at(env, root.path())
        .map_err(|_unopened| streams.refuse(&Refusal::Store("the repository cannot be opened")))?;
    let key = migration_key(env, &repository, root.path())
        .map_err(|problem| streams.refuse(&Refusal::Key(&problem.to_string())))?;
    let sources = read_memory_sources(&person, env, &key);
    let place = MemoryStoreDir::locate(
        env,
        &store,
        RepositoryPaths::new(root.path().clone(), root.path().clone()),
    )
    .map_err(|error| streams.refuse(&Refusal::Store(&error.to_string())))?;
    let current = place
        .read()
        .map_err(|error| streams.refuse(&Refusal::Store(&error.to_string())))?;
    let planned = plan(&sources.reads, current.snapshot());
    let view = View {
        store: &store.path(),
        key: &key,
        sources: &sources,
    };
    match apply {
        None => {
            streams.say(&view.lines(Run::DryRun, &planned))?;
            Ok(exit_of(&planned))
        }
        Some(digest) if planned.digest() != digest => {
            streams.say(&view.lines(Run::DryRun, &planned))?;
            Err(streams.refuse(&Refusal::Changed))
        }
        Some(_) if planned.is_nothing_to_migrate() => {
            streams.say(&view.lines(Run::Apply, &planned))?;
            Ok(exit_of(&planned))
        }
        Some(digest) => {
            let writer = place
                .open_for_write()
                .map_err(|error| streams.refuse(&Refusal::Store(&error.to_string())))?;
            // Under the lock, the store is read and planned again: what is applied is what was
            // printed, or nothing is.
            let held = writer
                .read()
                .map_err(|error| streams.refuse(&Refusal::Store(&error.to_string())))?;
            let again = plan(&sources.reads, held.snapshot());
            if again.digest() != digest {
                streams.say(&view.lines(Run::DryRun, &again))?;
                return Err(streams.refuse(&Refusal::Changed));
            }
            match writer.apply(&again, &held) {
                Ok(written) => {
                    streams.say(&view.lines(Run::Apply, &again))?;
                    streams.say(&result_lines(&store.path(), &written))?;
                    Ok(exit_of(&again))
                }
                Err(error) => {
                    streams.say(&view.lines(Run::Apply, &again))?;
                    Err(streams.refuse(&Refusal::Stopped(&stopped_text(&store.path(), &error))))
                }
            }
        }
    }
}

/// 1 when a note was skipped for a secret finding, else 0.
fn exit_of(planned: &MigrationPlan) -> u8 {
    u8::from(planned.has_secret_findings())
}

/// What the plan lines are made from.
struct View<'a> {
    store: &'a str,
    key: &'a alz_core::memory::migrate::ProjectKey,
    sources: &'a MemorySources,
}

impl View<'_> {
    fn lines(&self, run: Run, planned: &MigrationPlan) -> Vec<String> {
        let read: Vec<TildePath> = self
            .sources
            .reads
            .iter()
            .map(|source: &SourceRead| source.folder.clone())
            .collect();
        let not_read: Vec<String> = self
            .sources
            .unusable
            .iter()
            .map(|folder| {
                let why = match folder.why {
                    Unusable::OutsideHome => {
                        "not below the home folder, so its path cannot be recorded; move its notes by hand"
                    }
                    Unusable::CannotBeRead => "cannot be opened or listed",
                };
                format!(
                    "skip folder {}: {why}",
                    Stripped::from_untrusted(&folder.shown)
                )
            })
            .collect();
        plan_lines(run, self.store, self.key, &read, &not_read, planned)
    }
}

/// The lines after an applied run: what was created, the index, and the backup folder.
fn result_lines(store: &str, written: &Written) -> Vec<String> {
    let index = written
        .index
        .as_ref()
        .map(|name| format!("index: wrote {}", Escaped::from_untrusted(name.as_str())));
    std::iter::once(format!("created {} files", written.files.len()))
        .chain(index)
        .chain([format!("backup: {store}{}/", written.backup)])
        .collect()
}

/// What a run that stopped part way tells: the failure, what was written, and the ledger.
fn stopped_text(store: &str, error: &ApplyError) -> String {
    let written = if error.written.is_empty() {
        "none".to_owned()
    } else {
        error
            .written
            .iter()
            .map(|name| Escaped::from_untrusted(name.as_str()).to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    format!(
        "{}; files written so far: {written}; they stay, and the ledger in {store}{}/ lists every file the run meant to add; nothing was overwritten",
        error.failure, error.backup
    )
}
