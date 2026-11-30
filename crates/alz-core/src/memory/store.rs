//! The project store's path (spec §7.14 "The store"): `<root>/<client>/<id>/`, written from `~/`
//! so it is the same text on every machine.

use std::fmt;

use thiserror::Error;

use crate::layer::LayerName;
use crate::memory::MemoryId;

/// Where every project store lies, written from `~/`.
const ROOT: &str = "~/.local/share/agent-layerz/memory";
/// The folder name of a store whose stack has no client layer. A layer name never holds `_`, so
/// no client layer can have it.
const NO_CLIENT: &str = "_";
/// The newest handoff record, inside the store (§7.14 "Handoff").
const LATEST_HANDOFF: &str = "handoff/latest.md";

/// The client segment of a store's path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StoreClient {
    /// The stack has no client layer that may declare an account: the segment is `_`.
    NoClient,
    /// The name of the stack's client layer.
    Layer(LayerName),
}

impl fmt::Display for StoreClient {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoClient => formatter.write_str(NO_CLIENT),
            Self::Layer(layer) => layer.fmt(formatter),
        }
    }
}

/// Several client layers that may declare an account, so the store has no one client. At least
/// two layers, in stack order.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("several client layers, so the store has no one client")]
pub struct SeveralClients(Vec<LayerName>);

impl SeveralClients {
    /// The client layers, in stack order.
    #[must_use]
    pub fn layers(&self) -> &[LayerName] {
        &self.0
    }
}

/// A project's memory store: the client and the `memory.id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryStore {
    client: StoreClient,
    id: MemoryId,
}

impl MemoryStore {
    /// The store of project `id` for a stack whose client layers that may declare an account are
    /// `clients`, in stack order: none gives `_`, one gives its name.
    ///
    /// # Errors
    ///
    /// [`SeveralClients`] when there are two or more, because the segment would have to pick one
    /// client over another.
    pub fn decide(id: MemoryId, clients: &[LayerName]) -> Result<Self, SeveralClients> {
        match clients {
            [] => Ok(StoreClient::NoClient),
            [only] => Ok(StoreClient::Layer(only.clone())),
            [_, _, ..] => Err(SeveralClients(clients.to_vec())),
        }
        .map(|client| Self { client, id })
    }

    /// The client segment.
    #[must_use]
    pub const fn client(&self) -> &StoreClient {
        &self.client
    }

    /// The project's memory id.
    #[must_use]
    pub const fn id(&self) -> &MemoryId {
        &self.id
    }

    /// The store's folder as written from `~/`, with a trailing `/`:
    /// `~/.local/share/agent-layerz/memory/<client>/<id>/`.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{ROOT}/{}/{}/", self.client, self.id)
    }

    /// The newest handoff record's path, written from `~/`.
    #[must_use]
    pub fn latest_handoff(&self) -> String {
        format!("{}{LATEST_HANDOFF}", self.path())
    }
}

#[cfg(test)]
mod tests {
    use super::{MemoryStore, SeveralClients};
    use crate::layer::LayerName;
    use crate::memory::MemoryId;

    fn id(text: &str) -> MemoryId {
        MemoryId::try_from(text).expect("a memory id")
    }

    fn layer(text: &str) -> LayerName {
        LayerName::try_from(text).expect("a layer name")
    }

    /// Spec §7.14 "The store": `~/.local/share/agent-layerz/memory/<client>/<id>/`, where
    /// `<client>` is the client layer's name, or `_` when the stack has none.
    #[test]
    fn the_path_holds_the_client_or_an_underscore_and_the_id() {
        let none = MemoryStore::decide(id("billing-api"), &[]).expect("no client");
        assert_eq!(
            none.path(),
            "~/.local/share/agent-layerz/memory/_/billing-api/"
        );
        let one = MemoryStore::decide(id("billing-api"), &[layer("acme-hub")]).expect("one");
        assert_eq!(
            one.path(),
            "~/.local/share/agent-layerz/memory/acme-hub/billing-api/"
        );
        assert_eq!(
            one.latest_handoff(),
            "~/.local/share/agent-layerz/memory/acme-hub/billing-api/handoff/latest.md"
        );
    }

    /// Spec §7.14 "The store": two clients never share a store, and alz never routes across the
    /// client segment, so several clients leave no segment to write.
    #[test]
    fn several_client_layers_leave_no_store() {
        let clients = [layer("a"), layer("b"), layer("c")];
        let refused = MemoryStore::decide(id("x"), &clients).expect_err("several");
        assert_eq!(refused, SeveralClients(clients.to_vec()));
        assert_eq!(refused.layers().len(), 3);
    }
}
