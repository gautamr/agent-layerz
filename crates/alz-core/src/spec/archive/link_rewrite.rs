//! The rewrite of the links of a moved block (spec §9.6 "Archive" 5). A block moves from
//! `specs/changes/<change-id>/` to `specs/<context>/`, so a relative link in it would name another
//! path: each target that lint checks is rewritten to name, from the new folder, the path it named
//! from the old one. A target that names the change's own folder is rewritten to the archive folder,
//! where the folder moves. A target that names another open change's folder, or `specs/changes/`
//! itself, moves when that change is archived, so it is SPEC307.
//!
//! Only the bytes of the targets change. A target that lint refused (SPEC150) is not rewritten;
//! archive never reaches one, because step 1 refuses the store.

use std::ops::Range;

use crate::spec::links::{Target, folded, resolve};
use crate::spec::markdown::link_target_spans;
use crate::spec::names::{ArchiveName, ContextName, KebabName};

/// What a link names among the open changes: a folder that moves when that change is archived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum OpenChangeLink {
    /// `specs/changes/` itself.
    Folder,
    /// The folder `specs/changes/<name>` of another open change, whose name is a valid one; a
    /// segment that is no change name is `Folder`, so untrusted text is never printed.
    Change(KebabName),
}

/// A line after its links are rewritten.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rewritten {
    /// The line without its line end.
    pub text: String,
    /// The first target of the line that names another open change, when one does.
    pub into_open_change: Option<OpenChangeLink>,
}

/// Where a change moves its blocks from, and to.
#[derive(Debug, Clone, Copy)]
pub(super) struct Rewriter<'a> {
    pub change: &'a KebabName,
    pub archive: &'a ArchiveName,
    pub context: &'a ContextName,
}

/// What a resolved path is, among the folders of the open changes.
enum Place<'p, 's> {
    /// Inside the folder of the change being archived, or the folder itself: the segments after it.
    Own(&'p [&'s str]),
    /// `specs/changes` or a path inside it that is not the change's own folder.
    OtherChange(OpenChangeLink),
    /// Anywhere else.
    Elsewhere,
}

/// Whether `segment` is `changes`, or may be on a file system that folds Unicode case, as
/// `links::is_hidden` tells `scenarios`.
fn may_be_changes(segment: &str) -> bool {
    !segment.is_ascii() || segment.eq_ignore_ascii_case("changes")
}

fn place<'p, 's>(segments: &'p [&'s str], change: &KebabName) -> Place<'p, 's> {
    let in_specs = segments.first().is_some_and(|first| {
        first
            .chars()
            .map(folded)
            .collect::<String>()
            .eq_ignore_ascii_case("specs")
    });
    match (in_specs, segments.get(1), segments.get(2)) {
        (true, Some(second), None) if may_be_changes(second) => {
            Place::OtherChange(OpenChangeLink::Folder)
        }
        (true, Some(second), Some(third)) if may_be_changes(second) => {
            if !second.is_ascii() {
                // It may or may not be `changes`: the message falls back to the folder of the open
                // changes and never names a change, which could be this one.
                Place::OtherChange(OpenChangeLink::Folder)
            } else if third.eq_ignore_ascii_case(change.as_str()) {
                Place::Own(segments.get(3..).unwrap_or_default())
            } else {
                Place::OtherChange(
                    KebabName::try_from(*third)
                        .map_or(OpenChangeLink::Folder, OpenChangeLink::Change),
                )
            }
        }
        _ => Place::Elsewhere,
    }
}

/// Whether a written target would not be read as a path: it starts with `#`, or with `<` outside angle
/// brackets, or its first segment holds a `:`, which reads as a scheme.
fn needs_dot_slash(written: &str, angle: bool) -> bool {
    let first = written.split('/').next().unwrap_or_default();
    written.starts_with('#') || (!angle && written.starts_with('<')) || first.contains(':')
}

/// The path from the folder `specs/<context>` to the path of `target`, both as segments: `..` for
/// each folder to climb, and `.` for the folder itself.
fn relative(context: &ContextName, target: &[String]) -> String {
    let from = ["specs", context.as_str()];
    let common = from
        .iter()
        .zip(target)
        .take_while(|(left, right)| **left == right.as_str())
        .count();
    let ups = from.len().saturating_sub(common);
    let rest = target.get(common..).unwrap_or_default();
    let steps: Vec<&str> = std::iter::repeat_n("..", ups)
        .chain(rest.iter().map(String::as_str))
        .collect();
    if steps.is_empty() {
        ".".to_owned()
    } else {
        steps.join("/")
    }
}

impl Rewriter<'_> {
    /// One target, and what it names among the open changes. `angle` says whether the target stood
    /// inside `<` and `>`.
    fn target(&self, original: &str, angle: bool) -> (String, Option<OpenChangeLink>) {
        let folder = format!("specs/changes/{}", self.change);
        let segments: Vec<String> = match resolve(&folder, original) {
            Target::Root => Vec::new(),
            Target::Inside(path) => path.segments().map(str::to_owned).collect(),
            Target::Outside => return (original.to_owned(), None),
        };
        let views: Vec<&str> = segments.iter().map(String::as_str).collect();
        let (moved, open) = match place(&views, self.change) {
            Place::Own(rest) => (
                ["specs", "archive", self.archive.as_str()]
                    .into_iter()
                    .chain(rest.iter().copied())
                    .map(str::to_owned)
                    .collect(),
                None,
            ),
            Place::OtherChange(open) => (segments.clone(), Some(open)),
            Place::Elsewhere => (segments.clone(), None),
        };
        let fragment_at = original.find('#').unwrap_or(original.len());
        let (path_part, fragment) = original
            .split_at_checked(fragment_at)
            .unwrap_or((original, ""));
        let mut written = relative(self.context, &moved);
        if path_part.ends_with('/') && !written.ends_with('/') {
            written.push('/');
        }
        if needs_dot_slash(&written, angle) {
            written.insert_str(0, "./");
        }
        written.push_str(fragment);
        (written, open)
    }

    /// The line with each target that lint checks rewritten.
    pub(super) fn line(&self, text: &str) -> Rewritten {
        let spans: Vec<Range<usize>> = link_target_spans(text);
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0_usize;
        let mut open = None;
        for span in spans {
            let original = text.get(span.clone()).unwrap_or_default();
            let angle = text
                .get(..span.start)
                .is_some_and(|before| before.ends_with('<'));
            let (written, found) = self.target(original, angle);
            out.push_str(text.get(cursor..span.start).unwrap_or_default());
            out.push_str(&written);
            cursor = span.end;
            open = open.or(found);
        }
        out.push_str(text.get(cursor..).unwrap_or_default());
        Rewritten {
            text: out,
            into_open_change: open,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OpenChangeLink, Rewriter};
    use crate::spec::names::{ArchiveName, ContextName, KebabName};

    fn rewrite(line: &str) -> (String, Option<OpenChangeLink>) {
        let change = KebabName::try_from("refunds").expect("kebab");
        let archive = ArchiveName::try_from("2027-01-15-refunds").expect("archive");
        let context = ContextName::try_from("orders").expect("context");
        let done = Rewriter {
            change: &change,
            archive: &archive,
            context: &context,
        }
        .line(line);
        (done.text, done.into_open_change)
    }

    /// Spec §9.6 "Archive" 5: the target names, from the living folder, the path it named from the
    /// change's folder; the fragment, a final slash and the angle brackets stay.
    #[test]
    fn a_target_names_the_same_path_from_the_folder_of_the_context() {
        let cases = [
            (
                "[a](../../orders/screens/a.md#top)",
                "[a](screens/a.md#top)",
            ),
            ("[a](../../payments/spec.md)", "[a](../payments/spec.md)"),
            ("[a](../../../docs/x.md)", "[a](../../docs/x.md)"),
            ("[a](../../orders/)", "[a](./)"),
            ("[a](../../orders)", "[a](.)"),
            ("[a](../../)", "[a](../)"),
            ("[a](../../..)", "[a](../..)"),
            ("[a](<../../orders/a b.md>)", "[a](<a b.md>)"),
            (
                "![i](../../orders/screens/png/x.png \"t\")",
                "![i](screens/png/x.png \"t\")",
            ),
        ];
        for (before, after) in cases {
            assert_eq!(rewrite(before), (after.to_owned(), None), "{before}");
        }
    }

    #[test]
    fn a_target_into_the_change_s_own_folder_names_the_same_path_in_the_archive_folder() {
        assert_eq!(
            rewrite("[a](notes.md) [b](./) [c](../refunds/x.md#y) [d](../../changes/refunds/)"),
            (
                "[a](../archive/2027-01-15-refunds/notes.md) [b](../archive/2027-01-15-refunds/) [c](../archive/2027-01-15-refunds/x.md#y) [d](../archive/2027-01-15-refunds/)"
                    .to_owned(),
                None
            )
        );
    }

    #[test]
    fn a_target_into_another_open_change_or_into_specs_changes_is_found_and_keeps_its_path() {
        assert_eq!(
            rewrite("[a](../returns/deltas.md)"),
            (
                "[a](../changes/returns/deltas.md)".to_owned(),
                Some(OpenChangeLink::Change(
                    KebabName::try_from("returns").expect("a change name")
                ))
            )
        );
        assert_eq!(
            rewrite("[a](..)"),
            ("[a](../changes)".to_owned(), Some(OpenChangeLink::Folder))
        );
    }

    /// A rewritten target whose first segment holds a colon gets `./`, so it is not read as a scheme.
    #[test]
    fn a_rewritten_target_that_would_read_as_a_scheme_gets_a_dot_slash() {
        assert_eq!(
            rewrite(
                "[a](../../orders/a:b.md) [c](../../orders/sub/a:b.md) [d](<../../orders/x:y>)"
            )
            .0,
            "[a](./a:b.md) [c](sub/a:b.md) [d](<./x:y>)"
        );
    }

    /// A segment that is no change name is never printed: the link is taken for `specs/changes/`.
    #[test]
    fn a_folder_of_no_change_name_is_taken_for_specs_changes() {
        assert_eq!(
            rewrite("[a](../Bad_Name/x.md)").1,
            Some(OpenChangeLink::Folder)
        );
    }

    /// A second segment that may read as `changes` on a file system that folds it is never taken for
    /// the change's own folder or named as another change: the message falls back to `specs/changes/`.
    #[test]
    fn a_non_ascii_second_segment_is_taken_for_specs_changes_and_never_names_a_change() {
        for target in [
            "../../../specs/ch\u{430}nges/refunds/x.md",
            "../../../specs/ch\u{430}nges/returns/x.md",
        ] {
            assert_eq!(
                rewrite(&format!("[a]({target})")).1,
                Some(OpenChangeLink::Folder),
                "{target}"
            );
        }
    }

    #[test]
    fn schemes_fragments_and_reference_links_stay_as_they_are() {
        let line =
            "[a](https://x.test/y) [b](#top) [c]: ../x.md <https://a.test> <a href=\"../x\">";
        assert_eq!(rewrite(line), (line.to_owned(), None));
    }

    mod laws {
        use proptest::prelude::*;

        use super::*;
        use crate::spec::links::{Target, resolve};
        use crate::spec::markdown::link_target_spans;

        fn segments() -> impl Strategy<Value = Vec<&'static str>> {
            proptest::collection::vec(
                prop_oneof![
                    Just(".."),
                    Just("."),
                    Just("a"),
                    Just("refunds"),
                    Just("orders"),
                    Just("specs"),
                    Just("changes"),
                    Just("x.md"),
                ],
                0..7,
            )
        }

        /// The repository path that a target names from a folder, or none outside the repository.
        fn names(from: &str, target: &str) -> Option<Vec<String>> {
            match resolve(from, target) {
                Target::Root => Some(Vec::new()),
                Target::Inside(path) => Some(path.segments().map(str::to_owned).collect()),
                Target::Outside => None,
            }
        }

        proptest! {
            /// Spec §9.6 "Archive" 5: a rewritten target names, from the living folder, the path the
            /// original named from the change's folder, or the same path under the archive folder
            /// when it named the change's own folder; a fragment, a final slash and angle brackets stay.
            #[test]
            fn a_rewritten_target_names_the_same_repository_path(
                steps in segments(),
                slash in any::<bool>(),
                fragment in any::<bool>(),
                angle in any::<bool>(),
            ) {
                let path = steps.join("/") + if slash && !steps.is_empty() { "/" } else { "" };
                let target = if fragment { format!("{path}#f") } else { path };
                prop_assume!(!target.is_empty() && !target.starts_with('#'));
                let Some(before) = names("specs/changes/refunds", target.split('#').next().unwrap_or_default()) else {
                    return Ok(());
                };
                let line = if angle { format!("[a](<{target}>)") } else { format!("[a]({target})") };
                let (text, _) = rewrite(&line);
                let spans = link_target_spans(&text);
                prop_assert_eq!(spans.len(), 1);
                let written = text.get(spans.first().cloned().unwrap_or(0..0)).unwrap_or_default().to_owned();
                prop_assert_eq!(written.contains('#'), fragment);
                let now = names("specs/orders", written.split('#').next().unwrap_or_default());
                let expected = match before.as_slice() {
                    [specs, changes, refunds, rest @ ..]
                        if specs == "specs" && changes == "changes" && refunds == "refunds" =>
                    {
                        ["specs", "archive", "2027-01-15-refunds"]
                            .iter()
                            .map(|segment| (*segment).to_owned())
                            .chain(rest.iter().cloned())
                            .collect()
                    }
                    _ => before,
                };
                prop_assert_eq!(now, Some(expected));
                prop_assert_eq!(
                    written.split('#').next().unwrap_or_default().ends_with('/'),
                    target.split('#').next().unwrap_or_default().ends_with('/')
                );
            }
        }
    }
}
