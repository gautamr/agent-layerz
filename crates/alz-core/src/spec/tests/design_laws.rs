//! The laws of the design rules (spec §9.6 "Gates", "Read limits", "Untrusted content") and the
//! time bounds on crafted input.

use super::design::{
    ARCH_PATH, COMMIT, DELTAS_PATH, DESIGN_PATH, FAST_DELTAS, PROPOSAL_PATH, added, at, fast,
    one_removal, options, printed, with_sections,
};
use super::{ARCHITECTURE, Memory, Node, clean, found, found_within};
use crate::spec::cross::compare;
use crate::spec::lint;
use crate::spec::survey::survey;
use crate::workflow::Gate;

fn rule_of(finding: &str) -> &str {
    finding.rsplit(' ').next().unwrap_or_default()
}

fn has(all: &[String], rule: &str) -> bool {
    all.iter().any(|finding| rule_of(finding) == rule)
}

/// The number part of an id: three digits below 1000, no leading zero from 1000.
fn number(n: u32) -> String {
    if n < 1_000 {
        format!("{n:03}")
    } else {
        n.to_string()
    }
}

// ---- monotone gates ----

/// Stores that break many design rules at once, with the change `refunds` in each.
fn broken_stores() -> Vec<Memory> {
    vec![
        clean().without(DESIGN_PATH),
        clean().without("specs/changes/refunds/proposal.md"),
        clean()
            .without("specs/changes/refunds/proposal.md")
            .without(DESIGN_PATH),
        clean().put(
            DESIGN_PATH,
            "# refunds design\n\n## Notes\nNothing to say.\n",
        ),
        clean().put(DELTAS_PATH, &one_removal()).put(
            DESIGN_PATH,
            "# refunds design\n\n## Notes\nNo architecture change.\n",
        ),
        fast().put(DESIGN_PATH, "# refunds design\n\n## Notes\nNothing.\n"),
        added("### ARC-ORD-001 Again\nText.\nAddresses: REQ-ORD-099\n"),
        clean().node(DESIGN_PATH, Node::TooLarge),
    ]
}

#[test]
fn the_findings_at_a_gate_are_a_subset_of_those_at_each_later_gate() {
    for (nth, store) in broken_stores().iter().enumerate() {
        for (earlier, later) in Gate::ALL
            .iter()
            .flat_map(|earlier| Gate::ALL.iter().map(move |later| (earlier, later)))
            .filter(|(earlier, later)| earlier < later)
        {
            let before = at(store, Some(*earlier));
            let after = at(store, Some(*later));
            assert!(
                before.iter().all(|finding| after.contains(finding)),
                "store {nth}: {earlier:?} then {later:?}: {before:?} then {after:?}"
            );
        }
        // A run without a gate checks the rules that hold at every stage: a subset of every gate.
        let none = at(store, None);
        for gate in Gate::ALL {
            let with = at(store, Some(gate));
            assert!(
                none.iter().all(|finding| with.contains(finding)),
                "store {nth} {gate:?}"
            );
        }
    }
}

#[test]
fn the_design_rules_start_at_their_gates() {
    let silent = clean().put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nNothing to say.\n",
    );
    let missing = clean().without(DESIGN_PATH);
    let no_proposal = clean().without("specs/changes/refunds/proposal.md");
    // SPEC136 from the spec gate on; SPEC170, SPEC173 and SPEC174 from the design gate on.
    for (gate, spec136, spec170, spec173) in [
        (Gate::Sources, false, false, false),
        (Gate::Spec, true, false, false),
        (Gate::Design, true, true, true),
        (Gate::Contract, true, true, true),
        (Gate::Release, true, true, true),
    ] {
        assert_eq!(
            has(&at(&no_proposal, Some(gate)), "SPEC136"),
            spec136,
            "{gate:?}"
        );
        assert_eq!(
            has(&at(&missing, Some(gate)), "SPEC170"),
            spec170,
            "{gate:?}"
        );
        assert_eq!(
            has(&at(&silent, Some(gate)), "SPEC173"),
            spec173,
            "{gate:?}"
        );
    }
}

// ---- the fast lane ----

#[test]
fn a_fast_lane_change_never_gets_spec170_and_never_spec173_without_a_design() {
    let modified = format!(
        "# refunds deltas\n\nBoard: TASK-7.\n\n## MODIFIED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\nWhen the customer pays, the system shall send a receipt and an invoice.\n\nWas: receipt only\n\nScenario: Pay an order\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n"
    );
    for deltas in [FAST_DELTAS.to_owned(), modified] {
        let store = fast().put(DELTAS_PATH, &deltas);
        for gate in Gate::ALL {
            let all = at(&store, Some(gate));
            assert!(
                !has(&all, "SPEC170") && !has(&all, "SPEC173"),
                "{gate:?} {all:?}"
            );
            assert_eq!(all, Vec::<String>::new(), "{gate:?}");
        }
    }
}

#[test]
fn a_change_without_a_proposal_that_is_not_fast_gets_spec136_and_spec170_exactly_when_its_design_is_missing()
 {
    let slow = [
        // no Board line
        clean().put(DELTAS_PATH, &FAST_DELTAS.replace("Board: TASK-7.\n\n", "")),
        // two blocks
        fast().put(
            DELTAS_PATH,
            &format!("{FAST_DELTAS}\n{}", super::added_block(1_050)),
        ),
        // a removal
        fast().put(
            DELTAS_PATH,
            &one_removal().replace(
                "# refunds deltas\n\n",
                "# refunds deltas\n\nBoard: TASK-7.\n\n",
            ),
        ),
    ];
    for (nth, base) in slow.into_iter().enumerate() {
        let base = base.without("specs/changes/refunds/proposal.md");
        let with_design = base.clone().put(
            DESIGN_PATH,
            "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002, REQ-ORD-1050\n",
        );
        let without_design = base.without(DESIGN_PATH);
        for gate in Gate::ALL {
            let present = at(&with_design, Some(gate));
            let absent = at(&without_design, Some(gate));
            assert_eq!(
                has(&present, "SPEC136"),
                gate >= Gate::Spec,
                "{nth} {gate:?} {present:?}"
            );
            assert_eq!(
                has(&absent, "SPEC136"),
                gate >= Gate::Spec,
                "{nth} {gate:?}"
            );
            assert!(!has(&present, "SPEC170"), "{nth} {gate:?} {present:?}");
            assert_eq!(
                has(&absent, "SPEC170"),
                gate >= Gate::Design,
                "{nth} {gate:?} {absent:?}"
            );
        }
    }
}

// ---- citations as sets ----

/// A change that adds REQ-ORD-1002 and REQ-ORD-1003 and modifies REQ-ORD-001.
fn three_requirements() -> String {
    format!(
        "# refunds deltas\n\n## ADDED\n\n{}{}## MODIFIED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\nWhen the customer pays, the system shall send a receipt and an invoice.\n\nWas: receipt only\n\nScenario: Pay an order\n  Given an open order\n  When the customer pays\n  Then a receipt is sent\n",
        super::added_block(1_002),
        super::added_block(1_003)
    )
}

fn line_of(text: &str, needle: &str) -> usize {
    text.lines()
        .position(|line| line.starts_with(needle))
        .map_or(0, |at| at + 1)
}

#[test]
fn spec173_names_the_added_and_modified_ids_that_no_line_cites_whatever_the_order_and_repeats() {
    let deltas = three_requirements();
    let (a, b, m) = (
        line_of(&deltas, "### REQ-ORD-1002"),
        line_of(&deltas, "### REQ-ORD-1003"),
        line_of(&deltas, "### REQ-ORD-001"),
    );
    let design = |prose: &str, element: &str| {
        clean().put(DELTAS_PATH, &deltas).put(
            DESIGN_PATH,
            &format!(
                "# refunds design\n\n## Notes\n{prose}\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\n{element}"
            ),
        )
    };
    let store = design(
        "Addresses: REQ-ORD-1003, REQ-ORD-1003\n",
        "Addresses: REQ-ORD-001\n",
    );
    assert_eq!(
        at(&store, Some(Gate::Design)),
        [format!("{DELTAS_PATH}:{a} SPEC173")]
    );
    // The same sets in another order, spread over more lines, give the same findings.
    let shuffled = design(
        "Addresses: REQ-ORD-001\nAddresses: REQ-ORD-1003\n",
        "Addresses: REQ-ORD-1003, REQ-ORD-001, REQ-ORD-1003\n",
    );
    assert_eq!(
        at(&shuffled, Some(Gate::Design)),
        at(&store, Some(Gate::Design))
    );
    // Cite nothing, and all three are named; cite all, and none.
    let none = design("", "");
    assert_eq!(
        at(&none, Some(Gate::Design)),
        [
            format!("{DELTAS_PATH}:{a} SPEC173"),
            format!("{DELTAS_PATH}:{b} SPEC173"),
            format!("{DELTAS_PATH}:{m} SPEC173")
        ]
    );
    let all = design(
        "Addresses: REQ-ORD-1002\n",
        "Addresses: REQ-ORD-1003, REQ-ORD-001\n",
    );
    assert_eq!(at(&all, Some(Gate::Design)), Vec::<String>::new());
}

#[test]
fn spec172_names_the_prose_cited_ids_the_change_does_not_touch_and_spec175_the_element_cited_ones_no_spec_defines()
 {
    let deltas = three_requirements();
    let store = clean().put(DELTAS_PATH, &deltas).put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nAddresses: REQ-ORD-001, REQ-ORD-1002, REQ-PAY-001, REQ-ORD-1003\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\nAddresses: REQ-PAY-001, REQ-ORD-1002, REQ-ORD-001, REQ-ORD-099\n",
    );
    assert_eq!(
        printed(&store, None),
        [
            format!(
                "error [spec] {DESIGN_PATH}:4: SPEC172 REQ-PAY-001 is not a requirement of this change"
            ),
            format!(
                "error [spec] {DESIGN_PATH}:10: SPEC175 REQ-ORD-099 is not defined by a living spec or added by this change"
            ),
        ]
    );
}

#[test]
fn spec175_adds_the_ids_the_change_removes_to_the_ones_no_spec_defines() {
    let store = clean().put(DELTAS_PATH, &one_removal()).put(
        DESIGN_PATH,
        "# refunds design\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nRecords.\nAddresses: REQ-ORD-001\n",
    );
    // REQ-ORD-001 is defined by a living spec, so only the change's removal of it is the fault.
    assert_eq!(
        printed(&store, None),
        [format!(
            "error [spec] {DESIGN_PATH}:7: SPEC175 REQ-ORD-001 is removed by this change, and the element outlives it"
        )]
    );
}

// ---- undecided ----

fn partial(store: Memory) -> Memory {
    (0..10_001).fold(store, |store, at| {
        store.node(
            &format!("specs/orders/screens/png/a--{at:05}.png"),
            Node::File(String::new()),
        )
    })
}

fn other_change(store: Memory) -> Memory {
    store
        .put(
            "specs/changes/other/deltas.md",
            &super::deltas_of([super::added_block(1_050)].into_iter(), "ADDED")
                .replace("# change deltas", "# other deltas"),
        )
        .put(
            "specs/changes/other/design.md",
            "# other design\n\n## Architecture ADDED\n\n### ARC-ORD-099 Other\nText.\n",
        )
}

fn archived(store: Memory) -> Memory {
    store.put(
        "specs/archive/2027-01-15-old/design.md",
        &format!("# old design\n\n## Architecture REMOVED\n\n### ARC-ORD-098 Old\nBased on: {COMMIT}\nReason: gone\n"),
    )
}

fn payments_architecture(store: Memory) -> Memory {
    store.put(
        "specs/payments/architecture.md",
        "# payments architecture\n\n## Elements\n\n### ARC-PAY-001 Charges\nText.\n",
    )
}

/// A rule, a store that breaks it with every file readable, and the files each of which, when it
/// is not read, leaves the rule undecided. The partial walk is one more way not to read.
struct Needs {
    rule: &'static str,
    gate: Option<Gate>,
    /// Whether the rule stays undecided on a store that was not walked to its end.
    whole_walk: bool,
    /// Whether the finding lies in the change's folder, so a run limited to the change keeps it.
    in_change: bool,
    store: Memory,
    files: Vec<&'static str>,
}

/// The findings of the case's rule's run: limited to the change, or over the whole store.
fn run_case(case: &Needs, store: &Memory) -> Vec<String> {
    if case.in_change {
        at(store, case.gate)
    } else {
        found(store)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "a table of cases, each rule with its store and the files it needs"
)]
fn needs() -> Vec<Needs> {
    let spec172 = with_sections("## Risks\nAddresses: REQ-ORD-001\n");
    let spec173 = clean().put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nNothing to say.\n",
    );
    let spec174 = clean().put(DELTAS_PATH, &one_removal()).put(
        DESIGN_PATH,
        "# refunds design\n\n## Notes\nNo architecture change.\n",
    );
    let spec175 = added("### ARC-ORD-002 Ledger\nText.\nAddresses: REQ-ORD-099\n");
    let spec175_living = clean().put(
        ARCH_PATH,
        &ARCHITECTURE.replace("Addresses: REQ-ORD-001", "Addresses: REQ-ORD-099"),
    );
    let spec181 = clean().put(
        ARCH_PATH,
        &format!("{ARCHITECTURE}\n### ARC-ORD-001 Again\nText.\n"),
    );
    let spec182 = added("### ARC-ORD-001 Again\nText.\n");
    let spec184 = clean().put(
        DESIGN_PATH,
        &format!("# refunds design\n\n## Architecture MODIFIED\n\n### ARC-ORD-019 Gone\nBased on: {COMMIT}\nWas: x\nKeeps.\nAddresses: REQ-ORD-002\n"),
    );
    vec![
        Needs {
            rule: "SPEC172",
            gate: None,
            whole_walk: true,
            in_change: true,
            store: spec172,
            files: vec![DELTAS_PATH],
        },
        Needs {
            rule: "SPEC173",
            gate: Some(Gate::Design),
            whole_walk: false,
            in_change: true,
            store: spec173,
            files: vec![DELTAS_PATH, DESIGN_PATH],
        },
        Needs {
            rule: "SPEC174",
            gate: Some(Gate::Design),
            whole_walk: true,
            in_change: true,
            store: payments_architecture(spec174),
            files: vec![
                DELTAS_PATH,
                DESIGN_PATH,
                ARCH_PATH,
                "specs/payments/architecture.md",
            ],
        },
        Needs {
            rule: "SPEC175",
            gate: None,
            whole_walk: true,
            in_change: true,
            store: spec175,
            files: vec![
                DELTAS_PATH,
                "specs/payments/spec.md",
                "specs/orders/spec.md",
            ],
        },
        Needs {
            rule: "SPEC175",
            gate: None,
            whole_walk: true,
            in_change: false,
            store: spec175_living,
            files: vec![ARCH_PATH, "specs/payments/spec.md", "specs/orders/spec.md"],
        },
        Needs {
            rule: "SPEC181",
            gate: None,
            whole_walk: true,
            in_change: false,
            store: payments_architecture(spec181),
            files: vec![ARCH_PATH, "specs/payments/architecture.md"],
        },
        Needs {
            rule: "SPEC182",
            gate: None,
            whole_walk: true,
            in_change: true,
            store: archived(other_change(payments_architecture(spec182))),
            files: vec![
                ARCH_PATH,
                "specs/payments/architecture.md",
                "specs/changes/other/design.md",
                "specs/archive/2027-01-15-old/design.md",
            ],
        },
        Needs {
            rule: "SPEC184",
            gate: None,
            whole_walk: true,
            in_change: true,
            store: payments_architecture(spec184),
            files: vec![ARCH_PATH, "specs/payments/architecture.md"],
        },
    ]
}

#[test]
fn a_file_that_is_not_read_leaves_every_design_rule_that_needs_it_undecided() {
    for case in needs() {
        let control = run_case(&case, &case.store);
        assert!(
            has(&control, case.rule),
            "{} is found when every file is read: {control:?}",
            case.rule
        );
        for file in &case.files {
            for (node, own) in [
                (Node::TooLarge, "SPEC902"),
                (Node::NotUtf8, "SPEC903"),
                (Node::Link, "SPEC901"),
            ] {
                let all = run_case(&case, &case.store.clone().node(file, node));
                assert!(
                    !has(&all, case.rule),
                    "{} is decided without {file} ({own}): {all:?}",
                    case.rule
                );
            }
        }
    }
}

#[test]
fn a_partial_walk_leaves_every_design_rule_that_needs_the_whole_walk_undecided() {
    for case in needs().into_iter().filter(|case| case.whole_walk) {
        let all = run_case(&case, &partial(case.store.clone()));
        assert!(
            !has(&all, case.rule),
            "{} is decided on a store that was not walked to its end: {all:?}",
            case.rule
        );
        assert!(all.contains(&"specs/ SPEC904".to_owned()), "{all:?}");
    }
}

#[test]
fn another_open_changes_design_is_read_for_its_element_ids_and_keeps_its_own_findings_in_a_change_run()
 {
    let base = other_change(clean());
    // Read: its element ids count.
    let used = base.clone().put(
        "specs/changes/other/design.md",
        "# other design\n\n## Architecture ADDED\n\n### ARC-ORD-002 Same\nText.\n",
    );
    assert_eq!(at(&used, None), [format!("{DESIGN_PATH}:8 SPEC182")]);
    // Not read: its own finding stays in the run of `refunds`, and nothing is decided from it.
    for (node, rule) in [
        (Node::Link, "SPEC901"),
        (Node::TooLarge, "SPEC902"),
        (Node::NotUtf8, "SPEC903"),
    ] {
        let unread = used.clone().node("specs/changes/other/design.md", node);
        assert_eq!(
            at(&unread, None),
            [format!("specs/changes/other/design.md {rule}")]
        );
    }
    // A folder where `design.md` or `deltas.md` belongs is that file's own finding, shown with a
    // trailing slash, and it stays in the run of `refunds` like the finding of the file would.
    for file in ["design.md", "deltas.md"] {
        let folder = used
            .clone()
            .without(&format!("specs/changes/other/{file}"))
            .put(&format!("specs/changes/other/{file}/x.md"), "x");
        let all = at(&folder, None);
        assert!(
            all.contains(&format!("specs/changes/other/{file}/ SPEC102")),
            "{file}: {all:?}"
        );
        // A design that is not read names no element id; a deltas.md that is not read does not.
        assert_eq!(has(&all, "SPEC182"), file == "deltas.md", "{file}: {all:?}");
    }
    // The rest of another change's folder stays out of the run.
    let stray = base.put("specs/changes/other/notes.md", "x");
    assert_eq!(at(&stray, None), Vec::<String>::new());
    assert_eq!(found(&stray), ["specs/changes/other/notes.md SPEC102"]);
}

#[test]
fn an_archived_design_is_read_for_its_used_element_ids_and_not_for_its_rules() {
    // Broken inside, but it is only read for the ids it uses: nothing else of it is a finding.
    let store = clean().put(
        "specs/archive/2027-01-15-old/design.md",
        "not a design\n### ARC-ORD-002 Used\n## Architecture Added\nAddresses: nonsense\n",
    );
    assert_eq!(found(&store), [format!("{DESIGN_PATH}:8 SPEC182")]);
    // A link or a large file there is its own finding and leaves SPEC182 undecided.
    for (node, rule) in [(Node::Link, "SPEC901"), (Node::TooLarge, "SPEC902")] {
        let unread = clean().node("specs/archive/2027-01-15-old/design.md", node);
        assert_eq!(
            found(&unread),
            [format!("specs/archive/2027-01-15-old/design.md {rule}")]
        );
    }
}

// ---- crafted input is read in linear time ----

fn within(store: &Memory) -> Vec<String> {
    found_within(store, 12)
}

#[test]
fn two_hundred_thousand_repeated_element_headings_are_read_in_linear_time() {
    let sections = format!(
        "## Architecture ADDED\n\n{}",
        "### ARC-ORD-002 Ledger\nRecords.\n".repeat(200_000)
    );
    let all = within(&with_sections(&sections));
    assert!(has(&all, "SPEC185"), "{}", all.len());
    let living = format!(
        "# orders architecture\n\n## Elements\n\n{}",
        "### ARC-ORD-001 Order store\nText.\n".repeat(200_000)
    );
    let all = within(&clean().put(ARCH_PATH, &living));
    assert!(has(&all, "SPEC181"), "{}", all.len());
}

#[test]
fn an_addresses_line_with_a_hundred_thousand_ids_is_read_in_linear_time() {
    let ids = (1..=100_000_u32)
        .map(|n| format!("REQ-ORD-{}", number(n)))
        .collect::<Vec<_>>()
        .join(", ");
    let prose = with_sections(&format!("## Risks\nAddresses: {ids}\n"));
    assert!(has(&within(&prose), "SPEC172"));
    let element = added(&format!(
        "### ARC-ORD-002 Ledger\nRecords.\nAddresses: {ids}\n"
    ));
    assert!(has(&within(&element), "SPEC175"));
    let living = clean().put(
        ARCH_PATH,
        &format!("# orders architecture\n\n## Elements\n\n### ARC-ORD-001 Order store\nText.\nAddresses: {ids}\n"),
    );
    assert!(has(&within(&living), "SPEC175"));
    // A hundred thousand positions that are not ids are one finding for the line.
    let broken = with_sections(&format!("## Risks\nAddresses: {}\n", "x, ".repeat(100_000)));
    let all = within(&broken);
    assert_eq!(all.iter().filter(|f| rule_of(f) == "SPEC110").count(), 1);
}

#[test]
fn many_addresses_lines_and_many_citations_of_one_id_are_read_in_linear_time() {
    let lines = "Addresses: REQ-ORD-002\n".repeat(200_000);
    let all = within(&with_sections(&format!("## Risks\n{lines}")));
    assert_eq!(all, Vec::<String>::new());
    let at_gate = at(
        &with_sections(&format!("## Risks\n{lines}")),
        Some(Gate::Design),
    );
    assert_eq!(at_gate, Vec::<String>::new());
}

#[test]
fn an_unclosed_fence_followed_by_many_headings_is_one_finding_and_the_headings_stay_hidden() {
    let sections = format!(
        "## Notes\n```\n{}",
        "## Architecture ADDED\n### ARC-ORD-002 Hidden\n".repeat(200_000)
    );
    let all = within(&with_sections(&sections));
    assert_eq!(all, [format!("{DESIGN_PATH}:7 SPEC171")]);
}

#[test]
fn fences_that_an_element_block_opens_and_never_closes_are_read_in_linear_time() {
    let sections = format!(
        "## Architecture ADDED\n\n### ARC-ORD-002 A\nText.\n{}",
        "```\n### ARC-ORD-003 B\n".repeat(100_000)
    );
    let all = within(&with_sections(&sections));
    assert!(has(&all, "SPEC180"), "{}", all.len());
    let living = format!(
        "# orders architecture\n\n## Elements\n\n### ARC-ORD-001 A\nText.\n{}",
        "```\n### ARC-ORD-003 B\n".repeat(100_000)
    );
    assert!(has(&within(&clean().put(ARCH_PATH, &living)), "SPEC180"));
}

#[test]
fn many_architecture_headings_and_many_prose_element_headings_are_read_in_linear_time() {
    let many = "## Architecture ADDED\n\n".repeat(100_000);
    assert!(has(&within(&with_sections(&many)), "SPEC171"));
    let prose = format!("## Notes\n{}", "### ARC-ORD-009 Stray\n".repeat(200_000));
    assert!(has(&within(&with_sections(&prose)), "SPEC171"));
    let elements = format!(
        "# orders architecture\n\n{}",
        "## Elements\n\n### ARC-ORD-001 A\nText.\n".repeat(100_000)
    );
    assert!(has(&within(&clean().put(ARCH_PATH, &elements)), "SPEC180"));
}

#[test]
fn many_board_lines_in_a_deltas_file_are_read_in_linear_time() {
    let deltas = FAST_DELTAS.replace("Board: TASK-7.\n", &"Board: TASK-7.\n".repeat(200_000));
    let all = within(&fast().put(DELTAS_PATH, &deltas));
    assert!(has(&all, "SPEC130"));
    assert_eq!(all.iter().filter(|f| rule_of(f) == "SPEC130").count(), 1);
}

#[test]
fn many_open_changes_with_designs_are_compared_in_time_that_does_not_grow_with_their_square() {
    let store = (0..3_000_u32).fold(clean(), |store, change| {
        let id = number(1_001_u32.saturating_add(change));
        store
            .put(
                &format!("specs/changes/c{change}/design.md"),
                &format!(
                    "# c{change} design\n\n## Architecture ADDED\n\n### ARC-ORD-{id} Item\nText.\n"
                ),
            )
            .put(
                &format!("specs/changes/c{change}/deltas.md"),
                &super::deltas_of(
                    [super::added_block(
                        1_001_u32.saturating_add(change.saturating_mul(2)),
                    )]
                    .into_iter(),
                    "ADDED",
                )
                .replace("# change deltas", &format!("# c{change} deltas")),
            )
    });
    let all = found_within(&store, 12);
    assert!(!has(&all, "SPEC182"), "{}", all.len());
}

#[test]
fn many_modified_elements_are_looked_up_in_the_living_architecture_in_time_that_does_not_grow_with_their_square()
 {
    let living = (1_001_u32..13_001).fold(String::new(), |text, n| {
        text + &format!("### ARC-ORD-{n} Item\nText.\n\n")
    });
    let modified = (1_001_u32..13_001).fold(String::new(), |text, n| {
        text + &format!("### ARC-ORD-{n} Item\nBased on: {COMMIT}\nWas: x\nKeeps.\n\n")
    });
    let store = clean()
        .put(
            ARCH_PATH,
            &format!("# orders architecture\n\n## Elements\n\n{living}"),
        )
        .put(
            DESIGN_PATH,
            &format!("# refunds design\n\n## Notes\nAddresses: REQ-ORD-002\n\n## Architecture MODIFIED\n\n{modified}"),
        );
    let all = found_within(&store, 12);
    assert!(!has(&all, "SPEC184"), "{}", all.len());
}

// ---- a halted walk decides no absence ----

/// The findings of a run limited to `refunds` at the design gate; a run that cannot name the
/// change, because the walk stopped before it, has none.
fn at_design_gate_or_nothing(store: &Memory) -> Vec<String> {
    let mut source = store.clone();
    lint(&mut source, &options(Some(Gate::Design))).map_or_else(
        |_| Vec::new(),
        |report| {
            report
                .findings()
                .iter()
                .map(|finding| match finding.line() {
                    Some(line) => {
                        format!("{}:{} {}", finding.path(), line, finding.rule().as_str())
                    }
                    None => format!("{} {}", finding.path(), finding.rule().as_str()),
                })
                .collect()
        },
    )
}

/// The runs over stores whose entry limit is crossed near the folder of `refunds`, which holds
/// `design.md`: with the filler in a change folder listed before it, and with the filler as
/// entries of `specs/changes/` itself.
fn crossed_near_the_change() -> Vec<Vec<String>> {
    (9_985_u32..=10_000)
        .flat_map(|filler| {
            [
                |at: u32| format!("specs/changes/aaa/f{at:05}.md"),
                |at: u32| format!("specs/changes/f{at:05}.md"),
            ]
            .map(|path| {
                let store = (0..filler).fold(clean(), |store, at| {
                    store.node(&path(at), Node::File(String::new()))
                });
                at_design_gate_or_nothing(&store)
            })
        })
        .collect()
}

/// SPEC170 reads the absence of `design.md`, SPEC136 the absence of `proposal.md`. A walk that
/// stopped while it listed the change's folder, or the folder of the changes, never looked there,
/// so no absence is known (spec §9.6 "Read limits").
#[test]
fn a_walk_that_stops_near_a_change_folder_that_holds_design_md_does_not_say_it_is_missing() {
    let crossed = crossed_near_the_change();
    assert!(
        crossed
            .iter()
            .any(|all| all.contains(&"specs/ SPEC904".to_owned())),
        "the entry limit is crossed in the sweep"
    );
    for all in &crossed {
        assert!(!has(all, "SPEC170"), "{all:?}");
        assert!(!has(all, "SPEC136"), "{all:?}");
    }
}

// ---- the findings kept do not grow with what one line holds ----

/// At most one finding per rule per citation line is made, so what is kept does not grow with
/// the ids one line holds (spec §9.6 "Findings").
#[test]
fn one_addresses_line_makes_one_finding_for_each_rule_however_many_ids_it_holds() {
    let ids = (1_001..=3_000_u32)
        .map(|n| format!("REQ-ORD-{n}"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut source = with_sections(&format!(
        "## Risks\nAddresses: {ids}\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nText.\nAddresses: {ids}\n"
    ))
    .put(
        ARCH_PATH,
        &format!("# orders architecture\n\n## Elements\n\n### ARC-ORD-001 Order store\nText.\nAddresses: {ids}\n"),
    );
    let surveyed = survey(&mut source, false).expect("surveyed");
    let kept = compare(&surveyed.store);
    let count = |rule: &str| {
        kept.iter()
            .filter(|finding| finding.rule().as_str() == rule)
            .count()
    };
    assert_eq!((count("SPEC172"), count("SPEC175")), (1, 2));
}

// ---- doubling the input at most triples the time ----

/// The shortest of three runs of `work`, in time.
pub(super) fn best_of_three(work: impl Fn()) -> std::time::Duration {
    best_of(3, work)
}

/// The shortest of `runs` runs of `work`, in time.
#[expect(
    clippy::disallowed_methods,
    reason = "a test of a time bound reads the clock; the rules themselves never do"
)]
pub(super) fn best_of(runs: u32, work: impl Fn()) -> std::time::Duration {
    (0..runs)
        .map(|_| {
            let start = std::time::Instant::now();
            work();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

/// The time of the whole run over `store`: the walk, the parsers and the rules.
fn run_time(store: &Memory) -> std::time::Duration {
    best_of_three(|| drop(found(store)))
}

/// The time of the rules that compare files, over the models the walk kept. The walk is left out
/// because the in-memory store lists a folder by scanning all its entries, which is its own cost.
fn rules_time(store: &Memory) -> std::time::Duration {
    let mut source = store.clone();
    let surveyed = survey(&mut source, false).expect("surveyed");
    best_of_three(|| drop(compare(&surveyed.store)))
}

/// Builds the case at `size` and at four times `size`, and asks that four times the input costs
/// less than eight times the time: linear work gives about four, a walk of the store for each
/// element sixteen. The wide gap keeps a loaded machine running tests side by side from failing a
/// linear run.
pub(super) fn growth_is_linear(
    build: impl Fn(u32) -> Memory,
    size: u32,
    time: impl Fn(&Memory) -> std::time::Duration,
) {
    let floor = std::time::Duration::from_millis(15);
    let small = time(&build(size)).max(floor);
    let large = time(&build(size.saturating_mul(4)));
    assert!(
        large < small * 8,
        "{size}: {small:?}, four times that: {large:?}"
    );
}

/// The B1 shape: many context folders that hold only a `.gitkeep`, one design with many distinct
/// ADDED elements, and no README.
fn many_contexts_and_elements(size: u32) -> Memory {
    let folders = (0..size).fold(clean().without("specs/README.md"), |store, context| {
        store.node(
            &format!("specs/ctx-{context}/.gitkeep"),
            Node::File(String::new()),
        )
    });
    let elements = (0..size.saturating_mul(10)).fold(String::new(), |text, n| {
        text + &format!(
            "### ARC-ORD-{} Item\nText.\n\n",
            number(n.saturating_add(1_000))
        )
    });
    folders.put(
        DESIGN_PATH,
        &format!("# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n## Architecture ADDED\n\n{elements}"),
    )
}

#[test]
fn four_times_the_contexts_and_design_elements_take_less_than_eight_times_the_time() {
    growth_is_linear(many_contexts_and_elements, 1_000, rules_time);
}

fn many_changes_with_designs(size: u32) -> Memory {
    (0..size).fold(clean(), |store, change| {
        let id = number(1_001_u32.saturating_add(change));
        store
            .put(
                &format!("specs/changes/c{change}/design.md"),
                &format!(
                    "# c{change} design\n\n## Architecture ADDED\n\n### ARC-ORD-{id} Item\nText.\n"
                ),
            )
            .put(
                &format!("specs/changes/c{change}/deltas.md"),
                &super::deltas_of(
                    [super::added_block(
                        1_001_u32.saturating_add(change.saturating_mul(2)),
                    )]
                    .into_iter(),
                    "ADDED",
                )
                .replace("# change deltas", &format!("# c{change} deltas")),
            )
    })
}

#[test]
fn four_times_the_open_changes_with_designs_take_less_than_eight_times_the_time() {
    growth_is_linear(many_changes_with_designs, 750, rules_time);
}

fn one_line_of_many_ids(size: u32) -> Memory {
    let ids = (1..=size)
        .map(|n| format!("REQ-ORD-{}", number(n)))
        .collect::<Vec<_>>()
        .join(", ");
    with_sections(&format!(
        "## Risks\nAddresses: {ids}\n\n## Architecture ADDED\n\n### ARC-ORD-002 Ledger\nText.\nAddresses: {ids}\n"
    ))
}

#[test]
fn four_times_the_ids_of_one_addresses_line_take_less_than_eight_times_the_time() {
    growth_is_linear(one_line_of_many_ids, 40_000, run_time);
}

/// Spec §9.6 "Gates", "Read limits": a `deltas.md` that was not read, in a change without
/// `proposal.md`, leaves the lane open: neither SPEC136 nor SPEC170 is decided.
#[test]
fn spec136_and_spec170_stay_undecided_when_deltas_md_is_unread_and_there_is_no_proposal() {
    for node in [Node::TooLarge, Node::NotUtf8, Node::Link] {
        let store = clean()
            .without(PROPOSAL_PATH)
            .without(DESIGN_PATH)
            .node(DELTAS_PATH, node);
        let all = at(&store, Some(Gate::Design));
        assert!(!has(&all, "SPEC136"), "{all:?}");
        assert!(!has(&all, "SPEC170"), "{all:?}");
    }
}
