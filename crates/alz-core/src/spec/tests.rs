//! Tests of `alz spec lint` from spec §9.6, over an in-memory store. Each test names the guarantee it
//! protects; the section and the rule are in the name or the comment.

use std::collections::BTreeMap;
use std::io::ErrorKind;

use crate::path::SafeRelPath;
use crate::spec::Scope;
use crate::spec::{
    Contents, EntryKind, KebabName, LintError, LintOptions, ListedEntry, Listing, Presence,
    SourceFailure, SpecSource, lint,
};
use crate::workflow::Gate;

/// A store held in memory: a path is a file, or a link, or a file the limits refuse.
#[derive(Clone)]
enum Node {
    File(String),
    Link,
    TooLarge,
    NotUtf8,
}

#[derive(Clone, Default)]
struct Memory {
    nodes: BTreeMap<String, Node>,
    /// Folders that exist without a file in them.
    folders: Vec<String>,
}

impl Memory {
    fn put(mut self, path: &str, text: &str) -> Self {
        self.nodes
            .insert(path.to_owned(), Node::File(text.to_owned()));
        self
    }

    fn node(mut self, path: &str, node: Node) -> Self {
        self.nodes.insert(path.to_owned(), node);
        self
    }

    fn without(mut self, path: &str) -> Self {
        self.nodes.remove(path);
        self
    }

    fn replace(self, path: &str, from: &str, to: &str) -> Self {
        let text = match self.nodes.get(path) {
            Some(Node::File(text)) => text.replace(from, to),
            Some(Node::Link | Node::TooLarge | Node::NotUtf8) | None => {
                panic!("no file {path} to edit")
            }
        };
        self.put(path, &text)
    }

    /// The paths that start with `prefix`, in order, found without a walk of the whole store.
    fn under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a String> {
        self.nodes
            .range::<str, _>((
                std::ops::Bound::Included(prefix),
                std::ops::Bound::Unbounded,
            ))
            .map(|(key, _)| key)
            .take_while(move |key| key.starts_with(prefix))
    }

    /// Every path that is a folder: the folders above a node, and the empty ones.
    fn is_folder(&self, path: &str) -> bool {
        let prefix = format!("{path}/");
        self.under(&prefix).next().is_some()
            || self
                .folders
                .iter()
                .any(|folder| folder == path || folder.starts_with(&prefix))
    }
}

impl SpecSource for Memory {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        let folder = folder.as_str();
        if let Some(node) = self.nodes.get(folder) {
            return Ok(Listing::NotAFolder(match node {
                Node::Link => EntryKind::Link,
                Node::File(_) | Node::TooLarge | Node::NotUtf8 => EntryKind::File,
            }));
        }
        if !self.is_folder(folder) {
            return Ok(Listing::Missing);
        }
        let prefix = format!("{folder}/");
        let names: std::collections::BTreeSet<String> = self
            .under(&prefix)
            .chain(self.folders.iter())
            .filter_map(|key| key.strip_prefix(&prefix))
            .filter_map(|rest| rest.split('/').next())
            .map(str::to_owned)
            .collect();
        if names.len() > limit {
            return Ok(Listing::TooMany);
        }
        Ok(Listing::Entries(
            names
                .into_iter()
                .map(|name| {
                    let path = format!("{prefix}{name}");
                    let kind = match self.nodes.get(&path) {
                        Some(Node::Link) => EntryKind::Link,
                        Some(_) => EntryKind::File,
                        None => EntryKind::Folder,
                    };
                    ListedEntry { name, kind }
                })
                .collect(),
        ))
    }

    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        Ok(match self.nodes.get(file.as_str()) {
            Some(Node::File(text)) => Contents::Text(text.clone()),
            Some(Node::Link) => Contents::Link,
            Some(Node::TooLarge) => Contents::TooLarge,
            Some(Node::NotUtf8) => Contents::NotUtf8,
            None => Contents::Missing,
        })
    }

    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        let text = path.as_str();
        Ok(match self.nodes.get(text) {
            Some(Node::Link) => Presence::Absent,
            Some(_) => Presence::Present,
            None if self.is_folder(text) => Presence::Present,
            None => Presence::Absent,
        })
    }
}

/// Fails every read, as an operating system that cannot be asked.
struct Failing;

impl SpecSource for Failing {
    fn list(&mut self, _: &SafeRelPath, _: usize) -> Result<Listing, SourceFailure> {
        Err(SourceFailure {
            path: "specs".to_owned(),
            kind: ErrorKind::PermissionDenied,
        })
    }
    fn read(&mut self, _: &SafeRelPath) -> Result<Contents, SourceFailure> {
        Ok(Contents::Missing)
    }
    fn look(&mut self, _: &SafeRelPath) -> Result<Presence, SourceFailure> {
        Ok(Presence::Absent)
    }
}

const README: &str = "# Specs\n\n| Context | Prefix | Spec | Owner role |\n| --- | --- | --- | --- |\n| orders | ORD | orders/spec.md | domain-expert |\n| payments | PAY | payments/spec.md | domain-expert |\n\nOpen questions go to: Q-register.\n";

const ORDERS: &str = "# Orders capability spec\n\n## Requirements\n\n### REQ-ORD-001 Order total\nWhen the customer pays, the system shall send a receipt.\n- Stories: S-1.\n\nScenario: Pay an order           (REQ-ORD-001)\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n";

const PAYMENTS: &str = "# Payments capability spec\n\n## Requirements\n\n### REQ-PAY-001 Card charge\nWhen the customer pays, the system shall charge the card.\n\nScenario: Charge a card\n  Given a valid card\n  When the customer pays\n  Then the card is charged\n";

const DELTAS: &str = "# refunds deltas\n\n## ADDED\n\n### REQ-ORD-002 Refund total\nWhen a refund is approved, the system shall refund the order total.\n\nScenario: Approve a refund\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n";

const PROPOSAL: &str =
    "# refunds Refunds\nBoard: TASK-1. Contexts: ORD.\n\n## Why\nCustomers ask for refunds.\n";

const SCREEN: &str = "---\nscreen: order-detail\nkind: design\nsource: S-4\npurpose: See an order\nrequirements: [REQ-ORD-001]\n---\n\n## Fields\n| Field (as shown) | Meaning | Type | Unit / format | Empty allowed | Source | Requirement |\n| --- | --- | --- | --- | --- | --- | --- |\n| \"Total\" | order total | decimal | EUR | no | computed by API | REQ-ORD-001 |\n\n## States\n| State | Shown when | Image | Requirement |\n| --- | --- | --- | --- |\n| empty | no items | order-detail--empty.png | REQ-ORD-001 |\n| error | server error | — not drawn — | [NEEDS CLARIFICATION: what is shown?; Q-13] |\n\n## Actions and navigation\n| Action | Result | Requirement |\n| --- | --- | --- |\n| Pay | opens payment | REQ-ORD-001 |\n\n## Text keys\n| Key | Text shown | Notes (plural, variables, max length) |\n| --- | --- | --- |\n| total | Total | none |\n";

const SOURCE: &str = "---\nsource: S-4\nkind: document\ntitle: Brief\ncovers: all\nrequirements: [REQ-ORD-001]\n---\n\n## Candidate requirements\n| # | As the source states it | Cited at | Status | Requirement |\n| --- | --- | --- | --- | --- |\n| C1 | refunds need approval | §4.2 | decided (owner, §4.2) | REQ-ORD-001 |\n\n## Rules\n| Rule | Cited at | Status | Requirement |\n| --- | --- | --- | --- |\n| totals include tax | §2 | proposed | REQ-ORD-001 |\n\n## Terms\n| Term | Meaning as the source uses it | Cited at |\n| --- | --- | --- |\n| order | a purchase | §1 |\n";

const ARCHITECTURE: &str = "# orders architecture\n\nOverview for people.\n\n## Elements\n\n### ARC-ORD-001 Order store\nThe order store keeps each order and its total.\nAddresses: REQ-ORD-001\n";

const DESIGN: &str = "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n## Architecture ADDED\n\n### ARC-ORD-002 Refund ledger\nRecords each refund against its order.\nAddresses: REQ-ORD-001, REQ-ORD-002\n";

const HIDDEN: &str = "# refund-limit\nCovers: REQ-ORD-001, REQ-ORD-002\nRuns against: staging\n\n## Steps\n1. Pay an order.\n\n## Expected\n- A receipt.\n\n## Judge\nA receipt is sent.\n";

/// A store with no finding: two contexts, a living architecture, a change with its design, an
/// intake file of each kind and a state image.
fn clean() -> Memory {
    Memory::default()
        .put("specs/README.md", README)
        .put("specs/orders/spec.md", ORDERS)
        .put("specs/payments/spec.md", PAYMENTS)
        .put("specs/orders/screens/order-detail.md", SCREEN)
        .node(
            "specs/orders/screens/png/order-detail--empty.png",
            Node::File(String::new()),
        )
        .put("specs/orders/sources/S-4.md", SOURCE)
        .put("specs/changes/refunds/deltas.md", DELTAS)
        .put("specs/changes/refunds/proposal.md", PROPOSAL)
        .put("specs/changes/refunds/design.md", DESIGN)
        .put("specs/orders/architecture.md", ARCHITECTURE)
        .put("specs/scenarios/orders/refund-limit.md", HIDDEN)
}

/// The clean store without the design of `refunds`, for a test that replaces the change's deltas:
/// the design cites the requirement the clean deltas add.
fn without_design() -> Memory {
    clean().without("specs/changes/refunds/design.md")
}

fn run(store: &Memory, options: &LintOptions) -> Vec<String> {
    let mut source = store.clone();
    lint(&mut source, options)
        .expect("the store can be read")
        .findings()
        .iter()
        .map(|finding| match finding.line() {
            Some(line) => format!("{}:{} {}", finding.path(), line, finding.rule().as_str()),
            None => format!("{} {}", finding.path(), finding.rule().as_str()),
        })
        .collect()
}

fn found(store: &Memory) -> Vec<String> {
    run(store, &LintOptions::default())
}

fn with_scenarios(store: &Memory) -> Vec<String> {
    run(
        store,
        &LintOptions {
            scenarios: true,
            ..LintOptions::default()
        },
    )
}

fn change(name: &str) -> KebabName {
    KebabName::try_from(name).expect("a kebab name")
}

#[test]
fn a_store_that_follows_the_spec_has_no_finding_and_every_file_is_read_once() {
    let mut source = Recording {
        store: clean(),
        listed: Vec::new(),
        read: Vec::new(),
        looked: Vec::new(),
    };
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    assert_eq!(report.findings(), &[]);
    // README, two specs, the living architecture, the screen, the source, deltas, proposal and
    // design: not the hidden scenario.
    assert_eq!(report.files_read(), 9);
    let mut reads = source.read.clone();
    reads.sort();
    let before = reads.len();
    reads.dedup();
    assert_eq!((before, reads.len()), (9, 9), "{:?}", source.read);
    assert!(
        !source
            .read
            .iter()
            .any(|path| path.starts_with("specs/scenarios"))
    );
    assert!(
        !source
            .listed
            .iter()
            .any(|path| path.starts_with("specs/scenarios"))
    );
    assert_eq!(with_scenarios(&clean()), Vec::<String>::new());
}

// ---- SPEC101, SPEC102 ----

#[test]
fn spec101_a_missing_readme_is_a_finding_and_the_rules_that_need_the_contexts_stay_undecided() {
    let store = clean().without("specs/README.md");
    assert_eq!(found(&store), ["specs/README.md SPEC101"]);
}

#[test]
fn spec101_a_readme_without_the_context_table_is_a_finding() {
    let store = clean().put("specs/README.md", "# Specs\n\nNo table here.\n");
    assert_eq!(found(&store), ["specs/README.md SPEC101"]);
}

#[test]
fn spec101_a_row_with_another_spec_cell_or_a_bad_prefix_is_a_finding_at_its_line() {
    let wrong_spec = clean().replace("specs/README.md", "| payments/spec.md |", "| other.md |");
    assert!(found(&wrong_spec).contains(&"specs/README.md:6 SPEC101".to_owned()));
    let bad_prefix = clean().replace("specs/README.md", "| PAY |", "| pay |");
    assert!(found(&bad_prefix).contains(&"specs/README.md:6 SPEC101".to_owned()));
}

#[test]
fn spec101_a_context_or_a_prefix_in_two_rows_is_a_finding_at_the_second() {
    let twice = clean().replace("specs/README.md", "| payments | PAY |", "| orders | PAY |");
    assert_eq!(
        found(&twice),
        [
            "specs/README.md:6 SPEC101",
            "specs/payments/ SPEC101",
            "specs/payments/spec.md:5 SPEC113"
        ]
    );
    let same_prefix = clean().replace(
        "specs/README.md",
        "| payments | PAY |",
        "| payments | ORD |",
    );
    assert_eq!(
        found(&same_prefix),
        [
            "specs/README.md:6 SPEC101",
            "specs/payments/ SPEC101",
            "specs/payments/spec.md:5 SPEC113"
        ]
    );
}

#[test]
fn spec101_a_context_without_its_folder_and_a_folder_without_its_row() {
    let no_folder = clean().without("specs/payments/spec.md");
    assert_eq!(found(&no_folder), ["specs/README.md:6 SPEC101"]);
    let no_row = clean().put("specs/billing/spec.md", PAYMENTS);
    assert!(found(&no_row).contains(&"specs/billing/ SPEC101".to_owned()));
}

#[test]
fn spec101_reserved_names_are_not_contexts() {
    let store = clean().replace("specs/README.md", "| payments | PAY |", "| archive | PAY |");
    assert!(found(&store).contains(&"specs/README.md:6 SPEC101".to_owned()));
}

#[test]
fn spec102_an_entry_outside_the_layout_or_with_a_name_outside_its_grammar_is_a_finding() {
    let store = clean()
        .put("specs/orders/notes.md", "x")
        .put("specs/notes.txt", "x")
        .put("specs/Orders/spec.md", "x")
        .put("specs/orders/screens/Order_Detail.md", "x")
        .put("specs/orders/sources/S 4.md", "x")
        .put("specs/orders/screens/png/order-detail.png", "x")
        .put("specs/changes/refunds/notes.md", "x")
        .put("specs/changes/Bad_Name/deltas.md", "x")
        .put("specs/archive/2027-02-30-refunds/deltas.md", "x");
    let all = found(&store);
    for path in [
        "specs/orders/notes.md SPEC102",
        "specs/notes.txt SPEC102",
        "specs/Orders/ SPEC102",
        "specs/orders/screens/Order_Detail.md SPEC102",
        "specs/orders/sources/S 4.md SPEC102",
        "specs/orders/screens/png/order-detail.png SPEC102",
        "specs/changes/refunds/notes.md SPEC102",
        "specs/changes/Bad_Name/ SPEC102",
        "specs/archive/2027-02-30-refunds/ SPEC102",
    ] {
        assert!(all.contains(&path.to_owned()), "{path} in {all:?}");
    }
}

#[test]
fn spec102_a_gitkeep_file_is_ignored_and_an_archive_with_a_real_day_is_part_of_the_layout() {
    let store = clean()
        .put("specs/orders/.gitkeep", "")
        .put("specs/changes/.gitkeep", "")
        .put(
            "specs/archive/2027-02-28-old-change/deltas.md",
            "# old-change deltas\n",
        )
        .put("specs/archive/2028-02-29-leap/proposal.md", "x");
    assert_eq!(found(&store), Vec::<String>::new());
}

// ---- SPEC110 to SPEC113 ----

#[test]
fn spec110_a_heading_without_an_id_or_a_title_or_with_a_broken_id_is_a_finding() {
    for heading in [
        "### Order total",
        "### REQ-ORD-001",
        "### REQ-ORD-1 Order total",
        "### REQ-ord-001 Order total",
    ] {
        let store = clean().replace(
            "specs/orders/spec.md",
            "### REQ-ORD-001 Order total",
            heading,
        );
        assert!(
            found(&store).contains(&"specs/orders/spec.md:5 SPEC110".to_owned()),
            "{heading}"
        );
    }
}

#[test]
fn spec110_a_front_matter_id_and_a_covers_id_that_break_the_grammar_are_findings() {
    let front = clean().replace(
        "specs/orders/screens/order-detail.md",
        "requirements: [REQ-ORD-001]",
        "requirements: [REQ-ORD-1, ORD-001]",
    );
    assert_eq!(
        found(&front),
        ["specs/orders/screens/order-detail.md:6 SPEC110"]
    );
    let covers = clean().replace(
        "specs/scenarios/orders/refund-limit.md",
        "REQ-ORD-002",
        "REQ-ORD-02",
    );
    assert_eq!(
        with_scenarios(&covers),
        ["specs/scenarios/orders/refund-limit.md:2 SPEC110"]
    );
}

#[test]
fn spec110_an_id_cell_that_starts_with_req_and_breaks_the_grammar_is_spec110_not_spec143() {
    let store = clean().replace(
        "specs/orders/screens/order-detail.md",
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | REQ-ORD-01 |",
    );
    assert_eq!(
        found(&store),
        ["specs/orders/screens/order-detail.md:23 SPEC110"]
    );
}

#[test]
fn spec111_an_id_defined_twice_among_the_living_specs_names_its_first_definition() {
    let twice = format!(
        "{ORDERS}\n### REQ-ORD-001 Again\nWhen the customer pays, the system shall send a receipt.\n\nScenario: Again\n  Given a\n  When b\n  Then c\n"
    );
    let store = clean().put("specs/orders/spec.md", &twice);
    let mut source = store.clone();
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    let lines: Vec<String> = report
        .findings()
        .iter()
        .map(|finding| {
            format!(
                "{}:{} {}",
                finding.path(),
                finding.line().map_or(0, std::num::NonZeroU32::get),
                finding.rule().as_str()
            )
        })
        .collect();
    assert_eq!(lines, ["specs/orders/spec.md:14 SPEC111"]);
    let printed = report
        .findings()
        .first()
        .expect("one")
        .clone()
        .into_diagnostic()
        .to_string();
    assert_eq!(
        printed,
        "error [spec] specs/orders/spec.md:14: SPEC111 REQ-ORD-001 is defined twice; first at specs/orders/spec.md:5"
    );
}

#[test]
fn spec112_an_added_id_that_a_living_spec_an_archive_or_another_change_uses_is_a_finding() {
    let in_spec = without_design().replace(
        "specs/changes/refunds/deltas.md",
        "REQ-ORD-002",
        "REQ-ORD-001",
    );
    assert_eq!(
        found(&in_spec),
        ["specs/changes/refunds/deltas.md:5 SPEC112"]
    );
    let archived = without_design().put(
        "specs/archive/2027-01-15-old/deltas.md",
        "# old deltas\n\n## REMOVED\n### REQ-ORD-002 Gone\nBased on: 0123456789abcdef0123456789abcdef01234567\nReason: no longer sold\n",
    );
    assert_eq!(
        found(&archived),
        ["specs/changes/refunds/deltas.md:5 SPEC112"]
    );
    let other = without_design().put(
        "specs/changes/other/deltas.md",
        &DELTAS.replace("refunds", "other"),
    );
    assert_eq!(
        found(&other),
        [
            "specs/changes/other/deltas.md:5 SPEC112",
            "specs/changes/refunds/deltas.md:5 SPEC112"
        ]
    );
}

#[test]
fn spec113_an_id_whose_prefix_is_not_its_contexts_or_no_contexts_is_a_finding() {
    let wrong = without_design().replace("specs/payments/spec.md", "REQ-PAY-001", "REQ-ORD-012");
    assert_eq!(found(&wrong), ["specs/payments/spec.md:5 SPEC113"]);
    let none = without_design().replace(
        "specs/changes/refunds/deltas.md",
        "REQ-ORD-002",
        "REQ-XYZ-002",
    );
    assert_eq!(found(&none), ["specs/changes/refunds/deltas.md:5 SPEC113"]);
}

// ---- SPEC114 to SPEC117 ----

#[test]
fn spec114_a_sentence_in_none_of_the_ears_shapes_is_a_finding_at_the_sentence() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "When the customer pays, the system shall send a receipt.",
        "The system should send a receipt.",
    );
    assert_eq!(found(&store), ["specs/orders/spec.md:6 SPEC114"]);
    let none = clean().replace(
        "specs/orders/spec.md",
        "When the customer pays, the system shall send a receipt.\n",
        "",
    );
    assert_eq!(found(&none), ["specs/orders/spec.md:5 SPEC114"]);
}

#[test]
fn spec114_a_sentence_may_span_lines_and_stops_at_a_link_line() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "When the customer pays, the system shall send a receipt.",
        "When the customer pays,\nthe system shall send\na receipt.",
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn spec115_an_unmeasurable_word_in_a_sentence_is_a_finding() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "send a receipt",
        "send a receipt quickly",
    );
    assert_eq!(found(&store), ["specs/orders/spec.md:6 SPEC115"]);
    let printed = {
        let mut source = store.clone();
        lint(&mut source, &LintOptions::default())
            .expect("readable")
            .findings()
            .first()
            .expect("one")
            .clone()
            .into_diagnostic()
            .to_string()
    };
    assert_eq!(
        printed,
        "error [spec] specs/orders/spec.md:6: SPEC115 REQ-ORD-001 uses the unmeasurable word quickly"
    );
}

#[test]
fn spec116_a_requirement_without_a_scenario_is_a_finding_at_its_heading() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "\nScenario: Pay an order           (REQ-ORD-001)\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n",
        "",
    );
    assert_eq!(found(&store), ["specs/orders/spec.md:5 SPEC116"]);
    let in_added = clean().replace("specs/changes/refunds/deltas.md", "Scenario: Approve a refund\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n", "");
    assert_eq!(
        found(&in_added),
        ["specs/changes/refunds/deltas.md:5 SPEC116"]
    );
}

#[test]
fn spec117_a_scenario_needs_a_name_a_given_exactly_one_when_a_then_and_its_own_tag() {
    let cases = [
        (
            "Scenario: Pay an order           (REQ-ORD-001)\n  Given an open order\n  When the customer pays\n  Then a receipt is sent",
            "Scenario:\n  Given an open order\n  When the customer pays\n  Then a receipt is sent",
        ),
        ("  Given an open order\n", ""),
        (
            "  When the customer pays\n",
            "  When the customer pays\n  When the customer pays again\n",
        ),
        ("  Then a receipt is sent", ""),
        ("(REQ-ORD-001)", "(REQ-ORD-009)"),
        (
            "  Then a receipt is sent",
            "  Then a receipt is sent\n  Meanwhile nothing",
        ),
        (
            "  When the customer pays\n  Then a receipt is sent",
            "  When the customer pays\n  And again\n  Then a receipt is sent",
        ),
        (
            "  Given an open order\n  When the customer pays",
            "  When the customer pays\n  Given an open order",
        ),
    ];
    for (from, to) in cases {
        let store = clean().replace("specs/orders/spec.md", from, to);
        let all = found(&store);
        assert!(
            all.iter().any(|finding| finding.ends_with("SPEC117")),
            "{to:?} gave {all:?}"
        );
    }
}

#[test]
fn spec117_and_continues_a_given_or_a_then_and_a_scenario_may_have_no_tag() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "Scenario: Pay an order           (REQ-ORD-001)\n  Given an open order\n  When the customer pays\n  Then a receipt is sent",
        "Scenario: Pay an order\n  Given an open order\n  And a voucher\n  When the customer pays\n  Then a receipt is sent\n  And a mail",
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn rules_skip_fenced_code_but_the_marker_rule_reads_it() {
    let fenced = clean().replace(
        "specs/orders/spec.md",
        "- Stories: S-1.",
        "```\n### Not a heading\nScenario:\n[NEEDS CLARIFICATION: fenced]\n```",
    );
    assert_eq!(found(&fenced), ["specs/orders/spec.md:10 SPEC120"]);
}

// ---- SPEC120, SPEC121 ----

#[test]
fn spec120_a_marker_that_is_not_well_formed_is_a_finding_and_an_open_one_is_counted() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "- Stories: S-1.",
        "- [NEEDS CLARIFICATION: who approves?]\n- [NEEDS CLARIFICATION: who pays?; Q-1]",
    );
    assert_eq!(found(&store), ["specs/orders/spec.md:7 SPEC120"]);
    let mut source = store.clone();
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    assert_eq!(
        report
            .open_markers()
            .iter()
            .find(|(path, _)| path == "specs/orders/spec.md"),
        Some(&("specs/orders/spec.md".to_owned(), 1))
    );
}

#[test]
fn spec121_an_open_marker_in_the_change_folder_is_a_finding_only_at_the_spec_gate_or_later() {
    let store = clean().replace(
        "specs/changes/refunds/deltas.md",
        "Scenario: Approve a refund",
        "[NEEDS CLARIFICATION: how much?; Q-2]\nScenario: Approve a refund",
    );
    let at = |gate| LintOptions {
        scope: Some(Scope {
            change: change("refunds"),
            gate,
        }),
        scenarios: false,
    };
    assert_eq!(run(&store, &at(None)), Vec::<String>::new());
    assert_eq!(run(&store, &at(Some(Gate::Sources))), Vec::<String>::new());
    assert_eq!(
        run(&store, &at(Some(Gate::Spec))),
        ["specs/changes/refunds/deltas.md:8 SPEC121"]
    );
    assert_eq!(
        run(&store, &at(Some(Gate::Design))),
        ["specs/changes/refunds/deltas.md:8 SPEC121"]
    );
    assert_eq!(
        run(&store, &at(Some(Gate::Verify))),
        ["specs/changes/refunds/deltas.md:8 SPEC121"]
    );
    // The rules of a gate apply at every later gate: the findings at a gate are a subset of the
    // findings at each later gate (spec §9.6 "Gates").
    for (earlier, later) in Gate::ALL
        .iter()
        .flat_map(|earlier| Gate::ALL.iter().map(move |later| (earlier, later)))
        .filter(|(earlier, later)| earlier < later)
    {
        let before = run(&store, &at(Some(*earlier)));
        let after = run(&store, &at(Some(*later)));
        assert!(
            before.iter().all(|finding| after.contains(finding)),
            "{earlier:?} then {later:?}"
        );
    }
}

// ---- SPEC130 to SPEC135 ----

#[test]
fn spec130_a_deltas_file_outside_the_grammar_is_a_finding() {
    let cases = [
        ("# refunds deltas", "# other deltas"),
        ("## ADDED\n", "## ADDED\n\n## ADDED\n"),
        ("## ADDED\n", "## CHANGED\n"),
        ("## ADDED\n", "## ADDED\nSome text.\n"),
        ("# refunds deltas\n", "# refunds deltas\nIntro text.\n"),
    ];
    for (from, to) in cases {
        let store = without_design().replace("specs/changes/refunds/deltas.md", from, to);
        assert!(
            found(&store)
                .iter()
                .any(|finding| finding.ends_with("SPEC130")),
            "{to:?}"
        );
    }
    let empty = without_design().put(
        "specs/changes/refunds/deltas.md",
        "# refunds deltas\n\n## ADDED\n",
    );
    assert_eq!(found(&empty), ["specs/changes/refunds/deltas.md SPEC130"]);
}

#[test]
fn spec130_sections_come_in_the_order_added_modified_removed() {
    let wrong_order = format!(
        "{DELTAS}\n## REMOVED\n### REQ-ORD-001 Order total\nBased on: 0123456789abcdef0123456789abcdef01234567\nReason: sold out\n\n## MODIFIED\n### REQ-ORD-001 Order total\nBased on: 0123456789abcdef0123456789abcdef01234567\nWhen the customer pays, the system shall send a receipt.\nWas: wording\n"
    );
    let store = clean().put("specs/changes/refunds/deltas.md", &wrong_order);
    assert!(found(&store).contains(&"specs/changes/refunds/deltas.md:18 SPEC130".to_owned()));
}

const BASED_ON: &str = "0123456789abcdef0123456789abcdef01234567";

fn modified(extra: &str) -> String {
    format!(
        "# refunds deltas\n\n## MODIFIED\n\n### REQ-ORD-001 Order total\nBased on: {BASED_ON}\nWhen the customer pays, the system shall send a receipt and an invoice.\n\nScenario: Pay an order\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n{extra}"
    )
}

#[test]
fn a_modified_block_with_based_on_and_was_is_clean() {
    let store = without_design().put(
        "specs/changes/refunds/deltas.md",
        &modified("\nWas: the receipt has an invoice now\n"),
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn spec131_a_modified_or_removed_id_that_the_living_spec_lacks_is_a_finding() {
    let store = without_design().put(
        "specs/changes/refunds/deltas.md",
        &modified("\nWas: x\n").replace("REQ-ORD-001", "REQ-ORD-019"),
    );
    assert_eq!(found(&store), ["specs/changes/refunds/deltas.md:5 SPEC131"]);
    let removed = "# refunds deltas\n\n## REMOVED\n### REQ-ORD-019 Gone\nBased on: 0123456789abcdef0123456789abcdef01234567\nReason: sold out\n";
    let store = without_design().put("specs/changes/refunds/deltas.md", removed);
    assert_eq!(found(&store), ["specs/changes/refunds/deltas.md:4 SPEC131"]);
}

#[test]
fn spec132_based_on_needs_a_full_lower_case_commit_id_as_the_first_line() {
    for bad in [
        "Based on: abc123",
        "Based on: 0123456789ABCDEF0123456789ABCDEF01234567",
        "Based on:",
        "Based on 0123456789abcdef0123456789abcdef01234567",
    ] {
        let store = without_design().put(
            "specs/changes/refunds/deltas.md",
            &modified("\nWas: x\n").replace(&format!("Based on: {BASED_ON}"), bad),
        );
        assert!(
            found(&store).contains(&"specs/changes/refunds/deltas.md:6 SPEC132".to_owned()),
            "{bad}"
        );
    }
    let sha256 = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    let store = without_design().put(
        "specs/changes/refunds/deltas.md",
        &modified("\nWas: x\n").replace(BASED_ON, sha256),
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn spec133_a_modified_block_needs_was_and_a_removed_block_needs_reason_with_text() {
    let store = without_design().put("specs/changes/refunds/deltas.md", &modified(""));
    assert_eq!(found(&store), ["specs/changes/refunds/deltas.md:5 SPEC133"]);
    let empty = without_design().put("specs/changes/refunds/deltas.md", &modified("\nWas:\n"));
    assert_eq!(
        found(&empty),
        ["specs/changes/refunds/deltas.md:14 SPEC133"]
    );
    let removed = "# refunds deltas\n\n## REMOVED\n### REQ-ORD-001 Order total\nBased on: 0123456789abcdef0123456789abcdef01234567\n";
    let store = without_design().put("specs/changes/refunds/deltas.md", removed);
    let printed = {
        let mut source = store.clone();
        lint(&mut source, &LintOptions::default())
            .expect("readable")
            .findings()
            .first()
            .expect("one")
            .clone()
            .into_diagnostic()
            .to_string()
    };
    assert_eq!(
        printed,
        "error [spec] specs/changes/refunds/deltas.md:4: SPEC133 REQ-ORD-001 is removed without a reason"
    );
}

#[test]
fn spec134_an_id_that_appears_twice_in_one_change_is_a_finding_at_the_later_heading() {
    let twice = format!(
        "{DELTAS}\n### REQ-ORD-002 Refund again\nWhen a refund is approved, the system shall refund the order total.\n\nScenario: Again\n  Given a\n  When b\n  Then c\n"
    );
    let store = clean().put("specs/changes/refunds/deltas.md", &twice);
    assert_eq!(
        found(&store),
        ["specs/changes/refunds/deltas.md:13 SPEC134"]
    );
}

#[test]
fn spec135_a_change_needs_deltas_and_a_proposal_with_its_heading_and_a_board_line() {
    let no_deltas = clean().without("specs/changes/refunds/deltas.md");
    assert_eq!(found(&no_deltas), ["specs/changes/refunds/ SPEC135"]);
    let no_board = clean().put(
        "specs/changes/refunds/proposal.md",
        "# refunds Refunds\n\n## Why\nx\n",
    );
    assert_eq!(
        found(&no_board),
        ["specs/changes/refunds/proposal.md SPEC135"]
    );
    let bad_board = clean().put(
        "specs/changes/refunds/proposal.md",
        "# refunds Refunds\nBoard: the parent task. Contexts: ORD.\n",
    );
    assert_eq!(
        found(&bad_board),
        ["specs/changes/refunds/proposal.md:2 SPEC135"]
    );
    let no_heading = clean().put(
        "specs/changes/refunds/proposal.md",
        "# other Refunds\nBoard: TASK-1.\n",
    );
    assert_eq!(
        found(&no_heading),
        ["specs/changes/refunds/proposal.md:1 SPEC135"]
    );
    let no_title = clean().put(
        "specs/changes/refunds/proposal.md",
        "# refunds\nBoard: TASK-1.\n",
    );
    assert_eq!(
        found(&no_title),
        ["specs/changes/refunds/proposal.md:1 SPEC135"]
    );
    let fast_lane = clean().without("specs/changes/refunds/proposal.md");
    assert_eq!(found(&fast_lane), Vec::<String>::new());
}

// ---- SPEC140 to SPEC147 ----

const SCREEN_PATH: &str = "specs/orders/screens/order-detail.md";
const SOURCE_PATH: &str = "specs/orders/sources/S-4.md";

#[test]
fn spec140_the_front_matter_of_an_intake_file_needs_its_keys_and_values() {
    let cases = [
        ("kind: design", "kind: sketch"),
        ("screen: order-detail\n", ""),
        ("purpose: See an order", "purpose:"),
        ("requirements: [REQ-ORD-001]", "requirements: REQ-ORD-001"),
        ("requirements: [REQ-ORD-001]\n", ""),
        ("source: S-4", "source: 4"),
    ];
    for (from, to) in cases {
        let store = clean().replace(SCREEN_PATH, from, to);
        assert!(
            found(&store)
                .iter()
                .any(|finding| finding.starts_with(SCREEN_PATH) && finding.ends_with("SPEC140")),
            "{to:?}"
        );
    }
    let no_block = clean().put(SCREEN_PATH, SCREEN.split_once("---\n\n").expect("block").1);
    assert!(found(&no_block).contains(&format!("{SCREEN_PATH}:1 SPEC140")));
    let wrong_id = clean().replace(SOURCE_PATH, "source: S-4", "source: S-5");
    assert_eq!(found(&wrong_id), [format!("{SOURCE_PATH}:2 SPEC140")]);
    let wrong_kind = clean().replace(SOURCE_PATH, "kind: document", "kind: design");
    assert_eq!(found(&wrong_kind), [format!("{SOURCE_PATH}:3 SPEC140")]);
}

#[test]
fn spec140_prints_the_example_message_for_a_kind_outside_its_values() {
    let store = clean().replace(SCREEN_PATH, "kind: design", "kind: sketch");
    let mut source = store.clone();
    let printed = lint(&mut source, &LintOptions::default())
        .expect("readable")
        .findings()
        .first()
        .expect("one")
        .clone()
        .into_diagnostic()
        .to_string();
    assert_eq!(
        printed,
        format!("error [spec] {SCREEN_PATH}:3: SPEC140 kind is not design or product")
    );
}

#[test]
fn spec141_an_intake_table_needs_its_section_its_header_and_the_cells_of_its_header() {
    let no_section = clean().replace(SCREEN_PATH, "## Text keys", "## Keys");
    assert_eq!(found(&no_section), [format!("{SCREEN_PATH} SPEC141")]);
    let header = clean().replace(
        SCREEN_PATH,
        "| Action | Result | Requirement |",
        "| Action | Outcome | Requirement |",
    );
    assert_eq!(found(&header), [format!("{SCREEN_PATH}:21 SPEC141")]);
    let cells = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | REQ-ORD-001 |",
    );
    assert_eq!(found(&cells), [format!("{SCREEN_PATH}:23 SPEC141")]);
    let no_table = clean().replace(SOURCE_PATH, "| Term | Meaning as the source uses it | Cited at |\n| --- | --- | --- |\n| order | a purchase | §1 |\n", "none\n");
    assert_eq!(found(&no_table), [format!("{SOURCE_PATH}:19 SPEC141")]);
}

#[test]
fn spec142_an_item_without_its_source_is_a_finding() {
    let source = clean().replace(SCREEN_PATH, "computed by API", "somewhere");
    assert_eq!(found(&source), [format!("{SCREEN_PATH}:12 SPEC142")]);
    let cited = clean().replace(
        SOURCE_PATH,
        "| C1 | refunds need approval | §4.2 |",
        "| C1 | refunds need approval |  |",
    );
    assert_eq!(found(&cited), [format!("{SOURCE_PATH}:12 SPEC142")]);
    let term = clean().replace(
        SOURCE_PATH,
        "| order | a purchase | §1 |",
        "| order | a purchase |  |",
    );
    assert_eq!(found(&term), [format!("{SOURCE_PATH}:22 SPEC142")]);
}

#[test]
fn spec143_a_requirement_cell_is_one_id_needs_requirement_or_one_marker() {
    let bad = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | later |",
    );
    assert_eq!(found(&bad), [format!("{SCREEN_PATH}:23 SPEC143")]);
    let two = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | REQ-ORD-001, REQ-ORD-002 |",
    );
    assert_eq!(found(&two), [format!("{SCREEN_PATH}:23 SPEC110")]);
    let needs = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | needs requirement |",
    );
    assert_eq!(found(&needs), Vec::<String>::new());
}

#[test]
fn spec144_an_id_that_no_living_spec_and_no_open_change_defines_is_a_finding() {
    let screen = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | REQ-ORD-031 |",
    );
    assert_eq!(found(&screen), [format!("{SCREEN_PATH}:23 SPEC144")]);
    let front = clean().replace(
        SCREEN_PATH,
        "requirements: [REQ-ORD-001]",
        "requirements: [REQ-ORD-001, REQ-ORD-031]",
    );
    assert_eq!(found(&front), [format!("{SCREEN_PATH}:6 SPEC144")]);
    let in_change = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | REQ-ORD-002 |",
    );
    assert_eq!(found(&in_change), Vec::<String>::new());
    let hidden = clean().replace(
        "specs/scenarios/orders/refund-limit.md",
        "REQ-ORD-002",
        "REQ-ORD-031",
    );
    assert_eq!(
        with_scenarios(&hidden),
        ["specs/scenarios/orders/refund-limit.md:2 SPEC144"]
    );
}

#[test]
fn spec145_a_status_is_proposed_asked_assumed_or_decided_with_who_and_where() {
    for (status, bad) in [
        ("proposed", false),
        ("asked", false),
        ("assumed", false),
        ("decided (owner, §4.2)", false),
        ("decided", true),
        ("decided ()", true),
        ("decided owner", true),
        ("settled", true),
        ("", true),
    ] {
        let store = clean().replace(SOURCE_PATH, "decided (owner, §4.2)", status);
        assert_eq!(
            found(&store)
                .iter()
                .any(|finding| finding.ends_with("SPEC145")),
            bad,
            "{status:?}"
        );
    }
}

#[test]
fn spec146_needs_requirement_left_in_a_touched_context_is_a_finding_at_the_spec_gate() {
    let store = clean().replace(
        SCREEN_PATH,
        "| Pay | opens payment | REQ-ORD-001 |",
        "| Pay | opens payment | needs requirement |",
    );
    let gated = |gate| LintOptions {
        scope: Some(Scope {
            change: change("refunds"),
            gate,
        }),
        scenarios: false,
    };
    assert_eq!(run(&store, &gated(None)), Vec::<String>::new());
    assert_eq!(
        run(&store, &gated(Some(Gate::Spec))),
        [format!("{SCREEN_PATH}:23 SPEC146")]
    );
    assert_eq!(
        run(&store, &gated(Some(Gate::Design))),
        [format!("{SCREEN_PATH}:23 SPEC146")]
    );
    assert_eq!(
        run(&store, &gated(Some(Gate::Sources))),
        Vec::<String>::new()
    );
    let untouched = without_design()
        .replace(
            SCREEN_PATH,
            "| Pay | opens payment | REQ-ORD-001 |",
            "| Pay | opens payment | needs requirement |",
        )
        .replace(
            "specs/changes/refunds/deltas.md",
            "REQ-ORD-002",
            "REQ-PAY-002",
        );
    assert_eq!(
        run(&untouched, &gated(Some(Gate::Spec))),
        Vec::<String>::new()
    );
}

#[test]
fn spec147_a_state_image_must_be_named_for_its_screen_and_be_a_file_in_png() {
    let missing = clean().without("specs/orders/screens/png/order-detail--empty.png");
    assert_eq!(found(&missing), [format!("{SCREEN_PATH}:17 SPEC147")]);
    let other_screen = clean().replace(
        SCREEN_PATH,
        "order-detail--empty.png",
        "order-list--empty.png",
    );
    assert_eq!(found(&other_screen), [format!("{SCREEN_PATH}:17 SPEC147")]);
    let printed = {
        let mut source = missing.clone();
        lint(&mut source, &LintOptions::default())
            .expect("readable")
            .findings()
            .first()
            .expect("one")
            .clone()
            .into_diagnostic()
            .to_string()
    };
    assert_eq!(
        printed,
        format!(
            "error [spec] {SCREEN_PATH}:17: SPEC147 order-detail--empty.png is not in screens/png/"
        )
    );
}

// ---- SPEC150, SPEC151 ----

#[test]
fn spec150_a_relative_link_must_name_a_file_or_folder_inside_the_repository() {
    let broken = clean().replace(
        "specs/orders/spec.md",
        "- Stories: S-1.",
        "- See [the payments spec](../payments/missing.md) and [outside](../../../x.md).",
    );
    assert_eq!(found(&broken), ["specs/orders/spec.md:7 SPEC150"]);
    let good = clean().replace("specs/orders/spec.md", "- Stories: S-1.", "- See [payments](../payments/spec.md#top), [folder](screens/), [web](https://example.test/x), [anchor](#top).");
    assert_eq!(found(&good), Vec::<String>::new());
}

#[test]
fn spec150_a_link_through_a_link_or_to_a_link_does_not_resolve() {
    let store = clean().node("specs/orders/alias.md", Node::Link).replace(
        "specs/orders/spec.md",
        "- Stories: S-1.",
        "- [alias](alias.md)",
    );
    assert!(found(&store).contains(&"specs/orders/spec.md:7 SPEC150".to_owned()));
}

#[test]
fn spec150_a_link_in_fenced_code_is_not_checked() {
    let store = clean().replace(
        "specs/orders/spec.md",
        "- Stories: S-1.",
        "```\n[x](missing.md)\n```",
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn spec151_a_link_into_the_hidden_scenarios_from_outside_them_is_a_finding_without_the_flag_too() {
    let store = clean().replace(
        "specs/changes/refunds/proposal.md",
        "## Why",
        "See [the scenario](../../scenarios/orders/refund-limit.md).\n## Why",
    );
    assert_eq!(
        found(&store),
        ["specs/changes/refunds/proposal.md:4 SPEC151"]
    );
    assert_eq!(
        with_scenarios(&store),
        ["specs/changes/refunds/proposal.md:4 SPEC151"]
    );
}

#[test]
fn spec151_a_link_that_spells_the_hidden_folder_in_other_case_is_the_same_finding_not_a_missing_file()
 {
    // On a file system that ignores case ../../Scenarios/ is the folder; the run must not show
    // by SPEC150 versus nothing whether a scenario of that name exists.
    for spelled in [
        "../../Scenarios/orders/refund-limit.md",
        "../../Scenarios/orders/none.md",
    ] {
        let store = clean().replace(
            "specs/changes/refunds/proposal.md",
            "## Why",
            &format!("See [the scenario]({spelled}).\n## Why"),
        );
        assert_eq!(
            found(&store),
            ["specs/changes/refunds/proposal.md:4 SPEC151"],
            "{spelled}"
        );
    }
}

// ---- SPEC160 and the hidden folder ----

#[test]
fn spec160_a_hidden_scenario_needs_its_heading_covers_runs_against_and_three_sections() {
    for (from, to) in [
        ("# refund-limit", "# other"),
        ("Covers: REQ-ORD-001, REQ-ORD-002\n", ""),
        ("Covers: REQ-ORD-001, REQ-ORD-002", "Covers:"),
        ("Runs against: staging\n", ""),
        ("## Judge", "## Verdict"),
        ("## Steps", "## Steps (old)"),
    ] {
        let store = clean().replace("specs/scenarios/orders/refund-limit.md", from, to);
        assert!(
            with_scenarios(&store)
                .iter()
                .any(|finding| finding.ends_with("SPEC160")),
            "{to:?}"
        );
    }
    let printed = {
        let mut source = clean().replace(
            "specs/scenarios/orders/refund-limit.md",
            "## Judge",
            "## Verdict",
        );
        lint(
            &mut source,
            &LintOptions {
                scenarios: true,
                ..LintOptions::default()
            },
        )
        .expect("readable")
        .findings()
        .first()
        .expect("one")
        .clone()
        .into_diagnostic()
        .to_string()
    };
    assert_eq!(
        printed,
        "error [spec] specs/scenarios/orders/refund-limit.md: SPEC160 no Judge section"
    );
}

#[test]
fn without_scenarios_the_hidden_folder_is_neither_listed_nor_read_nor_printed() {
    let broken = clean()
        .put(
            "specs/scenarios/orders/refund-limit.md",
            "nothing valid, [NEEDS CLARIFICATION: x]",
        )
        .put("specs/scenarios/orders/notes.txt", "x")
        .node("specs/scenarios/orders/big.md", Node::TooLarge);
    let mut source = broken.clone();
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    assert_eq!(report.findings(), &[]);
    assert_eq!(report.files_read(), 9);
    assert_ne!(with_scenarios(&broken), Vec::<String>::new());
}

// ---- SPEC901 to SPEC904 ----

#[test]
fn spec901_a_link_in_the_store_is_a_finding_and_is_not_followed() {
    let store = clean().node("specs/orders/spec.md", Node::Link);
    assert_eq!(found(&store), ["specs/orders/spec.md SPEC901"]);
    let folder = clean().node("specs/changes", Node::Link);
    assert!(found(&folder).contains(&"specs/changes SPEC901".to_owned()));
}

#[test]
fn spec902_a_file_over_one_mebibyte_is_a_finding_and_is_not_read() {
    let store = clean().node("specs/orders/spec.md", Node::TooLarge);
    assert_eq!(found(&store), ["specs/orders/spec.md SPEC902"]);
}

#[test]
fn spec903_a_file_that_is_not_utf8_is_a_finding_and_is_not_read() {
    let store = clean().node("specs/orders/sources/S-4.md", Node::NotUtf8);
    assert_eq!(found(&store), ["specs/orders/sources/S-4.md SPEC903"]);
}

#[test]
fn a_file_that_was_not_read_leaves_the_rules_that_need_it_undecided() {
    let store = clean()
        .node("specs/orders/spec.md", Node::TooLarge)
        .replace(
            SCREEN_PATH,
            "| Pay | opens payment | REQ-ORD-001 |",
            "| Pay | opens payment | REQ-ORD-031 |",
        );
    assert_eq!(found(&store), ["specs/orders/spec.md SPEC902"]);
    let readme = clean().node("specs/README.md", Node::TooLarge);
    assert_eq!(found(&readme), ["specs/README.md SPEC902"]);
}

/// A store that records every folder it lists and every file it reads.
struct Recording {
    store: Memory,
    listed: Vec<String>,
    read: Vec<String>,
    looked: Vec<String>,
}

impl SpecSource for Recording {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        self.listed.push(folder.as_str().to_owned());
        self.store.list(folder, limit)
    }
    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        self.read.push(file.as_str().to_owned());
        self.store.read(file)
    }
    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        self.looked.push(path.as_str().to_owned());
        self.store.look(path)
    }
}

#[test]
fn spec904_a_store_of_more_than_ten_thousand_entries_stops_the_reading_and_names_specs() {
    let many = (0..10_001).fold(
        clean().put(
            "specs/changes/refunds/deltas.md",
            "# refunds deltas\n\n## MODIFIED\n\n### REQ-PAY-001 Card charge\nBased on: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n\nWhen the customer pays, the system shall charge the card.\n\nWas: x\n\nScenario: Charge a card (REQ-PAY-001)\n  Given a valid card\n  When the customer pays\n  Then the card is charged\n",
        ),
        |store, at| {
            store.node(
                &format!("specs/orders/screens/png/a--{at:05}.png"),
                Node::File(String::new()),
            )
        },
    );
    let mut source = Recording {
        store: many,
        listed: Vec::new(),
        read: Vec::new(),
        looked: Vec::new(),
    };
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    let shown: Vec<String> = report
        .findings()
        .iter()
        .map(|finding| format!("{} {}", finding.path(), finding.rule().as_str()))
        .collect();
    // Only the stop is a finding: what was not reached is undecided, never absent or empty.
    assert_eq!(shown, ["specs/ SPEC904"]);
    // Nothing after the stop is listed or read: the folders after `orders` in the walk's order.
    let after = |path: &String| {
        ["specs/payments", "specs/scenarios"]
            .iter()
            .any(|late| path.starts_with(late))
            || path == "specs/orders/spec.md"
            || path.starts_with("specs/orders/sources")
    };
    assert!(
        !source.listed.iter().chain(&source.read).any(after),
        "{:?} {:?}",
        source.listed,
        source.read
    );
}

#[test]
fn the_entry_limit_counts_every_listed_entry_and_stops_at_exactly_the_limit() {
    let at_limit = (0..9_982).fold(clean(), |store, at| {
        store.node(
            &format!("specs/orders/screens/png/a--{at:05}.png"),
            Node::File(String::new()),
        )
    });
    assert!(!found(&at_limit).contains(&"specs/ SPEC904".to_owned()));
    let past = (0..9_983).fold(clean(), |store, at| {
        store.node(
            &format!("specs/orders/screens/png/a--{at:05}.png"),
            Node::File(String::new()),
        )
    });
    assert!(found(&past).contains(&"specs/ SPEC904".to_owned()));
}

// ---- --change, --gate, findings ----

#[test]
fn change_limits_the_run_to_one_open_change_and_an_unknown_change_is_an_error() {
    let store = clean()
        .replace("specs/orders/spec.md", "send a receipt", "send a receipt quickly")
        .replace("specs/changes/refunds/deltas.md", "Scenario: Approve a refund\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n", "");
    let all = found(&store);
    assert_eq!(
        all,
        [
            "specs/changes/refunds/deltas.md:5 SPEC116",
            "specs/orders/spec.md:6 SPEC115"
        ]
    );
    let scoped = run(
        &store,
        &LintOptions {
            scope: Some(Scope {
                change: change("refunds"),
                gate: None,
            }),
            ..LintOptions::default()
        },
    );
    assert_eq!(scoped, ["specs/changes/refunds/deltas.md:5 SPEC116"]);
    let mut source = store.clone();
    let error = lint(
        &mut source,
        &LintOptions {
            scope: Some(Scope {
                change: change("missing"),
                gate: None,
            }),
            ..LintOptions::default()
        },
    )
    .expect_err("no such change");
    assert_eq!(
        error,
        LintError::NoSuchChange(KebabName::try_from("missing").expect("name"))
    );
}

#[test]
fn findings_are_sorted_by_path_then_line_numerically_then_rule_and_each_path_line_rule_appears_once()
 {
    let orders = "# Orders capability spec\n\n## Requirements\n\n### REQ-ORD-001 A\nThe system should be fast.\n\nScenario: A (REQ-ORD-001)\n  Given a\n  When b\n  Then c\n\n### REQ-ORD-002 B\nThe system should be fast.\n";
    let store = clean()
        .put("specs/orders/spec.md", orders)
        .put("specs/zeta.txt", "x")
        .put("specs/README.md", &README.replace("| payments | PAY | payments/spec.md | domain-expert |", "| payments | PAY | payments/spec.md | domain-expert |\n| orders | ZZZ | orders/spec.md | domain-expert |"));
    let mut source = store.clone();
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    let keys: Vec<(String, Option<u32>, &str)> = report
        .findings()
        .iter()
        .map(|finding| {
            (
                finding.path().to_owned(),
                finding.line().map(std::num::NonZeroU32::get),
                finding.rule().as_str(),
            )
        })
        .collect();
    let mut sorted = keys.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(
        keys, sorted,
        "by path bytes, then line as a number (none first), then rule, once each"
    );
    // Line 6 comes before line 13 and 14, though "13" and "14" sort before "6" as text.
    let lines: Vec<u32> = keys
        .iter()
        .filter(|(path, _, _)| path == "specs/orders/spec.md")
        .filter_map(|(_, line, _)| *line)
        .collect();
    assert_eq!(lines, [6, 6, 13, 14, 14]);
    assert_eq!(found(&store), found(&store));
}

#[test]
fn an_unreadable_store_is_an_error_not_a_finding() {
    let error = lint(&mut Failing, &LintOptions::default()).expect_err("cannot read");
    assert!(matches!(error, LintError::Unreadable(_)));
}

#[test]
fn a_finding_prints_only_ids_paths_and_lines_never_the_text_of_a_file() {
    let secret = "SECRET-WORDS-FROM-THE-SOURCE";
    let store = clean()
        .replace("specs/orders/spec.md", "The system shall", "x")
        .replace(
            "specs/orders/spec.md",
            "send a receipt.",
            &format!("send a receipt, {secret}, quickly. [NEEDS CLARIFICATION: {secret}]"),
        );
    let mut source = store;
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    assert_ne!(report.findings(), &[]);
    for finding in report.findings() {
        assert!(
            !finding
                .clone()
                .into_diagnostic()
                .to_string()
                .contains(secret)
        );
    }
}

/// Runs `found` and fails when it takes longer than `seconds`: a crafted file must not make the
/// run slow (spec §9.6 "Untrusted content").
#[expect(
    clippy::disallowed_methods,
    reason = "a test of a time bound reads the clock; the rules themselves never do"
)]
fn found_within(store: &Memory, seconds: u64) -> Vec<String> {
    let start = std::time::Instant::now();
    let all = found(store);
    assert!(
        start.elapsed() < std::time::Duration::from_secs(seconds),
        "the run took {:?}",
        start.elapsed()
    );
    all
}

#[test]
fn many_scenario_lines_without_a_blank_line_are_read_in_linear_time_and_each_is_checked() {
    let many = "Scenario: x\n".repeat(100_000);
    let store = clean().replace(
        "specs/orders/spec.md",
        "Scenario: Pay an order           (REQ-ORD-001)",
        &many,
    );
    let all = found_within(&store, 20);
    assert!(
        all.iter().any(|finding| finding.ends_with("SPEC117")),
        "{}",
        all.len()
    );
}

fn deltas_of(blocks: impl Iterator<Item = String>, section: &str) -> String {
    blocks.fold(
        format!("# change deltas\n\n## {section}\n\n"),
        |text, block| text + &block,
    )
}

fn added_block(number: u32) -> String {
    format!(
        "### REQ-ORD-{number} Item {number}\nWhen a refund is approved, the system shall refund the order total.\n\nScenario: Item {number} (REQ-ORD-{number})\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n\n"
    )
}

#[test]
fn many_open_changes_that_add_ids_are_compared_in_time_that_does_not_grow_with_their_square() {
    let store = (0..3_000_u32).fold(clean(), |store, change| {
        let first = 1_001_u32.saturating_add(change.saturating_mul(3));
        store.put(
            &format!("specs/changes/c{change}/deltas.md"),
            &deltas_of((first..first.saturating_add(3)).map(added_block), "ADDED"),
        )
    });
    let all = found_within(&store, 8);
    assert!(
        !all.iter().any(|finding| finding.ends_with("SPEC112")),
        "{}",
        all.len()
    );
}

#[test]
fn many_modified_blocks_are_looked_up_in_the_living_spec_in_time_that_does_not_grow_with_their_square()
 {
    let living = (1_001_u32..13_001).map(added_block).collect::<String>();
    let modified = (1_001_u32..13_001).map(|n| {
        format!("### REQ-ORD-{n} Item {n}\nBased on: {}\n\nWhen a refund is approved, the system shall refund the order total.\n\nWas: x\n\nScenario: Item {n} (REQ-ORD-{n})\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n\n", "a".repeat(40))
    });
    let store = clean()
        .put(
            "specs/orders/spec.md",
            &format!("# Orders\n\n## Requirements\n\n{living}"),
        )
        .put(
            "specs/changes/refunds/deltas.md",
            &deltas_of(modified, "MODIFIED"),
        );
    let all = found_within(&store, 8);
    assert!(
        !all.iter().any(|finding| finding.ends_with("SPEC131")),
        "{}",
        all.len()
    );
}

#[test]
fn a_readme_with_many_rows_is_read_in_time_that_does_not_grow_with_its_square() {
    let letters = |mut n: u32| -> String {
        (0..4)
            .map(|_| {
                let c = char::from(b'A' + u8::try_from(n % 26).unwrap_or(0));
                n /= 26;
                c
            })
            .collect()
    };
    let rows: String = (0..20_000_u32)
        .map(|n| format!("| c{n} | {} | c{n}/spec.md | domain-expert |\n", letters(n)))
        .collect::<Vec<String>>()
        .concat();
    let readme = format!(
        "# Specs\n\n| Context | Prefix | Spec | Owner role |\n| --- | --- | --- | --- |\n{rows}"
    );
    let store = clean().put("specs/README.md", &readme);
    let all = found_within(&store, 8);
    assert!(
        all.iter().any(|finding| finding.ends_with("SPEC101")),
        "{}",
        all.len()
    );
}

#[test]
fn a_line_of_a_million_link_openers_is_read_in_linear_time() {
    // Each of these made the old reader search the rest of the line again: no `>`, no `)`, no
    // white space after the openers.
    let angle = "[a](<".repeat(200_000);
    let plain = format!("[a]{}", "(".repeat(500_000));
    let openers = "[](".repeat(300_000);
    for line in [angle, plain, openers] {
        let store = clean().put(
            "specs/orders/spec.md",
            &format!("# Orders\n\n## Requirements\n\n### REQ-ORD-001 Order total\nWhen the customer pays, the system shall send a receipt.\n\n{line}\n"),
        );
        found_within(&store, 8);
    }
}

#[test]
fn a_sentence_with_a_million_clause_delimiters_and_a_line_of_marker_openers_are_read_in_linear_time()
 {
    let clauses = ", when x".repeat(120_000);
    let sentence = format!("While a{clauses}, the system shall do it.");
    let openers = "[NEEDS CLARIFICATION: a ".repeat(40_000);
    for body in [
        format!("{sentence}\n"),
        format!("When the customer pays, the system shall send a receipt.\n\n{openers}\n"),
        format!("When the customer pays, the system shall send a receipt.\n\n{openers}]\n"),
        format!(
            "When the customer pays, the system shall send a receipt.\n\n{}\n",
            "[NEEDS CLARIFICATION: ".to_owned() + &" ".repeat(900_000) + "; Q-1"
        ),
    ] {
        let store = clean().put(
            "specs/orders/spec.md",
            &format!("# Orders\n\n## Requirements\n\n### REQ-ORD-001 Order total\n{body}"),
        );
        found_within(&store, 8);
    }
}

#[test]
fn spec102_a_hidden_scenario_folder_is_named_for_a_context_so_the_reserved_names_are_refused() {
    for reserved in ["changes", "archive", "scenarios"] {
        let store = clean().put(&format!("specs/scenarios/{reserved}/x.md"), HIDDEN);
        assert_eq!(
            with_scenarios(&store),
            [format!("specs/scenarios/{reserved}/ SPEC102")],
            "{reserved}"
        );
    }
}

fn in_change_x_gate_spec(store: &Memory) -> Vec<String> {
    run(
        store,
        &LintOptions {
            scope: Some(Scope {
                change: change("refunds"),
                gate: Some(Gate::Spec),
            }),
            ..LintOptions::default()
        },
    )
}

#[test]
fn a_change_run_fails_on_a_file_a_rule_of_the_change_needs_and_cannot_read() {
    // The living spec the change's rules compare with is a link, too large, or not UTF-8: the
    // rules that need it are undecided, so its own finding must fail the run.
    for (node, rule) in [
        (Node::Link, "SPEC901"),
        (Node::TooLarge, "SPEC902"),
        (Node::NotUtf8, "SPEC903"),
    ] {
        let store = clean().node("specs/orders/spec.md", node);
        assert_eq!(
            in_change_x_gate_spec(&store),
            [format!("specs/orders/spec.md {rule}")],
            "{rule}"
        );
    }
    // A stray entry in a context folder is kept too. Of another open change only its deltas.md is
    // needed (SPEC112 compares the ids of every open change), so its proposal is not.
    let store = clean()
        .put("specs/orders/notes.md", "x")
        .node("specs/changes/other/deltas.md", Node::Link)
        .node("specs/changes/other/proposal.md", Node::Link);
    assert_eq!(
        in_change_x_gate_spec(&store),
        [
            "specs/changes/other/deltas.md SPEC901",
            "specs/orders/notes.md SPEC102"
        ]
    );
}

#[test]
fn a_living_spec_without_a_requirements_heading_has_no_requirements_and_no_finding_of_its_own() {
    let store = clean().put(
        "specs/orders/spec.md",
        "# Orders capability spec\n\nNo requirements yet.\n",
    );
    // The ids the intake files and the change name are then defined nowhere (SPEC144); the spec
    // itself is not a finding.
    let all = found(&store);
    assert!(
        all.iter()
            .all(|finding| !finding.starts_with("specs/orders/spec.md")),
        "{all:?}"
    );
    assert!(
        all.iter().any(|finding| finding.ends_with("SPEC144")),
        "{all:?}"
    );
}

#[test]
fn spec150_a_link_into_dot_git_is_a_broken_link() {
    let store = clean().replace(
        "specs/changes/refunds/proposal.md",
        "## Why",
        "See [config](../../../.git/config).\n## Why",
    );
    assert_eq!(
        found(&store),
        ["specs/changes/refunds/proposal.md:4 SPEC150"]
    );
}

fn long_link_line(opener: &str, closer: &str, repeats: usize) -> Memory {
    let line = format!("[{}{closer}", opener.repeat(repeats));
    clean().put(
        "specs/payments/spec.md",
        &format!("# Payments\n\n## Requirements\n\n### REQ-PAY-001 Card charge\nWhen the customer pays, the system shall charge the card.\n\nScenario: Charge a card (REQ-PAY-001)\n  Given a valid card\n  When the customer pays\n  Then the card is charged\n\n{line}\n"),
    )
}

#[test]
fn spec150_links_that_overlap_are_one_link_and_a_target_over_4096_bytes_names_nothing() {
    // Each `](` used to start a target of its own, so the targets together were as long as the
    // square of the line. They are disjoint now, and a long one is SPEC150 without a lookup.
    for (opener, closer) in [("](a/", ")"), ("](<a/", ">)")] {
        let store = long_link_line(opener, closer, 200_000);
        let all = found_within(&store, 8);
        assert_eq!(all, ["specs/payments/spec.md:13 SPEC150"], "{opener}");
    }
    // Short overlapping targets are read once: `a/](a/` is the target, and nothing is looked up
    // inside it.
    let store = long_link_line("](a/", ")", 3);
    assert_eq!(found(&store), ["specs/payments/spec.md:13 SPEC150"]);
}

#[test]
fn spec150_a_link_after_another_is_still_a_link_of_its_own() {
    let store = clean().replace(
        "specs/changes/refunds/proposal.md",
        "## Why",
        "See [a](../../README.md) and [b](missing.md).\n## Why",
    );
    assert_eq!(
        found(&store),
        ["specs/changes/refunds/proposal.md:4 SPEC150"]
    );
}

#[test]
fn spec150_a_link_with_a_name_over_255_bytes_names_nothing_and_is_not_looked_up() {
    let long = "a".repeat(300);
    let store = clean().replace(
        "specs/changes/refunds/proposal.md",
        "## Why",
        &format!("See [x](../../{long}/b.md) and [y](missing.md).\n## Why"),
    );
    let mut source = Recording {
        store,
        listed: Vec::new(),
        read: Vec::new(),
        looked: Vec::new(),
    };
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    let keys: Vec<(String, Option<u32>, &str)> = report
        .findings()
        .iter()
        .map(|finding| {
            (
                finding.path().to_owned(),
                finding.line().map(std::num::NonZeroU32::get),
                finding.rule().as_str(),
            )
        })
        .collect();
    // Both links are SPEC150 on the one line, which is one finding, and the run went on.
    assert_eq!(
        keys,
        [(
            "specs/changes/refunds/proposal.md".to_owned(),
            Some(4),
            "SPEC150"
        )]
    );
    assert!(
        !source.looked.iter().any(|path| path.contains(&long)),
        "{:?}",
        source.looked
    );
}

#[test]
fn spec151_a_link_that_folds_to_the_hidden_folder_on_a_unicode_folding_file_system_is_the_same_finding()
 {
    for spelled in [
        "../../\u{17f}cenarios/orders/refund-limit.md",
        "../../\u{e9}/x.md",
    ] {
        let store = clean().replace(
            "specs/changes/refunds/proposal.md",
            "## Why",
            &format!("See [the scenario]({spelled}).\n## Why"),
        );
        assert_eq!(
            found(&store),
            ["specs/changes/refunds/proposal.md:4 SPEC151"],
            "{spelled}"
        );
    }
}

#[test]
fn one_finding_of_each_rule_is_made_for_a_line_however_many_links_and_markers_it_holds() {
    let broken = "[](a)".repeat(2_000);
    let markers = "[NEEDS CLARIFICATION: x]".repeat(2_000);
    let store = clean().replace(
        "specs/changes/refunds/proposal.md",
        "## Why",
        &format!("{broken} {markers}\n## Why"),
    );
    let mut source = store;
    let report = lint(&mut source, &LintOptions::default()).expect("readable");
    let keys: Vec<(&str, Option<u32>, &str)> = report
        .findings()
        .iter()
        .map(|finding| {
            (
                finding.path(),
                finding.line().map(std::num::NonZeroU32::get),
                finding.rule().as_str(),
            )
        })
        .collect();
    assert_eq!(
        keys,
        [
            ("specs/changes/refunds/proposal.md", Some(4), "SPEC120"),
            ("specs/changes/refunds/proposal.md", Some(4), "SPEC150"),
        ]
    );
}

/// The tests that time a run take this lock, so that two of them never run side by side and time one
/// another.
static ONE_TIMING_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Holds the lock of the timing tests until the guard is dropped.
fn one_timing_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_TIMING_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// The design files and their rules (spec §9.6 "Design", "Elements", "The living architecture").
mod archive;
mod archive_laws;
mod design;
mod design_laws;
