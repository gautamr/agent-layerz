//! The Windows forms of an absolute path (spec §9.1 "Links on Windows", §6 "The layer cache on
//! Windows"; `docs/windows-spike.md` fact 5f): a drive with a root (`C:\x`) or a UNC path
//! (`\\server\share\x`), after a `\\?\` prefix is removed (`\\?\UNC\` becomes `\\`). Everything
//! here is pure text work, so the rules are tested on every platform.
//!
//! Refused: a path relative to a drive (`C:x`), one from the root of the current drive (`\x`),
//! the empty path, a relative path, a device path (`\\.\x`, `\\?\Volume{..}\x`), a UNC path with
//! no server or no share, and any text that holds NUL.

/// The text of an absolute Windows path, with a `\\?\` prefix removed, or `None` when `text` is
/// not one. The result never starts with `\\?\`, so reading it again gives the same text.
pub(super) fn normalised(text: &str) -> Option<String> {
    if text.contains('\0') {
        return None;
    }
    match text.strip_prefix(r"\\?\") {
        // A verbatim path has `\` as its only separator, so a `/` is part of a name there, and no
        // drive or share holds such a name. It is refused rather than read as a separator.
        Some(rest) if rest.contains('/') => None,
        Some(rest) => verbatim(rest),
        None => plain(text),
    }
}

/// The part after `\\?\`: `UNC\server\share\..` or a drive path.
fn verbatim(rest: &str) -> Option<String> {
    match rest.split_at_checked(4) {
        Some((head, after)) if head.eq_ignore_ascii_case(r"UNC\") => {
            unc(after).then(|| unc_text(after))
        }
        _not_unc => drive(rest).then(|| rest.to_owned()),
    }
}

fn plain(text: &str) -> Option<String> {
    match text
        .strip_prefix(is_separator)
        .and_then(|rest| rest.strip_prefix(is_separator))
    {
        Some(after) => unc(after).then(|| unc_text(after)),
        None => drive(text).then(|| text.to_owned()),
    }
}

/// A drive letter, a colon and a separator: `C:\` or `C:/`.
fn drive(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(letter), Some(':'), Some(root)) if letter.is_ascii_alphabetic() && is_separator(root)
    )
}

/// `server<sep>share` and what may follow, after the two leading separators. A server of `.` or
/// `?` is a device path, not a share.
fn unc(after: &str) -> bool {
    let mut names = after.split(is_separator);
    matches!(
        (names.next(), names.next()),
        (Some(server), Some(share))
            if !server.is_empty() && !matches!(server, "." | "?") && !share.is_empty()
    )
}

/// The text of a UNC path whose server and share follow its two leading separators: the leading
/// separators and the one between server and share are written `\`, so `//fileserver/users`,
/// `\\fileserver\users` and `\\fileserver/users` are one text and compare equal. What follows the
/// share stays as written.
fn unc_text(after: &str) -> String {
    let (server, tail) = after.split_once(is_separator).unwrap_or((after, ""));
    let (share, rest) = tail
        .split_at_checked(tail.find(is_separator).unwrap_or(tail.len()))
        .unwrap_or((tail, ""));
    format!(r"\\{server}\{share}{rest}")
}

/// `\` and `/`: the separators of a Windows path that is not verbatim.
pub(super) fn is_separator(character: char) -> bool {
    matches!(character, '\\' | '/')
}

/// A text that [`normalised`] returned, split into its volume (`C:` or `\\server\share`) and the
/// rest. The volume ends before the fourth separator of a UNC path, and after the colon of a
/// drive path.
pub(super) fn split_volume(text: &str) -> (&str, &str) {
    let end = if text.starts_with(is_separator) {
        text.match_indices(is_separator)
            .nth(3)
            .map_or(text.len(), |(index, _separator)| index)
    } else {
        2
    };
    text.split_at_checked(end).unwrap_or((text, ""))
}
