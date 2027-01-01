//! Settling one setting for one layer (spec §7.15 "Merging" and "Locks"): the value is kept, taken
//! or refused, and what that found is reported. Pure; the state it changes is the cell it is given.

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message, MessagePart, Where};
use crate::layer::LayerName;
use crate::merge::Origin;
use crate::untrusted_text::Stripped;
use crate::workflow::declaration::OverrideEntry;
use crate::workflow::setting::Setting;
use crate::workflow::strength::{Direction, Strength};

use super::{Applied, Cell, Lock};

/// What one layer is doing to the workflow: who it is and what the layers before it locked.
pub(super) struct Turn<'a> {
    pub(super) origin: &'a Origin,
    pub(super) locks: &'a [Lock],
    pub(super) listed: &'a [OverrideEntry],
}

impl Turn<'_> {
    fn layer(&self) -> &LayerName {
        self.origin.layer()
    }

    fn lock_of(&self, setting: Setting) -> Option<&Lock> {
        self.locks.iter().find(|lock| lock.path.covers(setting))
    }

    fn lists(&self, setting: Setting) -> bool {
        self.listed.iter().any(|entry| entry.setting() == setting)
    }
}

/// What deciding one setting found: the problems, and whether an override entry was used or a
/// lock stopped the change.
pub(super) struct Verdict {
    pub(super) found: Diagnostics,
    pub(super) spent: Option<Setting>,
    pub(super) overridden: Option<Applied>,
}

impl Verdict {
    fn quiet() -> Self {
        Self {
            found: Diagnostics::new(),
            spent: None,
            overridden: None,
        }
    }
}

pub(super) fn place(layer: &LayerName) -> Where {
    Where::layer_file(
        Stripped::from_untrusted(layer.as_str()),
        Stripped::from_untrusted("layer.yaml"),
    )
}

fn path_part(setting: Setting) -> MessagePart {
    MessagePart::from(Stripped::from_untrusted(&setting.path()))
}

fn layer_quoted(message: Message, layer: &LayerName) -> Message {
    message
        .then("layer '")
        .then(MessagePart::printable(layer))
        .then("'")
}

/// Settles `proposed` as the new value of the setting in `cell`, by the rules of §7.15 "Merging"
/// and "Locks". A value that is refused leaves the cell as it was.
pub(super) fn settle<T: Strength + Clone>(
    cell: &mut Cell<T>,
    proposed: T,
    setting: Setting,
    turn: &Turn<'_>,
) -> Verdict {
    let direction = cell.value.compare(&proposed);
    let accept = |cell: &mut Cell<T>, proposed: T| {
        cell.value = proposed;
        cell.set_by = Some(turn.origin.clone());
    };
    match (direction, turn.lock_of(setting), cell.set_by.clone()) {
        // The same value keeps the earlier value, its order included, and the earlier setter.
        (Direction::Same, _, Some(_)) => Verdict::quiet(),
        (Direction::Same | Direction::Tighter, _, _) | (Direction::Weaker, None, None) => {
            accept(cell, proposed);
            Verdict::quiet()
        }
        (Direction::Weaker, Some(lock), _) => Verdict {
            found: Diagnostics::new().with(Diagnostic::error(
                Code::Workflow,
                Some(place(turn.layer())),
                layer_quoted(Message::new(""), turn.layer())
                    .then(" cannot change ")
                    .then(path_part(setting))
                    .then(": ")
                    .then("layer '")
                    .then(MessagePart::printable(lock.origin.layer()))
                    .then("' locked it, and a locked key can only be tightened"),
            )),
            spent: Some(setting),
            overridden: None,
        },
        (Direction::Weaker, None, Some(earlier)) if turn.lists(setting) => {
            accept(cell, proposed);
            Verdict {
                found: Diagnostics::new().with(Diagnostic::warning(
                    Code::Workflow,
                    Some(place(turn.layer())),
                    layer_quoted(Message::new("override: "), turn.layer())
                        .then(" weakens ")
                        .then(path_part(setting))
                        .then(", which layer '")
                        .then(MessagePart::printable(earlier.layer()))
                        .then("' set"),
                )),
                spent: Some(setting),
                overridden: Some(Applied {
                    setting,
                    origin: turn.origin.clone(),
                }),
            }
        }
        (Direction::Weaker, None, Some(earlier)) => Verdict {
            found: Diagnostics::new().with(Diagnostic::error(
                Code::Workflow,
                Some(place(turn.layer())),
                layer_quoted(Message::new(""), turn.layer())
                    .then(" weakens ")
                    .then(path_part(setting))
                    .then(", which layer '")
                    .then(MessagePart::printable(earlier.layer()))
                    .then("' set; list it in workflow.overrides with a reason"),
            )),
            spent: None,
            overridden: None,
        },
    }
}
