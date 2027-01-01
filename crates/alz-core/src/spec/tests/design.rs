//! Tests of the design rules of `alz spec lint`, from spec §9.6 "Deltas" (the Board line of the fast
//! lane), "Design", "Elements", "The living architecture", "Requirement ids", "Gates", "Read limits"
//! and the rule catalogue (decision-59; TASK-185.15). Each rule has a test built from the
//! catalogue's example.

use super::{ARCHITECTURE, Memory, Node, change, clean, found};
use crate::spec::{LintOptions, Scope, lint};
use crate::workflow::Gate;

pub(super) const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
pub(super) const DESIGN_PATH: &str = "specs/changes/refunds/design.md";
pub(super) const DELTAS_PATH: &str = "specs/changes/refunds/deltas.md";
pub(super) const PROPOSAL_PATH: &str = "specs/changes/refunds/proposal.md";
pub(super) const ARCH_PATH: &str = "specs/orders/architecture.md";

/// A fast-lane `deltas.md`: one added requirement and a Board line.
pub(super) const FAST_DELTAS: &str = "# refunds deltas\n\nBoard: TASK-7.\n\n## ADDED\n\n### REQ-ORD-002 Refund total\nWhen a refund is approved, the system shall refund the order total.\n\nScenario: Approve a refund\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n";

/// The design of the change `refunds` with `sections` after its prose: the title is line 1, the test
/// strategy lines 3 and 4, and `sections` start at line 6.
pub(super) fn design_of(sections: &str) -> String {
    format!("# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n{sections}")
}

pub(super) fn with_sections(sections: &str) -> Memory {
    clean().put(DESIGN_PATH, &design_of(sections))
}

/// An ADDED section whose first block starts at line 8.
pub(super) fn added(block: &str) -> Memory {
    with_sections(&format!("## Architecture ADDED\n\n{block}"))
}

pub(super) fn modified(block: &str) -> Memory {
    with_sections(&format!("## Architecture MODIFIED\n\n{block}"))
}

pub(super) fn removed(block: &str) -> Memory {
    with_sections(&format!("## Architecture REMOVED\n\n{block}"))
}

/// The change `refunds` has no `proposal.md`, one added requirement and a Board line, and no design.
pub(super) fn fast() -> Memory {
    clean()
        .without(PROPOSAL_PATH)
        .without(DESIGN_PATH)
        .put(DELTAS_PATH, FAST_DELTAS)
}

pub(super) fn options(gate: Option<Gate>) -> LintOptions {
    LintOptions {
        scope: Some(Scope {
            change: change("refunds"),
            gate,
        }),
        scenarios: false,
    }
}

/// The findings of a run limited to `refunds`, at `gate`.
pub(super) fn at(store: &Memory, gate: Option<Gate>) -> Vec<String> {
    super::run(store, &options(gate))
}

/// The findings of a run over the whole store, as printed.
pub(super) fn printed_all(store: &Memory) -> Vec<String> {
    let mut source = store.clone();
    lint(&mut source, &LintOptions::default())
        .expect("readable")
        .findings()
        .iter()
        .map(|finding| finding.clone().into_diagnostic().to_string())
        .collect()
}

pub(super) fn printed(store: &Memory, gate: Option<Gate>) -> Vec<String> {
    let mut source = store.clone();
    lint(&mut source, &options(gate))
        .expect("readable")
        .findings()
        .iter()
        .map(|finding| finding.clone().into_diagnostic().to_string())
        .collect()
}

fn only(path: &str, line: u32, rule: &str) -> Vec<String> {
    vec![format!("{path}:{line} {rule}")]
}

// ---- the layout and the Board line ----

#[test]
fn architecture_md_is_part_of_the_layout_and_a_context_may_have_none() {
    assert_eq!(found(&clean()), Vec::<String>::new());
    assert_eq!(
        found(&clean().without(ARCH_PATH)),
        Vec::<String>::new(),
        "a context needs no architecture.md"
    );
    // The file belongs in a context's folder, not in a change's folder or an archived one.
    let stray = clean()
        .put("specs/changes/refunds/architecture.md", ARCHITECTURE)
        .put("specs/archive/2027-01-15-old/architecture.md", ARCHITECTURE);
    assert_eq!(
        found(&stray),
        [
            "specs/archive/2027-01-15-old/architecture.md SPEC102",
            "specs/changes/refunds/architecture.md SPEC102"
        ]
    );
}

#[test]
fn a_fast_lane_deltas_takes_one_board_line_between_its_heading_and_its_first_section() {
    assert_eq!(found(&fast()), Vec::<String>::new());
    for gate in Gate::ALL {
        assert_eq!(at(&fast(), Some(gate)), Vec::<String>::new(), "{gate:?}");
    }
}

#[test]
fn spec130_a_board_line_in_a_change_that_has_a_proposal_is_a_finding() {
    let store = clean().put(DELTAS_PATH, FAST_DELTAS);
    assert_eq!(found(&store), only(DELTAS_PATH, 3, "SPEC130"));
}

#[test]
fn spec130_a_second_board_line_a_board_line_without_an_id_and_other_text_before_the_first_section_are_findings()
 {
    let cases = [
        ("Board: TASK-7.\n", "Board: TASK-7.\nBoard: TASK-8.\n", 4),
        (
            "Board: TASK-7.\n",
            "Board: the parent task. Contexts: ORD.\n",
            3,
        ),
        ("Board: TASK-7.\n", "Board:TASK-7.\n", 3),
        ("Board: TASK-7.\n", "Board: \n", 3),
        ("Board: TASK-7.\n", "Intro text.\n", 3),
    ];
    for (from, to, line) in cases {
        let store = fast().replace(DELTAS_PATH, from, to);
        assert_eq!(found(&store), only(DELTAS_PATH, line, "SPEC130"), "{to:?}");
    }
}

#[test]
fn a_board_line_after_a_section_heading_is_text_outside_a_requirement_block() {
    let store = fast().replace(
        DELTAS_PATH,
        "## ADDED\n\n",
        "## ADDED\n\nBoard: TASK-8.\n\n",
    );
    assert_eq!(found(&store), only(DELTAS_PATH, 7, "SPEC130"));
}

// ---- SPEC136 ----

fn two_blocks() -> String {
    format!(
        "{FAST_DELTAS}\n### REQ-ORD-003 Refund note\nWhen a refund is approved, the system shall record a note.\n\nScenario: Record a note\n  Given a paid order\n  When the refund is approved\n  Then a note is recorded\n"
    )
}

/// A deltas file that removes one requirement, without a Board line.
pub(super) fn one_removal() -> String {
    format!(
        "# refunds deltas\n\n## REMOVED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\nReason: sold out\n"
    )
}

#[test]
fn spec136_a_change_without_a_proposal_that_is_not_one_added_or_modified_requirement_and_a_board_line_is_a_finding_from_the_spec_gate_on()
 {
    let no_board = clean().without(PROPOSAL_PATH);
    let two = fast().put(DELTAS_PATH, &two_blocks());
    let removal = fast().put(
        DELTAS_PATH,
        &one_removal().replace(
            "# refunds deltas\n\n",
            "# refunds deltas\n\nBoard: TASK-7.\n\n",
        ),
    );
    for (name, store) in [("no board", no_board), ("two", two), ("removal", removal)] {
        assert_eq!(at(&store, None), Vec::<String>::new(), "{name}");
        assert_eq!(
            at(&store, Some(Gate::Sources)),
            Vec::<String>::new(),
            "{name}"
        );
        for gate in [Gate::Spec, Gate::Design, Gate::Verify] {
            let all = at(&store, Some(gate));
            assert!(
                all.contains(&format!("{DELTAS_PATH} SPEC136")),
                "{name} {gate:?} {all:?}"
            );
        }
    }
    // At the spec gate it is the one finding of the store.
    assert_eq!(
        at(&clean().without(PROPOSAL_PATH), Some(Gate::Spec)),
        [format!("{DELTAS_PATH} SPEC136")]
    );
}

#[test]
fn spec136_is_not_raised_for_a_change_with_a_proposal_or_one_on_the_fast_lane() {
    for gate in Gate::ALL {
        assert_eq!(at(&clean(), Some(gate)), Vec::<String>::new(), "{gate:?}");
        assert_eq!(at(&fast(), Some(gate)), Vec::<String>::new(), "{gate:?}");
    }
    // A modified requirement is on the fast lane too.
    let modified = format!(
        "# refunds deltas\n\nBoard: TASK-7.\n\n## MODIFIED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\nWhen the customer pays, the system shall send a receipt and an invoice.\n\nWas: receipt only\n\nScenario: Pay an order\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n"
    );
    let store = fast().put(DELTAS_PATH, &modified);
    assert_eq!(at(&store, Some(Gate::Design)), Vec::<String>::new());
}

/// Spec §9.6 "Gates": a change without `proposal.md` whose `deltas.md` is not one added or
/// modified requirement with a Board line is SPEC136; a change without `deltas.md` is not, and
/// SPEC135 says so too.
#[test]
fn spec136_a_change_without_a_proposal_and_without_deltas_is_not_on_the_fast_lane() {
    let store = clean().without(PROPOSAL_PATH).without(DELTAS_PATH);
    assert_eq!(at(&store, Some(Gate::Sources)), at(&store, None));
    let all = at(&store, Some(Gate::Spec));
    assert!(all.contains(&format!("{DELTAS_PATH} SPEC136")), "{all:?}");
    assert!(
        all.contains(&"specs/changes/refunds/ SPEC135".to_owned()),
        "{all:?}"
    );
}

#[test]
fn spec136_prints_the_example_message() {
    assert_eq!(
        printed(&clean().without(PROPOSAL_PATH), Some(Gate::Spec)),
        [format!(
            "error [spec] {DELTAS_PATH}: SPEC136 the fast lane takes one added or modified requirement and a Board line; write a proposal.md"
        )]
    );
}

// ---- SPEC170 ----

#[test]
fn spec170_a_change_with_a_proposal_and_no_design_is_a_finding_from_the_design_gate_on() {
    let store = clean().without(DESIGN_PATH);
    assert_eq!(at(&store, None), Vec::<String>::new());
    assert_eq!(at(&store, Some(Gate::Sources)), Vec::<String>::new());
    assert_eq!(at(&store, Some(Gate::Spec)), Vec::<String>::new());
    for gate in [
        Gate::Design,
        Gate::Contract,
        Gate::Plan,
        Gate::Verify,
        Gate::Release,
    ] {
        assert_eq!(
            at(&store, Some(gate)),
            [format!("{DESIGN_PATH} SPEC170")],
            "{gate:?}"
        );
    }
    assert_eq!(found(&store), Vec::<String>::new());
}

#[test]
fn spec170_prints_the_example_message() {
    assert_eq!(
        printed(&clean().without(DESIGN_PATH), Some(Gate::Design)),
        [format!(
            "error [spec] {DESIGN_PATH}: SPEC170 the design gate needs design.md"
        )]
    );
}

#[test]
fn spec170_a_change_without_a_proposal_that_breaks_spec136_needs_a_design_and_a_fast_lane_change_does_not()
 {
    // Without proposal.md and without a Board line: not on the fast lane.
    let broken = clean().without(PROPOSAL_PATH).without(DESIGN_PATH);
    assert_eq!(
        at(&broken, Some(Gate::Design)),
        [
            format!("{DELTAS_PATH} SPEC136"),
            format!("{DESIGN_PATH} SPEC170")
        ]
    );
    // With a design it is SPEC136 alone.
    let designed = clean().without(PROPOSAL_PATH);
    assert_eq!(
        at(&designed, Some(Gate::Design)),
        [format!("{DELTAS_PATH} SPEC136")]
    );
    // On the fast lane nothing is missing.
    assert_eq!(at(&fast(), Some(Gate::Design)), Vec::<String>::new());
}

#[test]
fn a_design_that_is_not_read_is_not_a_missing_design() {
    for (node, rule) in [
        (Node::Link, "SPEC901"),
        (Node::TooLarge, "SPEC902"),
        (Node::NotUtf8, "SPEC903"),
    ] {
        let store = clean().node(DESIGN_PATH, node);
        assert_eq!(
            at(&store, Some(Gate::Design)),
            [format!("{DESIGN_PATH} {rule}")],
            "{rule}"
        );
    }
}

// ---- SPEC171 ----

#[test]
fn spec171_the_first_heading_is_the_change_id_and_design() {
    let other = clean().replace(DESIGN_PATH, "# refunds design", "# other design");
    assert_eq!(found(&other), only(DESIGN_PATH, 1, "SPEC171"));
    let level_two = clean().replace(DESIGN_PATH, "# refunds design", "## refunds design");
    assert_eq!(found(&level_two), only(DESIGN_PATH, 1, "SPEC171"));
    let none = clean().put(DESIGN_PATH, "Only text.\n");
    assert_eq!(found(&none), [format!("{DESIGN_PATH} SPEC171")]);
}

#[test]
fn spec171_the_architecture_sections_come_in_order_each_once() {
    let wrong_order = with_sections(&format!(
        "## Architecture MODIFIED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: kept orders only\nKeeps each order and its total.\nAddresses: REQ-ORD-001\n\n## Architecture ADDED\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-002\n"
    ));
    assert_eq!(found(&wrong_order), only(DESIGN_PATH, 14, "SPEC171"));
    let twice = with_sections(
        "## Architecture ADDED\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-002\n\n## Architecture ADDED\n\n### ARC-ORD-003 More\nRecords more.\n",
    );
    assert_eq!(found(&twice), only(DESIGN_PATH, 12, "SPEC171"));
}

#[test]
fn spec171_a_misspelt_architecture_section_is_never_left_out_of_the_merge() {
    for heading in [
        "## Architecture Added",
        "## ARCHITECTURE added",
        "## Architectures",
        "## architecture",
    ] {
        let store = with_sections(&format!(
            "{heading}\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\n"
        ));
        assert_eq!(
            found(&store),
            [
                format!("{DESIGN_PATH}:6 SPEC171"),
                format!("{DESIGN_PATH}:8 SPEC171")
            ],
            "{heading}"
        );
    }
    // A heading that only mentions architecture later is prose.
    let prose = with_sections("## The architecture we kept\nUnchanged.\n");
    assert_eq!(found(&prose), Vec::<String>::new());
}

#[test]
fn spec171_an_architecture_section_holds_only_element_blocks_and_blank_lines() {
    let text = with_sections(
        "## Architecture ADDED\nSome text.\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-002\n",
    );
    assert_eq!(found(&text), only(DESIGN_PATH, 7, "SPEC171"));
    let blank = with_sections(
        "## Architecture ADDED\n\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-002\n",
    );
    assert_eq!(found(&blank), Vec::<String>::new());
}

#[test]
fn spec171_no_level_three_heading_outside_an_architecture_section_starts_with_arc() {
    let store = with_sections("## Notes\n\n### ARC-ORD-009 Stray\nx\n");
    assert_eq!(found(&store), only(DESIGN_PATH, 8, "SPEC171"));
    // Another level-3 heading, a level-4 one and a fenced one are prose.
    let fine = with_sections(
        "## Notes\n\n### Options\n#### ARC-ORD-009 Level four\n```\n### ARC-ORD-009 Fenced\n```\n",
    );
    assert_eq!(found(&fine), Vec::<String>::new());
}

#[test]
fn spec171_an_addresses_line_of_the_prose_is_not_empty() {
    for line in ["Addresses:", "Addresses:   ", "Addresses: \t"] {
        let store = with_sections(&format!("## Risks\n{line}\n"));
        assert_eq!(found(&store), only(DESIGN_PATH, 7, "SPEC171"), "{line:?}");
    }
}

#[test]
fn spec171_a_fence_of_the_prose_closes_before_the_end_of_the_file_and_no_fence_hides_a_later_heading()
 {
    let unclosed = with_sections("## Notes\n```\ncode\n");
    assert_eq!(found(&unclosed), only(DESIGN_PATH, 7, "SPEC171"));
    // The unclosed fence swallows what follows, so nothing after it is read and nothing else is said.
    let hides = with_sections(
        "## Notes\n```text\n## Architecture ADDED\n### ARC-ORD-002 Hidden\nAddresses:\n",
    );
    assert_eq!(found(&hides), only(DESIGN_PATH, 7, "SPEC171"));
    // A closed fence may hold headings of any kind.
    let closed = with_sections(
        "## Notes\n```text\n## Architecture ADDED\n### ARC-ORD-009 Fenced\nAddresses:\n```\n",
    );
    assert_eq!(found(&closed), Vec::<String>::new());
}

#[test]
fn spec171_prints_the_example_message() {
    let store = with_sections(
        "## Architecture MODIFIED\n\n### ARC-ORD-001 Order store\nBased on: 0123456789abcdef0123456789abcdef01234567\nWas: x\nKeeps orders.\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\n",
    );
    assert_eq!(
        printed(&store, None),
        [format!(
            "error [spec] {DESIGN_PATH}:13: SPEC171 an architecture section other than ADDED, MODIFIED and REMOVED, or out of order"
        )]
    );
}

// ---- SPEC110 in Addresses lines ----

#[test]
fn spec110_a_position_of_an_addresses_line_that_is_not_an_id_is_a_finding() {
    for list in [
        "REQ-ORD-2, REQ-ORD-002",
        "ORD-002",
        "REQ-ORD-002,",
        "REQ-ORD-002, , REQ-ORD-001",
        "REQ-ORD-002 REQ-ORD-001",
        "REQ-ord-002",
        "ARC-ORD-001",
    ] {
        let prose = clean().replace(
            DESIGN_PATH,
            "Addresses: REQ-ORD-002\n",
            &format!("Addresses: {list}\n"),
        );
        assert!(
            found(&prose).contains(&format!("{DESIGN_PATH}:4 SPEC110")),
            "{list:?} {:?}",
            found(&prose)
        );
        let element = clean().replace(
            DESIGN_PATH,
            "Addresses: REQ-ORD-001, REQ-ORD-002\n",
            &format!("Addresses: {list}\n"),
        );
        assert!(
            found(&element).contains(&format!("{DESIGN_PATH}:10 SPEC110")),
            "{list:?} {:?}",
            found(&element)
        );
        let living = clean().replace(
            ARCH_PATH,
            "Addresses: REQ-ORD-001\n",
            &format!("Addresses: {list}\n"),
        );
        assert!(
            found(&living).contains(&format!("{ARCH_PATH}:9 SPEC110")),
            "{list:?} {:?}",
            found(&living)
        );
    }
    // Ids with the whole number spelled one way are fine, in any order, and a repeated id too.
    let fine = clean().replace(
        DESIGN_PATH,
        "Addresses: REQ-ORD-001, REQ-ORD-002\n",
        "Addresses: REQ-ORD-002, REQ-ORD-001, REQ-ORD-002\n",
    );
    assert_eq!(found(&fine), Vec::<String>::new());
}

#[test]
fn an_addresses_line_in_fenced_code_or_not_at_the_start_of_a_line_is_no_citation() {
    let store = clean().replace(
        DESIGN_PATH,
        "## Test strategy\nAddresses: REQ-ORD-002\n",
        "## Test strategy\nAddresses: REQ-ORD-002\n```\nAddresses: nonsense\n```\n  Addresses: nonsense\nSee Addresses: nonsense\n",
    );
    assert_eq!(found(&store), Vec::<String>::new());
}

// ---- SPEC172 to SPEC175 ----

fn removing() -> Memory {
    clean().put(DELTAS_PATH, &one_removal()).put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nNo architecture change.\n",
    )
}

#[test]
fn spec172_a_prose_addresses_line_names_only_requirements_the_change_adds_modifies_or_removes() {
    let store = with_sections("## Risks\nAddresses: REQ-ORD-001\n");
    assert_eq!(found(&store), only(DESIGN_PATH, 7, "SPEC172"));
    // An element's line is not a prose line: it may cite a living requirement the change leaves.
    assert_eq!(found(&clean()), Vec::<String>::new());
    // A removed requirement is the change's.
    let removed = removing().replace(
        DESIGN_PATH,
        "No architecture change.\n",
        "No architecture change.\nAddresses: REQ-ORD-001\n",
    );
    assert_eq!(found(&removed), Vec::<String>::new());
}

#[test]
fn spec172_prints_the_example_message() {
    let store = with_sections("## Risks\nAddresses: REQ-ORD-001\n");
    assert_eq!(
        printed(&store, None),
        [format!(
            "error [spec] {DESIGN_PATH}:7: SPEC172 REQ-ORD-001 is not a requirement of this change"
        )]
    );
}

#[test]
fn spec173_an_added_or_modified_requirement_that_no_addresses_line_names_is_a_finding_from_the_design_gate_on()
 {
    let silent = clean().put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nNothing to say.\n",
    );
    assert_eq!(at(&silent, None), Vec::<String>::new());
    assert_eq!(at(&silent, Some(Gate::Spec)), Vec::<String>::new());
    for gate in [Gate::Design, Gate::Plan, Gate::Verify] {
        assert_eq!(
            at(&silent, Some(gate)),
            only(DELTAS_PATH, 5, "SPEC173"),
            "{gate:?}"
        );
    }
    // A prose line names it, or an element's line does: either is enough.
    let prose_only = clean().put(
        DESIGN_PATH,
        "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n",
    );
    assert_eq!(at(&prose_only, Some(Gate::Design)), Vec::<String>::new());
    let element_only = clean().put(
        DESIGN_PATH,
        "# refunds design\n\n## Architecture ADDED\n\n### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-002\n",
    );
    assert_eq!(at(&element_only, Some(Gate::Design)), Vec::<String>::new());
}

#[test]
fn spec173_prints_the_example_message_and_a_fast_lane_change_with_a_design_is_checked_like_any_other()
 {
    let store = fast().put(DESIGN_PATH, "# refunds design\n\n## Notes\nNothing.\n");
    assert_eq!(
        printed(&store, Some(Gate::Design)),
        [format!(
            "error [spec] {DELTAS_PATH}:7: SPEC173 REQ-ORD-002 is not addressed by design.md"
        )]
    );
}

#[test]
fn spec174_a_requirement_the_change_removes_that_a_living_element_addresses_is_a_finding_from_the_design_gate_on()
 {
    let store = removing();
    assert_eq!(at(&store, None), Vec::<String>::new());
    assert_eq!(at(&store, Some(Gate::Spec)), Vec::<String>::new());
    assert_eq!(
        at(&store, Some(Gate::Design)),
        only(DELTAS_PATH, 5, "SPEC174")
    );
    assert_eq!(
        printed(&store, Some(Gate::Design)),
        [format!(
            "error [spec] {DELTAS_PATH}:5: SPEC174 REQ-ORD-001 is removed and ARC-ORD-001 still addresses it; modify or remove the element in design.md"
        )]
    );
}

#[test]
fn spec174_the_design_may_remove_or_modify_the_element_and_then_there_is_no_finding() {
    let removes = removing().put(
        DESIGN_PATH,
        &format!("# refunds design\n\n## Architecture REMOVED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone with the requirement\n"),
    );
    assert_eq!(at(&removes, Some(Gate::Design)), Vec::<String>::new());
    let modifies = removing().put(
        DESIGN_PATH,
        &format!("# refunds design\n\n## Architecture MODIFIED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: kept each order and its total\nKeeps each order.\n"),
    );
    assert_eq!(at(&modifies, Some(Gate::Design)), Vec::<String>::new());
    // An element that the design only adds under the same id does not leave the living one.
    let adds_same = removing().put(
        DESIGN_PATH,
        "# refunds design\n\n## Architecture ADDED\n\n### ARC-ORD-001 Order store\nKeeps each order.\n",
    );
    assert!(at(&adds_same, Some(Gate::Design)).contains(&format!("{DELTAS_PATH}:5 SPEC174")));
}

#[test]
fn spec175_an_element_addresses_only_requirements_a_living_spec_defines_or_the_change_adds() {
    let undefined =
        added("### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-099\n");
    assert_eq!(found(&undefined), only(DESIGN_PATH, 10, "SPEC175"));
    // A living requirement the change leaves, one it adds and one it modifies are all fine.
    let fine = added(
        "### ARC-ORD-002 Refund ledger\nRecords refunds.\nAddresses: REQ-ORD-001, REQ-ORD-002\n",
    );
    assert_eq!(found(&fine), Vec::<String>::new());
    let living = clean().put(
        ARCH_PATH,
        &ARCHITECTURE.replace("Addresses: REQ-ORD-001", "Addresses: REQ-ORD-099"),
    );
    assert_eq!(found(&living), only(ARCH_PATH, 9, "SPEC175"));
}

#[test]
fn spec175_an_element_does_not_address_a_requirement_the_change_removes_because_it_outlives_it() {
    let store = removing().put(
        DESIGN_PATH,
        "# refunds design\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords refunds.\nAddresses: REQ-ORD-001\n",
    );
    assert_eq!(found(&store), only(DESIGN_PATH, 7, "SPEC175"));
    assert_eq!(
        printed(&store, None),
        [format!(
            "error [spec] {DESIGN_PATH}:7: SPEC175 REQ-ORD-001 is removed by this change, and the element outlives it"
        )]
    );
}

#[test]
fn a_modified_element_that_cites_a_living_requirement_the_change_does_not_touch_has_no_finding() {
    let store = modified(&format!(
        "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: kept each order and its total\nKeeps each order, its total and refunds.\nAddresses: REQ-ORD-001\n"
    ));
    for gate in Gate::ALL {
        assert_eq!(at(&store, Some(gate)), Vec::<String>::new(), "{gate:?}");
    }
}

// ---- SPEC180 ----

fn line_of(case: &Memory, line: u32) -> bool {
    found(case).contains(&format!("{DESIGN_PATH}:{line} SPEC180"))
}

#[test]
fn spec180_an_added_element_has_text_and_non_empty_addresses_lines_and_no_other_labels() {
    assert_eq!(
        found(&added(
            "### ARC-ORD-002 Ledger\nRecords.\nAddresses: REQ-ORD-002\n"
        )),
        Vec::<String>::new()
    );
    let with_based_on = format!("### ARC-ORD-002 Ledger\nRecords.\nBased on: {COMMIT}\n");
    let cases = [
        ("### ARC-ORD-002 Ledger\nAddresses: REQ-ORD-002\n", 8),
        ("### ARC-ORD-002 Ledger\n\n", 8),
        ("### ARC-ORD-002 Ledger\nRecords.\nAddresses:\n", 10),
        (with_based_on.as_str(), 10),
        ("### ARC-ORD-002 Ledger\nRecords.\nWas: x\n", 10),
        ("### ARC-ORD-002 Ledger\nRecords.\nReason: x\n", 10),
        ("### Ledger\nRecords.\n", 8),
        ("### ARC-ORD-002\nRecords.\n", 8),
        ("### ARC-ORD-2 Ledger\nRecords.\n", 8),
        ("### REQ-ORD-002 Ledger\nRecords.\n", 8),
    ];
    for (block, line) in cases {
        assert!(line_of(&added(block), line), "{block:?}");
    }
}

#[test]
fn spec180_an_element_holds_lists_tables_deeper_headings_and_fenced_code() {
    let rich = "### ARC-ORD-002 Ledger\nRecords refunds.\n\n#### Fields\n\n| Field | Type |\n| --- | --- |\n| total | decimal |\n\n- a list\n\n```mermaid\ngraph TD\n  A --> B\n```\nAddresses: REQ-ORD-002\n";
    assert_eq!(found(&added(rich)), Vec::<String>::new());
    // Label lines inside fenced code are not read.
    let fenced = "### ARC-ORD-002 Ledger\nRecords.\n```text\nAddresses:\nBased on: x\nWas:\n```\n";
    assert_eq!(found(&added(fenced)), Vec::<String>::new());
}

#[test]
fn spec180_a_fence_that_an_element_opens_closes_inside_that_block_so_no_fence_hides_a_later_element()
 {
    let unclosed = added("### ARC-ORD-002 Ledger\nRecords.\n```text\nbody\n");
    assert_eq!(found(&unclosed), only(DESIGN_PATH, 10, "SPEC180"));
    // The fence holds a line that would be a heading outside it: it does not close in time.
    let hides = added(
        "### ARC-ORD-002 Ledger\nRecords.\n```mermaid\ngraph\n### ARC-ORD-003 Later\nMore.\n```\n",
    );
    assert_eq!(
        found(&hides),
        [
            format!("{DESIGN_PATH}:10 SPEC180"),
            format!("{DESIGN_PATH}:14 SPEC180")
        ]
    );
    // A level-4 line in a fence is no heading of level 1 to 3.
    let deeper = added("### ARC-ORD-002 Ledger\nRecords.\n```text\n#### x\n```\n");
    assert_eq!(found(&deeper), Vec::<String>::new());
    // A level-2 line closes it too, and the section after it is read.
    let section = with_sections(
        "## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\n```text\n## Architecture REMOVED\n\n### ARC-ORD-001 Order store\nBased on: 0123456789abcdef0123456789abcdef01234567\nReason: x\n",
    );
    let all = found(&section);
    assert!(
        all.contains(&format!("{DESIGN_PATH}:10 SPEC180")),
        "{all:?}"
    );
}

#[test]
fn spec180_a_modified_element_needs_based_on_first_one_was_and_text() {
    let valid = format!(
        "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: kept orders\nKeeps orders and totals.\nAddresses: REQ-ORD-001\n"
    );
    assert_eq!(found(&modified(&valid)), Vec::<String>::new());
    let cases = [
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nKeeps orders.\n"),
            vec![8],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: a\nWas: b\nKeeps.\n"),
            vec![11],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas:\nKeeps.\n"),
            vec![10],
        ),
        (
            "### ARC-ORD-001 Order store\nWas: a\nKeeps.\n".to_owned(),
            vec![9],
        ),
        (
            "### ARC-ORD-001 Order store\nBased on: abc\nWas: a\nKeeps.\n".to_owned(),
            vec![9],
        ),
        (
            format!(
                "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nBased on: {COMMIT}\nWas: a\nKeeps.\n"
            ),
            vec![10],
        ),
        (
            format!("### ARC-ORD-001 Order store\nWas: a\nBased on: {COMMIT}\nKeeps.\n"),
            vec![9, 10],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: a\n"),
            vec![8],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: a\nKeeps.\nReason: x\n"),
            vec![12],
        ),
        (
            format!(
                "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nWas: a\nKeeps.\nAddresses:\n"
            ),
            vec![12],
        ),
    ];
    for (block, lines) in cases {
        let all = found(&modified(&block));
        let wanted: Vec<String> = lines
            .iter()
            .map(|line| format!("{DESIGN_PATH}:{line} SPEC180"))
            .collect();
        assert_eq!(all, wanted, "{block:?}");
    }
}

#[test]
fn spec180_a_modified_element_without_was_prints_the_example_message() {
    let store = modified(&format!(
        "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nKeeps orders.\n"
    ));
    assert_eq!(
        printed(&store, None),
        [format!(
            "error [spec] {DESIGN_PATH}:8: SPEC180 a modified element needs a Was line"
        )]
    );
}

#[test]
fn spec180_a_removed_element_holds_based_on_and_one_reason_and_nothing_else() {
    let valid = format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone\n");
    assert_eq!(found(&removed(&valid)), Vec::<String>::new());
    let cases = [
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone\nSome text.\n"),
            vec![11],
        ),
        (
            format!(
                "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone\nAddresses: REQ-ORD-001\n"
            ),
            vec![11],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\n"),
            vec![8],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason:\n"),
            vec![10],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: a\nReason: b\n"),
            vec![11],
        ),
        (
            "### ARC-ORD-001 Order store\nReason: gone\n".to_owned(),
            vec![9],
        ),
        // A fence holds nothing a removed element may hold: any fenced line is a finding.
        (
            format!(
                "### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone\n```\nhidden\n```\n"
            ),
            vec![11],
        ),
        (
            format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nReason: gone\nWas: x\n"),
            vec![11],
        ),
    ];
    for (block, lines) in cases {
        let all = found(&removed(&block));
        let wanted: Vec<String> = lines
            .iter()
            .map(|line| format!("{DESIGN_PATH}:{line} SPEC180"))
            .collect();
        assert_eq!(all, wanted, "{block:?}");
    }
}

#[test]
fn spec180_a_living_element_has_text_and_no_labels_but_addresses() {
    let base = "# orders architecture\n\nOverview.\n\n## Elements\n\n";
    let with_based_on = format!("### ARC-ORD-001 Order store\nBased on: {COMMIT}\nText.\n");
    let cases = [
        (
            "### ARC-ORD-001 Order store\nText.\nAddresses: REQ-ORD-001\n",
            Vec::new(),
        ),
        ("### Order store\nText.\n", vec![7]),
        ("### ARC-ORD-001\nText.\n", vec![7]),
        ("### ARC-ORD-001 Order store\n", vec![7]),
        ("### ARC-ORD-001 Order store\nText.\nAddresses:\n", vec![9]),
        (with_based_on.as_str(), vec![8]),
        ("### ARC-ORD-001 Order store\nText.\nWas: x\n", vec![9]),
        (
            "### ARC-ORD-001 Order store\nText.\n\n## Elements\n",
            vec![10],
        ),
        (
            "### ARC-ORD-001 Order store\nText.\n```text\nopen\n",
            vec![9],
        ),
        (
            "### ARC-ORD-001 Order store\nText.\n```text\n### ARC-ORD-003 Later\nMore.\n```\n",
            vec![9, 12],
        ),
    ];
    for (body, lines) in cases {
        let store = clean().put(ARCH_PATH, &format!("{base}{body}"));
        let wanted: Vec<String> = lines
            .iter()
            .map(|line| format!("{ARCH_PATH}:{line} SPEC180"))
            .collect();
        assert_eq!(found(&store), wanted, "{body:?}");
    }
}

#[test]
fn spec180_a_file_without_elements_heading_has_no_elements_and_no_finding_of_its_own() {
    let none = clean().put(
        ARCH_PATH,
        "# orders architecture\n\nOnly prose.\n\n### ARC-ORD-009 Not read\n",
    );
    assert_eq!(found(&none), Vec::<String>::new());
    // The elements end at the next heading of level 1 or 2; what follows is prose for people.
    let after = clean().put(
        ARCH_PATH,
        &format!("{ARCHITECTURE}\n## Notes\n\n### Anything\n```\n### ARC-ORD-009 Not read\nAddresses:\n```\n"),
    );
    assert_eq!(found(&after), Vec::<String>::new());
    let empty = clean().put(ARCH_PATH, "");
    assert_eq!(found(&empty), Vec::<String>::new());
}

// ---- SPEC181 to SPEC185 ----

#[test]
fn spec181_an_element_id_defined_twice_among_the_living_architectures_names_its_first_definition() {
    let twice = format!("{ARCHITECTURE}\n### ARC-ORD-001 Again\nText.\n");
    let store = clean().put(ARCH_PATH, &twice);
    assert_eq!(found(&store), only(ARCH_PATH, 11, "SPEC181"));
    assert_eq!(
        printed_all(&store),
        [format!(
            "error [spec] {ARCH_PATH}:11: SPEC181 ARC-ORD-001 is defined twice; first at {ARCH_PATH}:7"
        )]
    );
}

#[test]
fn spec182_an_added_element_id_that_a_living_architecture_an_archive_or_another_change_uses_is_a_finding()
 {
    let living = added("### ARC-ORD-001 Again\nText.\nAddresses: REQ-ORD-002\n");
    assert_eq!(found(&living), only(DESIGN_PATH, 8, "SPEC182"));
    assert_eq!(
        printed(&living, None),
        [format!(
            "error [spec] {DESIGN_PATH}:8: SPEC182 ARC-ORD-001 is used already; an id is never reused"
        )]
    );
    // An archived design's REMOVED section counts as used.
    let archived = clean().put(
        "specs/archive/2027-01-15-old/design.md",
        &format!("# old design\n\n## Architecture REMOVED\n\n### ARC-ORD-002 Ledger\nBased on: {COMMIT}\nReason: gone\n"),
    );
    assert_eq!(found(&archived), only(DESIGN_PATH, 8, "SPEC182"));
    // So does another open change's design, whatever its section.
    let other = clean()
        .put(
            "specs/changes/other/deltas.md",
            &super::deltas_of([super::added_block(1_050)].into_iter(), "ADDED")
                .replace("# change deltas", "# other deltas"),
        )
        .put(
            "specs/changes/other/design.md",
            "# other design\n\n## Architecture ADDED\n\n### ARC-ORD-002 Same\nText.\n",
        );
    assert_eq!(
        found(&other),
        [
            "specs/changes/other/design.md:5 SPEC182".to_owned(),
            format!("{DESIGN_PATH}:8 SPEC182"),
        ]
    );
}

#[test]
fn spec183_an_element_id_whose_prefix_is_not_its_contexts_or_no_contexts_is_a_finding() {
    let wrong = clean().put(
        "specs/payments/architecture.md",
        "# payments architecture\n\n## Elements\n\n### ARC-ORD-004 Charges\nText.\n",
    );
    assert_eq!(
        found(&wrong),
        only("specs/payments/architecture.md", 5, "SPEC183")
    );
    assert_eq!(
        printed_all(&wrong),
        ["error [spec] specs/payments/architecture.md:5: SPEC183 ARC-ORD-004 does not have the prefix of the context payments".to_owned()]
    );
    let none = added("### ARC-ZZZ-001 Nowhere\nText.\n");
    assert_eq!(found(&none), only(DESIGN_PATH, 8, "SPEC183"));
    assert_eq!(
        printed(&none, None),
        [format!(
            "error [spec] {DESIGN_PATH}:8: SPEC183 ARC-ZZZ-001 does not have the prefix of any context"
        )]
    );
}

#[test]
fn spec184_a_modified_or_removed_element_id_that_the_living_architecture_of_its_context_lacks_is_a_finding()
 {
    let modified_missing = modified(&format!(
        "### ARC-ORD-019 Gone\nBased on: {COMMIT}\nWas: x\nKeeps.\n"
    ));
    assert_eq!(found(&modified_missing), only(DESIGN_PATH, 8, "SPEC184"));
    assert_eq!(
        printed(&modified_missing, None),
        [format!(
            "error [spec] {DESIGN_PATH}:8: SPEC184 ARC-ORD-019 is not in specs/orders/architecture.md"
        )]
    );
    let removed_missing = removed(&format!(
        "### ARC-ORD-019 Gone\nBased on: {COMMIT}\nReason: x\n"
    ));
    assert_eq!(found(&removed_missing), only(DESIGN_PATH, 8, "SPEC184"));
    // A context without an architecture.md has no element to modify.
    let no_file = modified(&format!(
        "### ARC-PAY-001 Charges\nBased on: {COMMIT}\nWas: x\nKeeps.\n"
    ));
    assert_eq!(found(&no_file), only(DESIGN_PATH, 8, "SPEC184"));
}

#[test]
fn spec185_an_element_id_that_appears_twice_in_one_change_is_a_finding_at_the_later_heading() {
    let store = with_sections(&format!(
        "## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\n\n### ARC-ORD-002 Again\nRecords.\n\n## Architecture MODIFIED\n\n### ARC-ORD-002 Third\nBased on: {COMMIT}\nWas: x\nKeeps.\n"
    ));
    // Each later heading of the id is reported, so that fixing one copy does not reveal another.
    let all = found(&store);
    assert_eq!(
        all.iter()
            .filter(|found| found.ends_with("SPEC185"))
            .collect::<Vec<_>>(),
        [
            &format!("{DESIGN_PATH}:11 SPEC185"),
            &format!("{DESIGN_PATH}:16 SPEC185")
        ]
    );
    assert_eq!(
        printed(
            &added("### ARC-ORD-002 Ledger\nRecords.\n\n### ARC-ORD-002 Again\nRecords.\n"),
            None
        ),
        [format!(
            "error [spec] {DESIGN_PATH}:11: SPEC185 ARC-ORD-002 appears twice in this change"
        )]
    );
}
