//! The documentation check (spec §9.5, §10.3): the rules of `alz check docs` as pure functions over
//! an in-memory listing of what the repository holds.
//!
//! Nothing here reads a file. `alz-io` walks the repository through the repository-root
//! capability and hands each entry it finds to [`Check::see`], one at a time, so the memory of a run
//! holds the findings and never the docs. The repo role runs DOC101 to DOC108 and DOC901 to DOC903;
//! the sources rules DOC201 and DOC202 are built by TASK-180.4, and until then the hub role reads
//! nothing.

mod allow;
mod check;
mod entry;
mod finding;
mod front_matter;
mod lines;
mod names;
mod raw_source;
mod scope;

#[cfg(test)]
mod tests;

pub use check::{Check, Outcome};
pub use entry::{Contents, DocText, Entry, Origin, What};
pub use scope::{Scope, Wanted};
