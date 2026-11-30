//! `autoMemoryDirectory` of `.claude/settings.json` (spec §7.14 "Wiring each target", target-facts
//! §19.1): the project memory store, written from `~/`, and the warning for a layer that also sets
//! the `block_reads_outside` floor.

use alz_adapter::{Context, Diagnostic, FloorField, JsonValue, Level, Model, Source};

use super::document::text;

/// The settings key Claude reads the store from. It is a generated key: `settings.yaml` cannot
/// set it (§7.9).
pub(super) const KEY: &str = "autoMemoryDirectory";

/// The file a layer sets a floor field in.
const PERMISSIONS_FILE: &str = "permissions.yaml";

/// The value of `autoMemoryDirectory`: the store's path from `~/`, when the manifest sets `memory`.
pub(super) fn directory(context: &Context) -> Option<JsonValue> {
    context.memory_directory.as_deref().map(text)
}

/// One warning for each layer that sets `block_reads_outside` while the manifest sets `memory`:
/// Claude then neither loads nor saves memory in a folder that repository settings choose
/// (target-facts §19.1), so the person sets `autoMemoryDirectory` in their own user settings.
pub(super) fn floor_warnings(model: &Model, context: &Context) -> Vec<Diagnostic> {
    context
        .memory_directory
        .as_ref()
        .map_or_default(|_| {
            model
                .security
                .floor_fields
                .iter()
                .filter(|item| item.field == FloorField::BlockReadsOutside)
                .flat_map(|item| item.set_by.iter())
                .map(|layer| {
                    Diagnostic::new(
                        Level::Warning,
                        "claude-memory",
                        format!(
                            "layer '{layer}' sets block_reads_outside, so Claude neither loads nor saves memory in the project store that memory.id names; set autoMemoryDirectory in your own user settings instead",
                            layer = layer.as_str()
                        ),
                    )
                    .about(Source::new(layer.clone(), PERMISSIONS_FILE))
                })
                .collect()
        })
}
