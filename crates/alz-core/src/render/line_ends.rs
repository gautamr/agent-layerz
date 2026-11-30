//! The warning `line-ends` (spec §4.3 "Line ends"): a file that the build copies from a layer
//! unchanged, a hook script, a file of a skill or a passthrough file, whose bytes start with `#!`
//! and hold a carriage return. A shell reads the carriage return as part of each line, so the
//! script fails to run, and with the `.gitattributes` block git no longer repairs a script that
//! was saved with CR LF line ends. The file is still copied as it is.

use std::collections::BTreeSet;

use alz_adapter::TargetId;

use crate::diagnostic::{Code, Diagnostic, Diagnostics, Message};
use crate::item::{HookAction, Skill, place};
use crate::layer::LayerName;
use crate::merge::{Contribution, Merged, OrderedSet, Replace, Traced};
use crate::path::SafeRelPath;

/// What a warning says.
const MESSAGE: &str = "starts with '#!' and holds a carriage return; a shell reads it as part of each line, so the script fails to run; save it with LF line ends";

/// Whether the bytes start with `#!` and hold a carriage return.
fn is_script_with_carriage_return(bytes: &[u8]) -> bool {
    bytes.starts_with(b"#!") && bytes.contains(&b'\r')
}

/// One warning for each such file of the build, once each: the hook scripts, the files of the
/// skills and the passthrough files of `targets`, in that order, each group in the order of its
/// merged model.
pub(crate) fn warnings(merged: &Merged, targets: &OrderedSet<TargetId>) -> Diagnostics {
    let hooks = merged.hooks().iter().filter_map(|traced| {
        match traced.value().action() {
            HookAction::Run(script) => Some((traced, script.path(), script.bytes())),
            HookAction::Command(_) => None,
        }
        .and_then(|(traced, path, bytes)| winner(traced).map(|layer| (layer, path, bytes)))
    });
    let skills = merged.skills().iter().flat_map(|(_, traced)| {
        match traced.value() {
            Skill::Directory(directory) => directory.files(),
            Skill::Command(_) => &[],
        }
        .iter()
        .filter_map(|file| winner(traced).map(|layer| (layer, file.path(), file.bytes())))
    });
    let passthrough = targets.iter().flat_map(|target| {
        merged
            .passthrough()
            .get(target)
            .into_iter()
            .flat_map(Replace::iter)
            .filter_map(|(_, file)| {
                winner(file).map(|layer| (layer, file.value().source(), file.value().bytes()))
            })
    });
    hooks
        .chain(skills)
        .chain(passthrough)
        .filter(|(_, _, bytes)| is_script_with_carriage_return(bytes))
        .scan(BTreeSet::new(), |seen, (layer, path, _)| {
            Some(
                seen.insert((layer.clone(), path.clone()))
                    .then(|| warning(layer, path)),
            )
        })
        .flatten()
        .fold(Diagnostics::new(), Diagnostics::with)
}

/// The layer whose file the build copies: the most specific one that contributed to the item.
fn winner<T>(traced: &Traced<T>) -> Option<&LayerName> {
    traced
        .provenance()
        .contributions()
        .last()
        .map(Contribution::layer)
}

fn warning(layer: &LayerName, path: &SafeRelPath) -> Diagnostic {
    Diagnostic::warning(
        Code::LineEnds,
        Some(place(layer, path)),
        Message::new(MESSAGE),
    )
}
