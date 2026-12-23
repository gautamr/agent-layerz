//! An entry of `docs.allow` (spec §5.2 "The docs section"): a path, the rules that are not reported
//! for it, and why.

use crate::schema::{
    Checked, SchemaError, SchemaErrors, refine_list, require, unknown_fields, zip, zip3,
};
use crate::stack::docs::path::DocsPath;
use crate::stack::docs::refusal::DocsRefusal;
use crate::stack::docs::rule_id::RuleId;
use crate::stack::docs::text::Reason;
use crate::yaml::Node;
use crate::yaml::fields::{KeyPath, Section};

/// A file or folder, the rules the check leaves out for it and the reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowEntry {
    path: DocsPath,
    rules: Vec<RuleId>,
    reason: Reason,
}

impl AllowEntry {
    /// Reads the entry at `node`.
    ///
    /// # Errors
    ///
    /// Every problem of the mapping: an unknown field, a missing or invalid `path`, `rules` or
    /// `reason`, a rule that is not in the catalogue, an empty list of rules.
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        let section = Section::new(node, path)?;
        zip(
            zip3(
                unknown_fields(&section, &["path", "rules", "reason"]),
                require::<DocsPath>(&section, "path"),
                rules(&section),
            ),
            require::<Reason>(&section, "reason"),
        )
        .map(|(((), path, rules), reason)| Self {
            path,
            rules,
            reason,
        })
    }

    /// The file or folder the entry is about.
    #[must_use]
    pub const fn path(&self) -> &DocsPath {
        &self.path
    }

    /// The rules left out for the path, each once, in the order written.
    #[must_use]
    pub fn rules(&self) -> &[RuleId] {
        &self.rules
    }

    /// Why the rules are left out. It is for reviewers and is never printed.
    #[must_use]
    pub const fn reason(&self) -> &Reason {
        &self.reason
    }
}

/// The required, non-empty `rules` list, each rule once.
fn rules(section: &Section<'_>) -> Checked<Vec<RuleId>> {
    refine_list::<RuleId>(section, "rules").and_then(|listed| match listed {
        None => Err(SchemaError::missing(section.field_path("rules"), section.at()).into()),
        Some(rules) if rules.is_empty() => Err(SchemaErrors::from(SchemaError::refused(
            section.field_path("rules"),
            DocsRefusal::NoRules.into(),
            section.node("rules").map_or(section.at(), Node::at),
        ))),
        Some(rules) => Ok(rules.into_iter().fold(Vec::new(), |mut once, rule| {
            if !once.contains(&rule) {
                once.push(rule);
            }
            once
        })),
    })
}
