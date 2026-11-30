//! What the stack manifest says that is not a layer item (spec §8.0 **Rendering.**).

/// The context of a rendering: what the stack manifest says that is not a layer item.
///
/// The struct is `#[non_exhaustive]`, so a minor version can add a field and a value is made with
/// [`Context::new`]:
///
/// ```compile_fail
/// use alz_adapter::Context;
///
/// let _ = Context { additional_directories: Vec::new(), memory_directory: None };
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct Context {
    /// The additional directories: `workspace.hub` first, then `workspace.add_dirs`, as written,
    /// without duplicates (§5.2).
    pub additional_directories: Vec<String>,
    /// The project memory store (§7.14), written from `~/` with a trailing `/`, when the manifest
    /// sets `memory`; none when it does not.
    pub memory_directory: Option<String>,
}

impl Context {
    /// A context with these additional directories and no memory store.
    #[must_use]
    pub const fn new(additional_directories: Vec<String>) -> Self {
        Self {
            additional_directories,
            memory_directory: None,
        }
    }

    /// The same context with the project memory store `directory` (§7.14).
    #[must_use]
    pub fn with_memory_directory(self, directory: impl Into<String>) -> Self {
        Self {
            memory_directory: Some(directory.into()),
            ..self
        }
    }
}
