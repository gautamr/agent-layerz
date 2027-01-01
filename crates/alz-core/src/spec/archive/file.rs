//! The files `alz spec archive` writes (spec §9.6 "Archive" 4): the living `spec.md` and
//! `architecture.md` of a context, named by types and never by file text, so no path of the plan
//! comes from untrusted content.

use std::fmt;

use crate::path::{SafeRelPath, SafeRelPathError};
use crate::spec::lines::Bounded;
use crate::spec::names::ContextName;

/// Which living file of a context.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LivingKind {
    /// `specs/<context>/spec.md`, whose blocks are requirements.
    Spec,
    /// `specs/<context>/architecture.md`, whose blocks are elements.
    Architecture,
}

impl LivingKind {
    /// The name of the file.
    #[must_use]
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Spec => "spec.md",
            Self::Architecture => "architecture.md",
        }
    }

    /// The level-2 heading that holds the blocks: `Requirements` or `Elements`.
    pub(super) const fn section(self) -> &'static str {
        match self {
            Self::Spec => "Requirements",
            Self::Architecture => "Elements",
        }
    }

    /// The word of the title a created file gets: `# <context> spec` or `# <context> architecture`.
    pub(super) const fn title_word(self) -> &'static str {
        match self {
            Self::Spec => "spec",
            Self::Architecture => "architecture",
        }
    }

    /// How the lint scans the file: a fence in the elements section must close before the next
    /// heading.
    pub(super) const fn bounded(self) -> Option<Bounded> {
        match self {
            Self::Spec => None,
            Self::Architecture => Some(Bounded::ElementsSection),
        }
    }
}

/// A living file of a context: the only kind of file archive rewrites or creates.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LivingFile {
    context: ContextName,
    kind: LivingKind,
}

impl LivingFile {
    /// The living file `kind` of `context`.
    #[must_use]
    pub const fn new(context: ContextName, kind: LivingKind) -> Self {
        Self { context, kind }
    }

    /// The context.
    #[must_use]
    pub const fn context(&self) -> &ContextName {
        &self.context
    }

    /// Which file of the context.
    #[must_use]
    pub const fn kind(&self) -> LivingKind {
        self.kind
    }

    /// The path from the repository root, `specs/<context>/<file>`.
    #[must_use]
    pub fn path_text(&self) -> String {
        format!("specs/{}/{}", self.context, self.kind.file_name())
    }

    /// The path from the repository root as a safe path.
    ///
    /// # Errors
    ///
    /// [`SafeRelPathError`] never in practice: the context is a kebab-case name. The type says it
    /// anyway, because the path is built from text.
    pub fn path(&self) -> Result<SafeRelPath, SafeRelPathError> {
        SafeRelPath::try_from(self.path_text().as_str())
    }
}

impl fmt::Display for LivingFile {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.path_text())
    }
}
