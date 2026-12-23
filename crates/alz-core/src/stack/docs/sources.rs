//! The `docs.sources` mapping (spec §5.2 "The docs section"): where the raw sources of the
//! repository are kept, and the two files that are committed.

use crate::schema::{Checked, SchemaError, SchemaErrors, refine, unknown_fields, zip, zip3};
use crate::stack::docs::path::{DocsPath, SourceFileName};
use crate::stack::docs::refusal::DocsRefusal;
use crate::yaml::Node;
use crate::yaml::fields::{KeyPath, Section};

const GITIGNORE: &str = ".gitignore";

/// The sources folder and the names of its manifest and checksums file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    folder: DocsPath,
    manifest: SourceFileName,
    checksums: SourceFileName,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            folder: DocsPath::literal("sources"),
            manifest: SourceFileName::literal("MANIFEST.md"),
            checksums: SourceFileName::literal("SHA256SUMS"),
        }
    }
}

/// The error for the field `field` of `section`, at its value or else at the section.
fn refused_at(section: &Section<'_>, field: &'static str, refusal: DocsRefusal) -> SchemaErrors {
    SchemaError::refused(
        section.field_path(field),
        refusal.into(),
        section.node(field).map_or(section.at(), Node::at),
    )
    .into()
}

impl Sources {
    /// Reads the `sources` mapping at `node`.
    ///
    /// # Errors
    ///
    /// Every problem of the mapping: an unknown field, a folder that is not a docs path, a file
    /// name that is not one plain file name, a checksums file named like the manifest, a name that
    /// is `.gitignore` (names are compared after the case folding of §4.3).
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        let section = Section::new(node, path)?;
        zip3(
            unknown_fields(&section, &["folder", "manifest", "checksums"]),
            refine::<DocsPath>(&section, "folder"),
            zip(
                refine::<SourceFileName>(&section, "manifest"),
                refine::<SourceFileName>(&section, "checksums"),
            ),
        )
        .and_then(|((), folder, (manifest, checksums))| {
            let default = Self::default();
            let sources = Self {
                folder: folder.unwrap_or(default.folder),
                manifest: manifest.unwrap_or(default.manifest),
                checksums: checksums.unwrap_or(default.checksums),
            };
            sources.clashes(&section).map(|()| sources)
        })
    }

    /// Whether the two names are two files and neither is `.gitignore`.
    fn clashes(&self, section: &Section<'_>) -> Checked<()> {
        let alike = (self.manifest.folded() == self.checksums.folded()).then(|| {
            // Equal names mean one is written, because the defaults differ: blame the later one.
            let field = if section.node("checksums").is_some() {
                "checksums"
            } else {
                "manifest"
            };
            refused_at(section, field, DocsRefusal::SourcesNamesAlike)
        });
        let gitignore = [("manifest", &self.manifest), ("checksums", &self.checksums)]
            .into_iter()
            .filter(|(_, name)| name.folded() == GITIGNORE)
            .map(|(field, _)| refused_at(section, field, DocsRefusal::SourcesNameIsGitignore));
        SchemaErrors::from_vec(
            alike
                .into_iter()
                .chain(gitignore)
                .flat_map(IntoIterator::into_iter)
                .collect(),
        )
        .map_or(Ok(()), Err)
    }

    /// The sources folder; `sources` when the manifest says nothing.
    #[must_use]
    pub const fn folder(&self) -> &DocsPath {
        &self.folder
    }

    /// The name of the committed manifest; `MANIFEST.md` when the manifest says nothing.
    #[must_use]
    pub const fn manifest(&self) -> &SourceFileName {
        &self.manifest
    }

    /// The name of the committed checksums file; `SHA256SUMS` when the manifest says nothing.
    #[must_use]
    pub const fn checksums(&self) -> &SourceFileName {
        &self.checksums
    }
}

#[cfg(test)]
mod tests {
    use super::Sources;
    use crate::stack::docs::path::{DocsPath, SourceFileName};

    #[test]
    fn the_defaults_are_valid_values() {
        let sources = Sources::default();
        assert_eq!(
            DocsPath::try_from(sources.folder().as_str()).as_ref(),
            Ok(sources.folder())
        );
        assert_eq!(
            SourceFileName::try_from(sources.manifest().as_str()).as_ref(),
            Ok(sources.manifest())
        );
        assert_eq!(
            SourceFileName::try_from(sources.checksums().as_str()).as_ref(),
            Ok(sources.checksums())
        );
    }
}
