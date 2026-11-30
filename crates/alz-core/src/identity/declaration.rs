//! The `commit_identity` field of a layer (spec §7.12): a named identity, or `each-person`.

use thiserror::Error;

use crate::identity::CommitIdentity;
use crate::schema::{Checked, SchemaError, SchemaErrors};
use crate::yaml::fields::KeyPath;
use crate::yaml::{Node, Value};

/// The text of the second form of the field.
const EACH_PERSON: &str = "each-person";

/// What a layer says about commit identity: one person's identity, or that every person commits
/// under their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitIdentityDeclaration {
    /// A mapping of `name` and `email`: the identity of the one person who commits.
    Named(CommitIdentity),
    /// The text `each-person`: several people commit, each under their own git identity.
    EachPerson,
}

/// What is wrong with a `commit_identity` value as a whole (a bad name or email has its own
/// error). The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CommitIdentityShapeError {
    /// A value that is neither a mapping nor the text `each-person`.
    #[error("a commit identity is a mapping of name and email, or each-person")]
    NotMappingOrEachPerson,
}

impl CommitIdentityShapeError {
    /// The rule, as the end of a sentence about a field.
    #[must_use]
    pub const fn rule(self) -> &'static str {
        match self {
            Self::NotMappingOrEachPerson => {
                "must be a mapping of name and email, or the text each-person"
            }
        }
    }
}

impl CommitIdentityDeclaration {
    /// The identity this declaration names, `None` for `each-person`.
    #[must_use]
    pub const fn named(&self) -> Option<&CommitIdentity> {
        match self {
            Self::Named(identity) => Some(identity),
            Self::EachPerson => None,
        }
    }

    /// Whether the declaration is `each-person`.
    #[must_use]
    pub const fn is_each_person(&self) -> bool {
        matches!(self, Self::EachPerson)
    }

    /// Reads the value of the `commit_identity` field at `path`: a mapping of exactly `name` and
    /// `email`, or the text `each-person` written exactly so.
    ///
    /// # Errors
    ///
    /// Every problem of a mapping (see [`CommitIdentity::from_node`]), or the shape error for any
    /// other value, text included. No error holds the value.
    pub fn from_node(node: &Node, path: KeyPath) -> Checked<Self> {
        match node.value() {
            Value::Text(text) if text == EACH_PERSON => Ok(Self::EachPerson),
            Value::Map(_) => CommitIdentity::from_node(node, path).map(Self::Named),
            Value::Text(_)
            | Value::Null
            | Value::Bool(_)
            | Value::Int(_)
            | Value::Float(_)
            | Value::Seq(_) => Err(SchemaErrors::from(SchemaError::refused(
                path,
                CommitIdentityShapeError::NotMappingOrEachPerson.into(),
                node.at(),
            ))),
        }
    }
}
