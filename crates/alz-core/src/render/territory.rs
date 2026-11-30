//! The territory of a build (spec §4.3, §4.5, §8.0): the folders the targets manage, the paths a
//! build leaves alone and the inputs it never writes. It is what [`render`](crate::render::rendered::render)
//! and the comparison with the lock alone (§10.4) both read, so the two agree on it by
//! construction.

use crate::path::SafeRelPath;
use crate::render::protected::Protected;
use crate::render::write_plan::Inputs;
use crate::stack::Manifest;
use crate::target::Registry;

/// Where a build for one manifest may write and what it leaves alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Territory {
    managed_folders: Vec<SafeRelPath>,
    protected: Protected,
    inputs: Inputs,
}

impl Territory {
    /// The territory of `manifest`: the managed folders and protected patterns of each target's
    /// descriptor in `registry` (a target without an adapter adds none), the manifest's
    /// `protected_paths`, and the folders of the repository layers its stack names.
    #[must_use]
    pub fn of(manifest: &Manifest, registry: &Registry) -> Self {
        let descriptors: Vec<&alz_adapter::Descriptor> = manifest
            .targets()
            .iter()
            .filter_map(|target| registry.descriptor(target))
            .collect();
        let patterns: Vec<&str> = descriptors
            .iter()
            .flat_map(|descriptor| descriptor.protected_patterns.iter().map(String::as_str))
            .collect();
        Self {
            managed_folders: descriptors
                .iter()
                .flat_map(|descriptor| descriptor.managed_folders.iter())
                .filter_map(|folder| SafeRelPath::try_from(folder.as_str()).ok())
                .collect(),
            protected: Protected::new(&patterns, manifest.protected_paths()),
            inputs: Inputs::new(
                manifest
                    .stack()
                    .iter()
                    .filter_map(|entry| entry.source().repository_folder()),
            ),
        }
    }

    /// The folders of the adapters, in which a file the build does not make is a collision
    /// (§4.3).
    #[must_use]
    pub fn managed_folders(&self) -> &[SafeRelPath] {
        &self.managed_folders
    }

    /// The patterns the build leaves alone: the defaults, the targets' own and the manifest's.
    #[must_use]
    pub const fn protected(&self) -> &Protected {
        &self.protected
    }

    /// The inputs the build never writes or deletes.
    #[must_use]
    pub const fn inputs(&self) -> &Inputs {
        &self.inputs
    }
}
