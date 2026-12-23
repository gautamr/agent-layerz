//! DOC101 and DOC105: the names of a task board and of evidence folders (spec §9.5).

/// The folders that hold evidence or an audit trail, compared ignoring ASCII case.
const EVIDENCE_FOLDERS: [&str; 8] = [
    "evidence",
    "audit",
    "audits",
    "audit-trail",
    "history",
    "archive",
    "archived",
    "review-evidence",
];

/// The folders of a Backlog.md board in the root.
const BOARD_FOLDERS: [&str; 2] = ["backlog", ".backlog"];

/// The configuration file of a Backlog.md board in the root.
const BOARD_FILE: &str = "backlog.config.yml";

/// Whether `name` is the name of an evidence or audit folder.
pub(super) fn is_evidence_folder(name: &str) -> bool {
    EVIDENCE_FOLDERS
        .iter()
        .any(|folder| name.eq_ignore_ascii_case(folder))
}

/// Whether a root folder called `name` is a task board.
pub(super) fn is_board_folder(name: &str) -> bool {
    BOARD_FOLDERS
        .iter()
        .any(|folder| name.eq_ignore_ascii_case(folder))
}

/// Whether a root file called `name` is a task board's configuration.
pub(super) fn is_board_file(name: &str) -> bool {
    name.eq_ignore_ascii_case(BOARD_FILE)
}
