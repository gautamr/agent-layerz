//! Why `alz memory migrate` stops before it plans or applies, worded (spec §7.14 "Moving existing
//! memory", §10.3). Each is `error [memory-migrate] <text>` on standard error and exit 1; none
//! changes anything, except [`Refusal::Stopped`], which says what was written first.

use crate::diagnostic::Message;
use crate::layer::LayerName;
use crate::untrusted_text::Stripped;

/// A refusal of the command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal<'a> {
    /// `HOME` is not an absolute path.
    HomeNotAbsolute,
    /// There is no repository here.
    NoRepository,
    /// `layer.yaml` cannot be used.
    Repair,
    /// The manifest has no `memory.id`, so there is no store.
    NoMemoryId,
    /// The layer cache cannot be verified: the phrase says why.
    CacheMiss(&'static str),
    /// Several client layers, so the store has no one client.
    SeveralClients(&'a [LayerName]),
    /// The key cannot be named or trusted: the reason, and the manual procedure.
    Key(&'a str),
    /// The store's place or content cannot be used.
    Store(&'a str),
    /// The plan printed before is not the plan now.
    Changed,
    /// The run stopped part way.
    Stopped(&'a str),
}

impl Refusal<'_> {
    /// The text after `error [memory-migrate] `.
    #[must_use]
    pub fn message(&self) -> Message {
        match self {
            Self::HomeNotAbsolute => Message::new(
                "HOME is not an absolute path, so the account folders and the project store cannot be found; nothing was changed",
            ),
            Self::NoRepository => Message::new(
                "there is no repository here; run alz memory migrate in a repository whose layer.yaml sets memory.id; nothing was changed",
            ),
            Self::Repair => Message::new(
                "layer.yaml cannot be used; run alz lint and repair it; nothing was changed",
            ),
            Self::NoMemoryId => Message::new(
                "layer.yaml sets no memory.id, so there is no project store to move the notes into; set memory.id first; nothing was changed",
            ),
            Self::CacheMiss(phrase) => Message::new("the layer cache cannot be verified (")
                .then(*phrase)
                .then("); run alz build; nothing was changed"),
            Self::SeveralClients(clients) => clients
                .iter()
                .enumerate()
                .fold(
                    Message::new("several client layers may declare an account ("),
                    |message, (index, client)| {
                        let separated = if index == 0 {
                            message
                        } else {
                            message.then(", ")
                        };
                        separated.then(Stripped::from_untrusted(client.as_str()))
                    },
                )
                .then("), so the project store has no one client; the stack may have only one; nothing was changed"),
            Self::Key(reason) => Message::new(Stripped::from_untrusted(reason)).then(
                "; move the notes by hand as the README's Project memory section says; nothing was changed",
            ),
            Self::Store(reason) => {
                Message::new(Stripped::from_untrusted(reason)).then("; nothing was changed")
            }
            Self::Changed => Message::new(
                "the sources or the project store changed since the plan was printed; the new plan is above; nothing was changed",
            ),
            Self::Stopped(text) => Message::new(Stripped::from_untrusted(text)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Refusal;

    /// Spec §7.14 "Moving existing memory": a refused key names the manual procedure.
    #[test]
    fn a_refused_key_names_the_manual_procedure_and_says_nothing_changed() {
        let text = Refusal::Key("the key is 201 characters")
            .message()
            .to_string();
        assert!(
            text.contains("by hand") && text.contains("README"),
            "{text}"
        );
        assert!(text.ends_with("nothing was changed"), "{text}");
    }

    /// Untrusted text in a reason never reaches the line with a control character.
    #[test]
    fn a_reason_is_stripped_of_control_characters() {
        let text = Refusal::Store("a\nb\u{1b}[31m").message().to_string();
        assert!(!text.contains('\n') && !text.contains('\u{1b}'), "{text:?}");
    }
}
