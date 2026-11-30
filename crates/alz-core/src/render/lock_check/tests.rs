use super::{Evidence, LockFinding, check_against_lock, paths_to_observe, refuse_uncommitted};
use crate::layer::{LayerName, Visibility};
use crate::lint::parse_document;
use crate::lock::{ContentHash, FileHash, LayerFiles, Lock, LockedLayer};
use crate::path::SafeRelPath;
use crate::render::gitattributes::block_of_paths;
use crate::render::territory::Territory;
use crate::render::tree::OutputPath;
use crate::render::write_plan::{Disk, Observed};
use crate::stack::{Manifest, Source};
use crate::target::Registry;
use crate::untrusted_text::Stripped;

const MANIFEST: &str = "stack:\n  - source: path:./.layer\ntargets: [claude]\n";

fn manifest(text: &str) -> Manifest {
    Manifest::from_yaml(&parse_document(text.as_bytes()).expect("YAML")).expect("a manifest")
}

fn path(text: &str) -> SafeRelPath {
    SafeRelPath::try_from(text).expect("a safe path")
}

fn regular(bytes: &str) -> Observed {
    Observed::Regular {
        bytes: bytes.as_bytes().to_vec(),
        executable: false,
    }
}

fn repo_source() -> Source {
    Source::try_from("path:./.layer").expect("a source")
}

fn repo_hash(seed: &str) -> ContentHash {
    ContentHash::of(&LayerFiles::from_contents([(path(seed), seed.as_bytes())]))
}

fn lock(files: &[(&str, &str)], hash: &ContentHash) -> Lock {
    Lock {
        visibility: Visibility::Private,
        layers: vec![LockedLayer {
            name: LayerName::try_from("shop-api").expect("a name"),
            source: repo_source(),
            rev: None,
            sha: None,
            content_hash: *hash,
        }],
        files: files
            .iter()
            .map(|(name, text)| (path(name), FileHash::of(text.as_bytes())))
            .collect(),
    }
}

/// The `.gitattributes` text a build makes for the listed `paths`.
fn attributes(paths: &[&str]) -> String {
    let mut sorted = paths.to_vec();
    sorted.sort_unstable();
    let outputs: Vec<OutputPath> = sorted
        .iter()
        .map(|name| OutputPath::try_from(*name).expect("an output path"))
        .collect();
    block_of_paths(outputs.iter(), &[path(".layer")])
}

/// A repository as the build left it: every listed file, and a sound `.gitattributes`.
fn settled(files: &[(&str, &str)]) -> Vec<(SafeRelPath, Observed)> {
    let names: Vec<&str> = files.iter().map(|(name, _)| *name).collect();
    files
        .iter()
        .map(|(name, text)| (path(name), regular(text)))
        .chain([(path(".gitattributes"), regular(&attributes(&names)))])
        .collect()
}

struct Case {
    manifest: Manifest,
    territory: Territory,
    lock: Lock,
    lock_bytes: Vec<u8>,
    disk: Disk,
    layers: Vec<(Source, ContentHash)>,
    shadowing: Vec<Stripped>,
}

impl Case {
    fn new(files: &[(&str, &str)]) -> Self {
        let manifest = manifest(MANIFEST);
        let hash = repo_hash("a");
        let lock = lock(files, &hash);
        let managed = files
            .iter()
            .filter(|(name, _)| name.starts_with(".claude/agents/"))
            .map(|(name, _)| path(name));
        Self {
            territory: Territory::of(&manifest, &Registry::builtin()),
            manifest,
            lock_bytes: lock.emit().into_bytes(),
            lock,
            disk: Disk::new(settled(files), managed, []),
            layers: vec![(repo_source(), hash)],
            shadowing: Vec::new(),
        }
    }

    fn findings(&self) -> Vec<LockFinding> {
        check_against_lock(&Evidence {
            lock: &self.lock,
            lock_bytes: &self.lock_bytes,
            manifest: &self.manifest,
            territory: &self.territory,
            disk: &self.disk,
            repo_layers: &self.layers,
            shadowing: &self.shadowing,
        })
        .findings()
        .to_vec()
    }

    /// The disk with `seen` changed and `managed` as given.
    fn with_disk(
        self,
        seen: impl IntoIterator<Item = (SafeRelPath, Observed)>,
        managed: &[&str],
    ) -> Self {
        Self {
            disk: Disk::new(seen, managed.iter().map(|name| path(name)), []),
            ..self
        }
    }
}

const FILES: [(&str, &str); 2] = [("AGENTS.md", "a\n"), (".claude/agents/x.md", "x\n")];

#[test]
fn a_repository_as_the_build_left_it_has_no_finding_and_counts_the_lock_files() {
    let case = Case::new(&FILES);
    let result = check_against_lock(&Evidence {
        lock: &case.lock,
        lock_bytes: &case.lock_bytes,
        manifest: &case.manifest,
        territory: &case.territory,
        disk: &case.disk,
        repo_layers: &case.layers,
        shadowing: &[],
    });
    assert!(result.passed(), "{:?}", result.findings());
    assert_eq!(result.files(), 2);
}

#[test]
fn a_listed_file_that_is_gone_is_missing_and_one_with_other_bytes_differs() {
    let case = Case::new(&FILES);
    let mut seen = settled(&FILES);
    seen.retain(|(name, _)| name.as_str() != "AGENTS.md");
    seen.retain(|(name, _)| name.as_str() != ".claude/agents/x.md");
    seen.push((path(".claude/agents/x.md"), regular("edited\n")));
    let case = case.with_disk(seen, &[".claude/agents/x.md"]);
    assert_eq!(
        case.findings(),
        [
            LockFinding::Differs(path(".claude/agents/x.md")),
            LockFinding::Missing(path("AGENTS.md")),
        ]
    );
}

#[test]
fn a_file_in_a_managed_folder_that_the_lock_does_not_list_is_unlisted() {
    let case = Case::new(&FILES);
    let mut seen = settled(&FILES);
    seen.push((path(".claude/agents/new.md"), regular("n\n")));
    let case = case.with_disk(seen, &[".claude/agents/new.md", ".claude/agents/x.md"]);
    assert_eq!(
        case.findings(),
        [LockFinding::Unlisted(path(".claude/agents/new.md"))]
    );
}

#[test]
fn a_protected_file_in_a_managed_folder_is_not_reported() {
    let case = Case::new(&FILES);
    let mut seen = settled(&FILES);
    seen.push((path(".claude/agents/notes.local.md"), regular("n\n")));
    let case = case.with_disk(
        seen,
        &[".claude/agents/notes.local.md", ".claude/agents/x.md"],
    );
    assert_eq!(case.findings(), []);
}

#[test]
fn the_paths_come_in_name_order_before_the_collisions_the_block_line_and_the_lock_lines() {
    let mut case = Case::new(&FILES);
    let mut seen = settled(&FILES);
    seen.retain(|(name, _)| !matches!(name.as_str(), "AGENTS.md" | ".gitattributes"));
    seen.push((path("AGENTS.md"), Observed::Link));
    seen.push((path(".claude/agents/x.md"), regular("edited\n")));
    case = case.with_disk(seen, &[".claude/agents/x.md", ".claude/agents/a.md"]);
    case.lock_bytes = b"{}".to_vec();
    case.shadowing = vec![Stripped::from_untrusted("sub/AGENTS.override.md")];
    assert_eq!(
        case.findings(),
        [
            LockFinding::Unlisted(path(".claude/agents/a.md")),
            LockFinding::Differs(path(".claude/agents/x.md")),
            LockFinding::Collision(
                crate::render::write_plan::refusal(&path("AGENTS.md"), &Observed::Link)
                    .expect("a link is refused")
            ),
            LockFinding::Shadowing(Stripped::from_untrusted("sub/AGENTS.override.md")),
            LockFinding::GitattributesOutOfDate,
            LockFinding::NotCanonical,
        ]
    );
}

#[test]
fn a_removed_gitattributes_block_is_out_of_date_unless_a_protected_path_covers_the_file() {
    let mut seen = settled(&FILES);
    seen.retain(|(name, _)| name.as_str() != ".gitattributes");
    let case = Case::new(&FILES).with_disk(seen.clone(), &[".claude/agents/x.md"]);
    assert_eq!(case.findings(), [LockFinding::GitattributesOutOfDate]);
    let mut covered = Case::new(&FILES);
    covered.manifest = manifest(&format!(
        "{MANIFEST}protected_paths: [\".gitattributes\"]\n"
    ));
    covered.territory = Territory::of(&covered.manifest, &Registry::builtin());
    let covered = covered.with_disk(seen, &[".claude/agents/x.md"]);
    assert_eq!(covered.findings(), []);
}

#[test]
fn a_gitattributes_with_broken_markers_is_a_collision() {
    let mut seen = settled(&FILES);
    seen.retain(|(name, _)| name.as_str() != ".gitattributes");
    seen.push((
        path(".gitattributes"),
        regular("# >>> agent-layerz line ends (do not edit this block)\n"),
    ));
    let case = Case::new(&FILES).with_disk(seen, &[".claude/agents/x.md"]);
    assert!(
        matches!(case.findings().as_slice(), [LockFinding::Collision(found)] if found.path().as_str() == ".gitattributes")
    );
}

#[test]
fn a_lock_that_lists_a_path_a_build_never_lists_says_so_and_the_path_is_not_observed() {
    let mut case = Case::new(&FILES);
    case.lock
        .files
        .insert(path("docs/notes.md"), FileHash::of(b"n"));
    case.lock
        .files
        .insert(path("layer.yaml"), FileHash::of(b"n"));
    case.lock_bytes = case.lock.emit().into_bytes();
    assert_eq!(
        paths_to_observe(&case.lock, &case.territory),
        [path(".claude/agents/x.md"), path("AGENTS.md")]
    );
    assert_eq!(
        case.findings(),
        [
            LockFinding::NeverGenerated(path("docs/notes.md")),
            LockFinding::NeverGenerated(path("layer.yaml")),
        ]
    );
}

#[test]
fn a_stack_that_is_not_the_lock_layers_a_changed_repo_layer_and_a_reformatted_lock_are_found() {
    let mut case = Case::new(&FILES);
    case.manifest =
        manifest("stack:\n  - source: path:./.layer\n  - source: path:./more\ntargets: [claude]\n");
    case.layers = vec![(repo_source(), repo_hash("b"))];
    case.lock_bytes = format!(" {}", case.lock.emit()).into_bytes();
    assert_eq!(
        case.findings(),
        [
            LockFinding::StackMismatch,
            LockFinding::LayerChanged(LayerName::try_from("shop-api").expect("a name")),
            LockFinding::NotCanonical,
        ]
    );
}

#[test]
fn commit_generated_false_is_refused_before_anything_is_read() {
    assert!(refuse_uncommitted(&manifest(MANIFEST)).is_none());
    let refused = refuse_uncommitted(&manifest(&format!(
        "{MANIFEST}options:\n  commit_generated: false\n"
    )))
    .expect("an error");
    assert_eq!(
        refused.to_string(),
        "error [check] layer.yaml: --lock-only compares committed output, and options.commit_generated is false; run alz check"
    );
}

#[test]
fn each_finding_is_worded_as_the_spec_words_it() {
    let lines: Vec<String> = [
        LockFinding::Missing(path("a.md")),
        LockFinding::Differs(path("a.md")),
        LockFinding::Unlisted(path("a.md")),
        LockFinding::GitattributesOutOfDate,
        LockFinding::NeverGenerated(path("docs/a.md")),
        LockFinding::StackMismatch,
        LockFinding::LayerChanged(LayerName::try_from("shop-api").expect("a name")),
        LockFinding::NotCanonical,
    ]
    .iter()
    .map(|finding| finding.diagnostic().to_string())
    .collect();
    assert_eq!(
        lines,
        [
            "error [check] a.md: missing",
            "error [check] a.md: differs from layer.lock",
            "error [check] a.md: is not listed in layer.lock",
            "error [check] .gitattributes: the agent-layerz block is missing or out of date",
            "error [check] layer.lock: lists docs/a.md, which a build never generates",
            "error [check] layer.lock: out of date: its layers are not the stack of layer.yaml",
            "error [check] layer.lock: out of date: layer 'shop-api' changed since the lock was written",
            "error [check] layer.lock: out of date: it is not the text alz writes",
        ]
    );
}
