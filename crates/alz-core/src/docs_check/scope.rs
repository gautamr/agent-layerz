//! What the check leaves out and what it reads of each file (spec §9.5 "What the check reads",
//! "Read limits").

use std::collections::BTreeSet;

use crate::path::SafeRelPath;
use crate::render::glob::PathGlob;
use crate::stack::docs::{DocsPath, DocsRole, DocsSection, RuleId};

use crate::docs_check::raw_source;

/// The extensions of a doc, compared ignoring ASCII case.
const DOC_EXTENSIONS: [&str; 3] = ["md", "mdx", "markdown"];

/// How much of a file the check reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// None of it.
    Nothing,
    /// At most the first 16 bytes, to tell a raw source (DOC106).
    Head,
    /// The whole file, up to 1048576 bytes: a doc.
    Text,
}

/// The reach of one run: the doc folders, and the paths the content rules leave out.
#[derive(Debug, Clone)]
pub struct Scope {
    role: DocsRole,
    folders: Vec<DocsPath>,
    ignore: Vec<PathGlob>,
    locked: BTreeSet<String>,
}

impl Scope {
    /// The reach of `section`'s role, with `locked` the paths `layer.lock` lists under `files`.
    #[must_use]
    pub fn of<'a>(
        section: &DocsSection,
        locked: impl IntoIterator<Item = &'a SafeRelPath>,
    ) -> Self {
        Self {
            role: section.role(),
            folders: section.folders().to_vec(),
            ignore: section
                .ignore()
                .iter()
                .map(|glob| PathGlob::parse(glob.as_str()))
                .collect(),
            locked: locked
                .into_iter()
                .map(|path| path.as_str().to_owned())
                .collect(),
        }
    }

    /// Whether the run reads anything. The hub's rules are DOC201 and DOC202, built by TASK-180.4,
    /// so until then a hub reads nothing.
    #[must_use]
    pub const fn reads(&self) -> bool {
        match self.role {
            DocsRole::Repo => true,
            DocsRole::Hub => false,
        }
    }

    /// The doc folders, in the order of the manifest.
    #[must_use]
    pub fn folders(&self) -> &[DocsPath] {
        &self.folders
    }

    /// Whether the content rules (DOC102 to DOC108) and DOC901 to DOC903 leave `path` out: `.git`,
    /// a path `layer.lock` lists, and a path that matches a `docs.ignore` glob. The walk never
    /// lists below a folder that is left out, which is how everything under it is left out too.
    #[must_use]
    pub fn excludes(&self, path: &str) -> bool {
        path == ".git"
            || self.locked.contains(path)
            || self.ignore.iter().any(|glob| glob.matches(path))
    }

    /// Whether the rule runs in this role. A hub runs none until TASK-180.4 builds DOC201 and
    /// DOC202, and a repo runs every rule but those two.
    #[must_use]
    pub const fn runs(&self, rule: RuleId) -> bool {
        match self.role {
            DocsRole::Repo => {
                !matches!(rule, RuleId::SourceNotIgnored | RuleId::SourcesFileIgnored)
            }
            DocsRole::Hub => false,
        }
    }

    /// How much of the regular file at `path` the check reads. A file in the root whose name
    /// starts with `.` (`.env`, `.npmrc`) that is no doc is never opened: its first bytes are of
    /// no use to a rule, and it may hold a secret.
    #[must_use]
    pub fn wants(&self, path: &str) -> Wanted {
        if self.excludes(path) {
            Wanted::Nothing
        } else if is_doc(path) {
            Wanted::Text
        } else if raw_source::by_name(path).is_some() || is_root_dot_file(path) {
            Wanted::Nothing
        } else {
            Wanted::Head
        }
    }
}

fn is_root_dot_file(path: &str) -> bool {
    path.starts_with('.') && !path.contains('/')
}

/// Whether the file name ends in `.md`, `.mdx` or `.markdown`, ignoring ASCII case.
pub(super) fn is_doc(path: &str) -> bool {
    path.rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.'))
        .is_some_and(|(_, extension)| {
            DOC_EXTENSIONS
                .iter()
                .any(|doc| extension.eq_ignore_ascii_case(doc))
        })
}
