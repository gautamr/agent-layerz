//! The `docs` section of the repository's stack manifest (spec §5.2 "The docs section"). It turns
//! on the documentation check of §9.5 and says how the repository is read. Only the repository's own
//! `layer.yaml` sets it: in a layer's `layer.yaml` it is an unknown field, so nothing merges across
//! the stack. This module reads and validates the section; the rules are not built here.

mod allow;
mod history_id;
mod path;
mod refusal;
mod role;
mod rule_id;
mod sources;
mod text;

use std::collections::BTreeSet;

use crate::schema::{Checked, SchemaError, refine_list, require, unknown_fields, zip, zip3};
use crate::yaml::Node;
use crate::yaml::fields::{KeyPath, Section};

pub use allow::AllowEntry;
pub use history_id::HistoryTemplate;
pub use path::{DocsPath, SourceFileName};
pub use refusal::{DocsRefusal, Limit};
pub use role::DocsRole;
pub use rule_id::RuleId;
pub use sources::Sources;
pub use text::{FrontMatterKey, IgnoreGlob, Reason};

#[cfg(test)]
mod tests;

/// The fields the section knows.
const FIELDS: [&str; 7] = [
    "role",
    "folders",
    "front_matter",
    "history_ids",
    "ignore",
    "sources",
    "allow",
];

/// The keys every doc in a doc folder needs (§9.5 "Front matter"), in the order findings name them.
const REQUIRED_KEYS: [&str; 3] = ["created", "last-reviewed", "owner"];

/// The validated `docs` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsSection {
    role: DocsRole,
    folders: Vec<DocsPath>,
    front_matter: Vec<FrontMatterKey>,
    history_ids: Vec<HistoryTemplate>,
    ignore: Vec<IgnoreGlob>,
    sources: Sources,
    allow: Vec<AllowEntry>,
}

/// `items` without the ones whose key an earlier item has.
fn distinct<T, K: Ord>(items: Vec<T>, key: impl Fn(&T) -> K) -> Vec<T> {
    items
        .into_iter()
        .scan(BTreeSet::new(), |seen, item| {
            Some(seen.insert(key(&item)).then_some(item))
        })
        .flatten()
        .collect()
}

/// The error for a list written with more entries than `limit` allows. A field that is not a list
/// is reported by the reader of the list.
fn within(section: &Section<'_>, field: &'static str, limit: Limit) -> Checked<()> {
    match section.items(field) {
        Ok(Some(items)) if items.len() > limit.max() => Err(SchemaError::refused(
            section.field_path(field),
            DocsRefusal::TooMany(limit).into(),
            section.node(field).map_or(section.at(), Node::at),
        )
        .into()),
        Ok(Some(_) | None) | Err(_) => Ok(()),
    }
}

/// The list at `field`, each item a `T`, and at most `limit` items. `None` when it is absent.
fn limited_list<T>(
    section: &Section<'_>,
    field: &'static str,
    limit: Limit,
) -> Checked<Option<Vec<T>>>
where
    T: for<'a> TryFrom<&'a str, Error = DocsRefusal>,
{
    zip(
        refine_list::<T>(section, field),
        within(section, field, limit),
    )
    .map(|(list, ())| list)
}

fn folders(section: &Section<'_>) -> Checked<Vec<DocsPath>> {
    limited_list::<DocsPath>(section, "folders", Limit::Folders).map(|listed| {
        listed.map_or_else(
            || vec![DocsPath::literal("docs")],
            |folders| distinct(folders, DocsPath::folded),
        )
    })
}

fn front_matter(section: &Section<'_>) -> Checked<Vec<FrontMatterKey>> {
    limited_list::<FrontMatterKey>(section, "front_matter", Limit::FrontMatter).map(|listed| {
        distinct(
            REQUIRED_KEYS
                .into_iter()
                .map(FrontMatterKey::literal)
                .chain(listed.unwrap_or_default())
                .collect(),
            |key| key.as_str().to_owned(),
        )
    })
}

fn history_ids(section: &Section<'_>) -> Checked<Vec<HistoryTemplate>> {
    limited_list::<HistoryTemplate>(section, "history_ids", Limit::HistoryIds).map(|listed| {
        distinct(
            std::iter::once(HistoryTemplate::task())
                .chain(listed.unwrap_or_default())
                .collect(),
            HistoryTemplate::matching_key,
        )
    })
}

fn ignore(section: &Section<'_>) -> Checked<Vec<IgnoreGlob>> {
    limited_list::<IgnoreGlob>(section, "ignore", Limit::Ignore).map(Option::unwrap_or_default)
}

fn sources(section: &Section<'_>) -> Checked<Sources> {
    section.node("sources").map_or_else(
        || Ok(Sources::default()),
        |node| Sources::from_node(node, section.field_path("sources")),
    )
}

/// The (folded path, rule) pairs an entry allows.
fn allowed_keys(entry: &AllowEntry) -> Vec<(String, RuleId)> {
    let folded = entry.path().folded();
    entry
        .rules()
        .iter()
        .map(|rule| (folded.clone(), *rule))
        .collect()
}

/// The `allow` list: every entry valid, and no entry that names a rule for a path an earlier entry
/// names it for (paths compared after the case folding of §4.3).
fn allow(section: &Section<'_>) -> Checked<Vec<AllowEntry>> {
    let items = section.items("allow")?.unwrap_or_default();
    let read = items.into_iter().scan(
        BTreeSet::<(String, RuleId)>::new(),
        |allowed, (path, node)| {
            let entry = AllowEntry::from_node(node, path.clone());
            let keys = entry.as_ref().map_or_default(allowed_keys);
            let repeated = keys.iter().any(|key| allowed.contains(key));
            allowed.extend(keys);
            Some(match entry {
                Ok(_) if repeated => {
                    Err(
                        SchemaError::refused(path, DocsRefusal::AllowRepeated.into(), node.at())
                            .into(),
                    )
                }
                entry => entry,
            })
        },
    );
    zip(
        crate::schema::all(read),
        within(section, "allow", Limit::Allow),
    )
    .map(|(entries, ())| entries)
}

impl DocsSection {
    /// Reads the `docs` mapping at `node`.
    ///
    /// # Errors
    ///
    /// Every problem of the section at once, in document order, each naming its field by key path
    /// and holding no value: an unknown field, a missing or unknown `role`, a path that is not a
    /// docs path, a key, template, glob, rule id or reason that breaks its rule, a list with too
    /// many entries, an `allow` entry that repeats an earlier one.
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        let section = Section::new(node, path)?;
        zip3(
            zip3(
                unknown_fields(&section, &FIELDS),
                require::<DocsRole>(&section, "role"),
                folders(&section),
            ),
            zip3(
                front_matter(&section),
                history_ids(&section),
                ignore(&section),
            ),
            zip(sources(&section), allow(&section)),
        )
        .map(
            |(((), role, folders), (front_matter, history_ids, ignore), (sources, allow))| Self {
                role,
                folders,
                front_matter,
                history_ids,
                ignore,
                sources,
                allow,
            },
        )
    }

    /// Whether the repository is a hub or any other repository.
    #[must_use]
    pub const fn role(&self) -> DocsRole {
        self.role
    }

    /// The doc folders, with no duplicate after case folding; `docs` when the manifest lists none.
    #[must_use]
    pub fn folders(&self) -> &[DocsPath] {
        &self.folders
    }

    /// The keys every doc in a doc folder needs, each once: `created`, `last-reviewed` and
    /// `owner`, then the keys of `front_matter` in the order written.
    #[must_use]
    pub fn front_matter_keys(&self) -> &[FrontMatterKey] {
        &self.front_matter
    }

    /// The templates that name a task, each once: `task-<n>` first, then `history_ids` in the
    /// order written.
    #[must_use]
    pub fn history_ids(&self) -> &[HistoryTemplate] {
        &self.history_ids
    }

    /// The globs the content rules leave out, in the order written.
    #[must_use]
    pub fn ignore(&self) -> &[IgnoreGlob] {
        &self.ignore
    }

    /// The sources folder and its two committed files.
    #[must_use]
    pub const fn sources(&self) -> &Sources {
        &self.sources
    }

    /// The allow-list, in the order written.
    #[must_use]
    pub fn allow(&self) -> &[AllowEntry] {
        &self.allow
    }
}
