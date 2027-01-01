//! The layout of the store (spec §9.6 "The spec store"): which name at which place is part of it.
//! A name is classified from its text alone; the kind of entry (folder, file, link) is checked
//! by the walk.

use crate::spec::names::{ArchiveName, ContextName, KebabName, SourceId};

/// An entry directly in `specs/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum InSpecs {
    /// `.gitkeep`, which is ignored when it is a file.
    Keep,
    /// `README.md`.
    Readme,
    /// `scenarios/`.
    Scenarios,
    /// `changes/`.
    Changes,
    /// `archive/`.
    Archive,
    /// A context's folder.
    Context(ContextName),
    /// Anything else.
    Stray,
}

pub(super) fn in_specs(name: &str) -> InSpecs {
    match name {
        ".gitkeep" => InSpecs::Keep,
        "README.md" => InSpecs::Readme,
        "scenarios" => InSpecs::Scenarios,
        "changes" => InSpecs::Changes,
        "archive" => InSpecs::Archive,
        other => ContextName::try_from(other).map_or(InSpecs::Stray, InSpecs::Context),
    }
}

/// An entry directly in a context's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InContext {
    Keep,
    Spec,
    Architecture,
    Screens,
    Sources,
    Stray,
}

pub(super) fn in_context(name: &str) -> InContext {
    match name {
        ".gitkeep" => InContext::Keep,
        "spec.md" => InContext::Spec,
        "architecture.md" => InContext::Architecture,
        "screens" => InContext::Screens,
        "sources" => InContext::Sources,
        _ => InContext::Stray,
    }
}

/// An entry of `<context>/screens/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum InScreens {
    Keep,
    /// `png/`.
    Images,
    /// `<screen>.md`.
    Screen(KebabName),
    Stray,
}

pub(super) fn in_screens(name: &str) -> InScreens {
    match name {
        ".gitkeep" => InScreens::Keep,
        "png" => InScreens::Images,
        other => other
            .strip_suffix(".md")
            .and_then(|stem| KebabName::try_from(stem).ok())
            .map_or(InScreens::Stray, InScreens::Screen),
    }
}

/// Whether `name` is `<screen>--<state>.png`.
pub(super) fn is_image_name(name: &str) -> bool {
    name.strip_suffix(".png")
        .and_then(|stem| stem.split_once("--"))
        .is_some_and(|(screen, state)| {
            KebabName::try_from(screen).is_ok() && KebabName::try_from(state).is_ok()
        })
}

/// An entry of `<context>/sources/`: `<source-id>.md`.
pub(super) fn source_file(name: &str) -> Option<SourceId> {
    name.strip_suffix(".md")
        .and_then(|stem| SourceId::try_from(stem).ok())
}

/// An entry of a change's folder, open or archived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InChange {
    Keep,
    Deltas,
    Proposal,
    Design,
    Stray,
}

pub(super) fn in_change(name: &str) -> InChange {
    match name {
        ".gitkeep" => InChange::Keep,
        "deltas.md" => InChange::Deltas,
        "proposal.md" => InChange::Proposal,
        "design.md" => InChange::Design,
        _ => InChange::Stray,
    }
}

/// An archived change's folder.
pub(super) fn archive_folder(name: &str) -> Option<ArchiveName> {
    ArchiveName::try_from(name).ok()
}

/// A hidden scenario file: `<name>.md`.
pub(super) fn scenario_file(name: &str) -> Option<KebabName> {
    name.strip_suffix(".md")
        .and_then(|stem| KebabName::try_from(stem).ok())
}

#[cfg(test)]
mod tests {
    use super::{InSpecs, in_specs, is_image_name, scenario_file, source_file};

    #[test]
    fn the_three_fixed_folders_are_not_contexts() {
        assert_eq!(in_specs("scenarios"), InSpecs::Scenarios);
        assert_eq!(in_specs("changes"), InSpecs::Changes);
        assert_eq!(in_specs("archive"), InSpecs::Archive);
        assert!(matches!(in_specs("orders"), InSpecs::Context(_)));
        assert_eq!(in_specs("Orders"), InSpecs::Stray);
        assert_eq!(in_specs("notes.txt"), InSpecs::Stray);
    }

    #[test]
    fn an_image_is_a_screen_and_a_state_joined_by_two_dashes() {
        assert!(is_image_name("order-detail--empty.png"));
        assert!(is_image_name("a--b-c.png"));
        assert!(!is_image_name("order-detail-empty.png"));
        assert!(!is_image_name("order-detail--.png"));
        assert!(!is_image_name("order--detail--empty.png"));
        assert!(!is_image_name("order-detail--empty.jpg"));
    }

    #[test]
    fn a_source_file_is_named_by_its_source_id_and_a_scenario_by_a_kebab_name() {
        assert!(source_file("S-4.md").is_some());
        assert!(source_file("S 4.md").is_none());
        assert!(scenario_file("refund-limit.md").is_some());
        assert!(scenario_file("Refund.md").is_none());
    }
}
