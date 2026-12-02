//! The memory mode as `alz build`, `alz doctor`, `alz ls` and `alz memory use` find it (spec §7.14
//! "Memory mode", decision-52). `alz-io` reads the two settings files and the variable, and
//! `alz-core` decides and words; this module only wires them.
//!
//! `alz check` never calls it: the Stop hook runs `check`, and `check` reads no settings file.

use std::path::{Path, PathBuf};

use alz_core::Stripped;
use alz_core::account::AccountFamily;
use alz_core::account::{Applied, Verdict, folder_name, resolve};
use alz_core::doctor::{AccountGap, ModeFacts};
use alz_core::memory::{
    FileSettings, LOCAL_FILE, MemoryStore, ModeReport, ScopeFile, SettingsFile, Tracking,
    Unreadable,
};
use alz_core::path::{AbsolutePath, SafeRelPath};
use alz_core::render::rendered::Rendered;
use alz_io::{
    CachedLayers, Deadlines, GitRunner, RepoRoot, RepositoryGit, read_settings_file,
    store_notes_missing_from,
};

use crate::command::Surroundings;
use crate::command::account::facts::gather;

/// The mode, with the local file it was found from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// `.claude/settings.local.json` as read.
    pub local: ScopeFile,
    /// The decision.
    pub report: ModeReport,
}

/// Reads `.claude/settings.local.json` and `.claude/settings.json` of the repository at `root`
/// and `CLAUDE_CODE_DISABLE_AUTO_MEMORY`, and decides the mode for a repository whose store is
/// `store`.
#[must_use]
pub fn find(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    root: &AbsolutePath,
    store: &MemoryStore,
) -> Found {
    let project = read_settings_file(repository, root, SettingsFile::Project);
    find_with(surroundings, repository, root, store, &project)
}

/// [`find`] with the committed settings file given. `alz build` and `alz doctor` decide whether
/// `memory-migrate` applies with the file the build writes (`rendered_project`), not with the one
/// on disk before the write.
#[must_use]
pub fn find_with(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    root: &AbsolutePath,
    store: &MemoryStore,
    project: &ScopeFile,
) -> Found {
    let local = read_settings_file(repository, root, SettingsFile::Local);
    let home = surroundings
        .env
        .home()
        .and_then(|home| home.to_str())
        .and_then(|home| AbsolutePath::try_from(home).ok());
    let report = ModeReport::find(
        store,
        home.as_ref(),
        &local,
        project,
        surroundings.env.auto_memory_disabled(),
    );
    Found { local, report }
}

/// The committed `.claude/settings.json` as the build writes it, or absent when the build writes
/// none (it does not build for Claude, or has an error).
#[must_use]
pub fn rendered_project(rendered: &Rendered) -> ScopeFile {
    rendered
        .to_write()
        .and_then(|tree| {
            tree.iter()
                .find(|(path, _)| path.as_str() == SettingsFile::Project.path())
        })
        .map_or(ScopeFile::Absent, |(_, file)| {
            FileSettings::parse(&file.bytes).map_or(
                ScopeFile::Unreadable(Unreadable::NotObserved),
                ScopeFile::Read,
            )
        })
}

/// Whether git tracks `.claude/settings.local.json`. A file that is not there is not tracked;
/// without git, or outside a repository, the answer is unknown.
#[must_use]
pub fn tracking(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    root: &AbsolutePath,
    local: &ScopeFile,
) -> Tracking {
    match (local, SafeRelPath::try_from(LOCAL_FILE)) {
        (ScopeFile::Absent, _) | (_, Err(_)) => Tracking::NotTracked,
        (ScopeFile::Read(_) | ScopeFile::Unreadable(_), Ok(path)) => GitRunner::new(
            surroundings.env,
            Deadlines::STANDARD,
        )
        .map_or(Tracking::Unknown, |runner| {
            RepositoryGit::new(&runner, repository, Path::new(root.as_str())).tracking(&path)
        }),
    }
}

/// What `alz doctor` shows about the mode: the decision, whether git tracks a local file that
/// sets a memory key, and, in account mode, the store's notes the active account lacks.
#[must_use]
pub fn doctor_facts(
    surroundings: Surroundings<'_>,
    repository: &RepoRoot,
    root: &AbsolutePath,
    store: &MemoryStore,
) -> ModeFacts {
    let Found { local, report } = find(surroundings, repository, root, store);
    let local_sets_a_memory_key = local.sets_a_memory_key();
    let local_tracked = local_sets_a_memory_key
        && tracking(surroundings, repository, root, &local) == Tracking::Tracked;
    let gap = report
        .is_account()
        .then(|| claude_folder(surroundings))
        .flatten()
        .and_then(|account| {
            store_notes_missing_from(surroundings.env, repository, root, store, &account)
        })
        .map(|found| AccountGap {
            folder: Stripped::from_untrusted(&found.shown),
            missing: found.missing,
        });
    ModeFacts {
        report,
        local_tracked,
        local_sets_a_memory_key,
        gap,
    }
}

/// The account folder `alz account which` resolves for Claude, as the listing of `$HOME` names
/// it: `~/.claude-<name>` for a named account, `~/.claude` for the default, and the folder
/// `CLAUDE_CONFIG_DIR` names when it was set outside alz. `None` when resolution fails closed or
/// `HOME` is not absolute. Fetches nothing and writes nothing.
fn claude_folder(surroundings: Surroundings<'_>) -> Option<PathBuf> {
    let env = surroundings.env;
    let home = env
        .home()
        .map(Path::new)
        .filter(|home| home.is_absolute())?;
    let gathered = gather(env, surroundings.directory, &[]).ok()?;
    let layers = CachedLayers::of(
        gathered.search.repository(),
        &gathered.folders,
        &gathered.home,
        env,
    );
    let resolution = resolve(&gathered.facts, &layers);
    match &resolution.target(AccountFamily::Claude)?.verdict {
        Verdict::Applied(Applied::Folder(name)) => {
            Some(home.join(folder_name(AccountFamily::Claude, name)))
        }
        Verdict::Applied(Applied::Default) => Some(home.join(".claude")),
        Verdict::Applied(Applied::Kept(value)) => {
            Some(PathBuf::from(value.as_str())).filter(|folder| folder.is_absolute())
        }
        Verdict::FailsClosed(_) => None,
    }
}
