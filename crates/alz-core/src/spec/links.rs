//! The links of a file (spec §9.6 "Links"): where an inline link points, as a path from the
//! repository root.

use crate::path::SafeRelPath;

/// Where a link points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// The repository root itself.
    Root,
    /// A path inside the repository.
    Inside(SafeRelPath),
    /// A place outside the repository, or one that is no safe relative path.
    Outside,
}

/// The path that `target`, read without its `#` fragment and relative to the folder `from` (a
/// path from the root, `""` for the root), names. It is worked out from the text: no file is
/// looked at.
pub(super) fn resolve(from: &str, target: &str) -> Target {
    let path = target.split('#').next().unwrap_or_default();
    if path.starts_with('/') {
        return Target::Outside;
    }
    let start: Vec<&str> = from
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let walked = path
        .split('/')
        .try_fold(start, |mut segments, segment| match segment {
            "" | "." => Some(segments),
            ".." => segments.pop().map(|_| segments),
            other => {
                segments.push(other);
                Some(segments)
            }
        });
    match walked {
        None => Target::Outside,
        Some(segments) if segments.is_empty() => Target::Root,
        Some(segments) => SafeRelPath::try_from(segments.join("/").as_str())
            .map_or(Target::Outside, Target::Inside),
    }
}

/// Whether the path lies in `specs/scenarios/`, comparing ASCII letters without regard to case as
/// §4.3 does, so `specs/Scenarios/x.md` is the folder on a file system that ignores case, and a
/// link to it does not show whether a hidden scenario of that name exists.
pub(super) fn is_hidden(path: &SafeRelPath) -> bool {
    let mut segments = path.segments();
    segments
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case("specs"))
        && segments
            .next()
            .is_some_and(|second| second.eq_ignore_ascii_case("scenarios"))
}

#[cfg(test)]
mod tests {
    use super::{Target, is_hidden, resolve};
    use crate::path::SafeRelPath;

    fn inside(text: &str) -> Target {
        Target::Inside(SafeRelPath::try_from(text).expect("a safe path"))
    }

    #[test]
    fn the_hidden_scenarios_are_told_by_ascii_case_insensitive_names() {
        for hidden in [
            "specs/scenarios",
            "specs/Scenarios/x.md",
            "SPECS/SCENARIOS/a/b.md",
        ] {
            assert!(
                is_hidden(&SafeRelPath::try_from(hidden).expect("safe")),
                "{hidden}"
            );
        }
        for open in [
            "specs",
            "specs/scenarios-x/a.md",
            "specs/orders/scenarios/a.md",
            "docs/scenarios",
        ] {
            assert!(
                !is_hidden(&SafeRelPath::try_from(open).expect("safe")),
                "{open}"
            );
        }
    }

    #[test]
    fn a_link_is_read_relative_to_the_folder_of_its_file_without_its_fragment() {
        assert_eq!(
            resolve("specs/orders", "screens/a.md#top"),
            inside("specs/orders/screens/a.md")
        );
        assert_eq!(
            resolve("specs/orders", "../payments/spec.md"),
            inside("specs/payments/spec.md")
        );
        assert_eq!(
            resolve("specs/orders", "./a//b.md"),
            inside("specs/orders/a/b.md")
        );
        assert_eq!(resolve("specs", ".."), Target::Root);
    }

    #[test]
    fn a_link_that_leaves_the_repository_or_is_no_safe_path_is_outside() {
        assert_eq!(resolve("specs", "../../x.md"), Target::Outside);
        assert_eq!(resolve("specs", "/etc/passwd"), Target::Outside);
        assert_eq!(resolve("specs", "a\\b.md"), Target::Outside);
        assert_eq!(resolve("specs", "../.git/config"), Target::Outside);
    }
}
