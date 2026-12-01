//! Detection of unmigrated memory (spec §7.14 "Detecting unmigrated memory"): from the
//! names alone, how many notes of an account folder the project store lacks, and the warning
//! `memory-migrate` that says so. No file is opened, so no bytes enter this module.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;

use crate::Stripped;
use crate::diagnostic::{Code, Diagnostic, Message, Where};
use crate::memory::migrate::NoteName;

/// How many of `account` the store does not hold, the names compared as the plan compares them
/// (case and normalisation form folded), so `Foo.md` in the store holds `foo.md`. Each name of
/// `account` counts once; the order of either list does not matter.
#[must_use]
pub fn missing_from_store(account: &[NoteName], store: &[NoteName]) -> usize {
    let held: BTreeSet<_> = store.iter().map(NoteName::folded).collect();
    account
        .iter()
        .map(NoteName::folded)
        .collect::<BTreeSet<_>>()
        .iter()
        .filter(|name| !held.contains(name))
        .count()
}

/// The warning `memory-migrate` at `layer.yaml`: `<n> memory notes in <folder> are not in the
/// project store; run alz memory migrate` (`1 memory note in <folder> is not` for one). `folder`
/// is the account folder, written from `~/` when it lies in the home folder; it is untrusted text
/// and is stripped.
#[must_use]
pub fn warning(folder: &str, missing: NonZeroUsize) -> Diagnostic {
    let (noun, rest) = if missing.get() == 1 {
        (
            " memory note in ",
            " is not in the project store; run alz memory migrate",
        )
    } else {
        (
            " memory notes in ",
            " are not in the project store; run alz memory migrate",
        )
    };
    Diagnostic::warning(
        Code::MemoryMigrate,
        Some(Where::repository_file(Stripped::from_untrusted(
            "layer.yaml",
        ))),
        Message::new(missing.get())
            .then(noun)
            .then(Stripped::from_untrusted(folder))
            .then(rest),
    )
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroUsize;

    use super::{missing_from_store, warning};
    use crate::memory::migrate::NoteName;

    fn names(list: &[&str]) -> Vec<NoteName> {
        list.iter()
            .map(|name| NoteName::try_from(*name).expect("a note name"))
            .collect()
    }

    /// Spec §7.14 "Detecting unmigrated memory": names the store lacks are counted.
    #[test]
    fn a_name_the_store_lacks_is_missing() {
        assert_eq!(
            missing_from_store(&names(&["a.md", "b.md"]), &names(&["a.md"])),
            1
        );
        assert_eq!(missing_from_store(&names(&["a.md"]), &[]), 1);
        assert_eq!(missing_from_store(&[], &names(&["a.md"])), 0);
    }

    /// Spec §7.14 "The plan": names are compared as a file system that ignores case sees them.
    #[test]
    fn a_case_variant_or_another_normal_form_in_the_store_counts_as_present() {
        assert_eq!(
            missing_from_store(
                &names(&["Foo.md", "MEMORY.md"]),
                &names(&["foo.md", "memory.md"])
            ),
            0
        );
        assert_eq!(
            missing_from_store(&names(&["caf\u{e9}.md"]), &names(&["cafe\u{301}.md"])),
            0
        );
    }

    /// The count does not depend on order or on a name listed twice.
    #[test]
    fn the_count_ignores_order_and_repeats() {
        let account = names(&["b.md", "a.md", "a.md"]);
        assert_eq!(missing_from_store(&account, &[]), 2);
    }

    /// Spec §7.14 "Detecting unmigrated memory": the message names the folder, the count and the command.
    #[test]
    fn the_warning_names_the_folder_the_count_and_the_command() {
        let two = warning("~/.claude", NonZeroUsize::new(2).expect("two"));
        assert_eq!(
            two.to_string(),
            "warning [memory-migrate] layer.yaml: 2 memory notes in ~/.claude are not in the project store; run alz memory migrate"
        );
        let one = warning("~/.claude", NonZeroUsize::MIN);
        assert!(
            one.to_string().ends_with(
                "1 memory note in ~/.claude is not in the project store; run alz memory migrate"
            ),
            "{one}"
        );
    }

    /// Untrusted text in the folder never reaches the line.
    #[test]
    fn the_warning_strips_control_characters_of_the_folder() {
        let line = warning("~/.claude\n-x\u{1b}[31m", NonZeroUsize::MIN).to_string();
        assert!(!line.contains('\n') && !line.contains('\u{1b}'), "{line:?}");
    }
}
