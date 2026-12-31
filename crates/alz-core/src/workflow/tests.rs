//! Tests of the workflow section (spec §7.15): each field rule of "The section" refused by key
//! path and never with its value, the defaults, the merge across layers (tightening, overrides,
//! locks), the two parts, the generated Workflow section and the report of `alz doctor`.

use crate::diagnostic::Diagnostics;
use crate::layer::{LayerMeta, LayerName};
use crate::merge::Origin;
use crate::stack::Manifest;
use crate::workflow::{
    EffectiveWorkflow, Gate, GateDeclaration, Measure, Setting, WorkflowDeclaration,
};
use crate::yaml::{Node, YamlText, parse};

const HEAD: &str = "name: personal\nkind: personal\nvisibility: public\n";

fn tree(document: &str) -> Node {
    let text = YamlText::from_bytes(document.as_bytes()).expect("the test document is text");
    parse(&text).expect("the test document is YAML")
}

/// The `layer.yaml` of a layer with the workflow section `body`, indented under the key.
fn layer_yaml(name: &str, body: &str) -> String {
    let indented = body
        .lines()
        .map(|line| ["  ", line, "\n"].concat())
        .collect::<String>();
    format!("name: {name}\nkind: personal\nvisibility: public\nworkflow:\n{indented}")
}

fn declaration(body: &str) -> WorkflowDeclaration {
    LayerMeta::from_yaml(&tree(&layer_yaml("personal", body)))
        .expect("a valid layer")
        .workflow()
        .cloned()
        .expect("a workflow section")
}

/// The messages of the schema errors of the section.
fn errors(body: &str) -> Vec<String> {
    LayerMeta::from_yaml(&tree(&layer_yaml("personal", body)))
        .err()
        .map_or_else(Vec::new, |errors| {
            errors
                .iter()
                .map(|error| error.message().to_string())
                .collect()
        })
}

fn origin(name: &str) -> Origin {
    Origin::in_test(LayerName::try_from(name).expect("a layer name"))
}

/// The workflow of the layers, each (name, section body), in stack order, and what merging said.
fn merged(layers: &[(&str, &str)]) -> (EffectiveWorkflow, Vec<String>) {
    let (state, found) = layers.iter().fold(
        (EffectiveWorkflow::default(), Diagnostics::new()),
        |(state, found), (name, body)| {
            let (state, more) = state.absorb(&origin(name), &declaration(body));
            (state, found.merge(more))
        },
    );
    (state, found.iter().map(ToString::to_string).collect())
}

fn owner(state: &EffectiveWorkflow, gate: Gate) -> bool {
    state.gate(gate).expect("a gate").owner()
}

fn coverage(state: &EffectiveWorkflow, gate: Gate, measure: Measure) -> u8 {
    state
        .gate(gate)
        .expect("a gate")
        .coverage()
        .find(|(found, _)| *found == measure)
        .expect("a measure the gate takes")
        .1
        .get()
}

fn agents(state: &EffectiveWorkflow, gate: Gate) -> Vec<&str> {
    state
        .gate(gate)
        .expect("a gate")
        .agents()
        .iter()
        .map(crate::item::AgentName::as_str)
        .collect()
}

const EVERY_FIELD: &str = "gates:
  sources:  { agents: [designer, domain-expert] }
  spec:     { agents: [domain-expert], checks: [spec-review, domain-review], owner: true }
  design:
    agents: [architect]
    checks: [architect-review, security-reviewer, domain-review]
    owner: true
  contract: { agents: [api-architect], checks: [api-review] }
  plan:     { agents: [engineering-manager], owner: true, coverage: { tasks: 100 } }
  build:    { agents: [backend-engineer, frontend-engineer] }
  verify:
    agents: [qa-engineer]
    coverage: { tasks: 100, tests: 100, operations: 100, journeys: 100, scenarios: 100 }
  release:  { agents: [release-engineer, domain-expert] }
hidden_scenarios:
  readers: [qa-engineer]
  main_session: false
edits: warn
locked:
  - gates.spec.owner
  - gates.spec.checks
  - gates.design.owner
  - gates.design.checks
  - gates.plan.owner
  - hidden_scenarios
overrides:
  - key: gates.verify.coverage.journeys
    reason: the client publishes no executable journeys yet";

// ---- the section: field rules ----

#[test]
fn the_example_of_the_spec_with_every_field_is_read() {
    let section = declaration(EVERY_FIELD);
    assert!(section.sets_gates_part());
    assert_eq!(section.locked().len(), 6);
    assert_eq!(
        section.gate(Gate::Design).and_then(GateDeclaration::owner),
        Some(true)
    );
    assert_eq!(section.overrides().len(), 1);
    assert_eq!(
        section.edits().map(crate::workflow::Edits::id),
        Some("warn")
    );
}

#[test]
fn a_null_section_and_a_null_field_count_as_absent() {
    assert!(
        LayerMeta::from_yaml(&tree(&format!("{HEAD}workflow:\n")))
            .expect("valid")
            .workflow()
            .is_none()
    );
    assert!(!declaration("edits:\ngates:\n").sets_gates_part());
}

#[test]
fn a_workflow_that_is_not_a_mapping_is_refused_by_key_path() {
    let found = LayerMeta::from_yaml(&tree(&format!("{HEAD}workflow: [a]\n")))
        .expect_err("refused")
        .iter()
        .map(|error| error.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(found, ["workflow must be a mapping"]);
}

#[test]
fn an_unknown_field_gate_or_measure_is_refused_as_a_quoted_key() {
    assert_eq!(errors("bogus: 1"), ["unknown field 'bogus' in workflow"]);
    assert_eq!(
        errors("gates:\n  deploy: {}"),
        ["unknown field 'deploy' in workflow.gates"]
    );
    assert_eq!(
        errors("gates:\n  spec: { owners: true }"),
        ["unknown field 'owners' in workflow.gates.spec"]
    );
    assert_eq!(
        errors("gates:\n  plan: { coverage: { tests: 50 } }"),
        ["unknown field 'tests' in workflow.gates.plan.coverage"]
    );
    assert_eq!(
        errors("gates:\n  spec: { coverage: { tasks: 50 } }"),
        ["unknown field 'tasks' in workflow.gates.spec.coverage"]
    );
    assert_eq!(
        errors("hidden_scenarios: { readers: [], reader: [] }"),
        ["unknown field 'reader' in workflow.hidden_scenarios"]
    );
}

#[test]
fn a_threshold_is_a_whole_number_from_0_to_100_and_a_whole_float_counts() {
    let plan = |value: &str| format!("gates:\n  plan: {{ coverage: {{ tasks: {value} }} }}");
    let tasks = |value: &str| {
        declaration(&plan(value))
            .gate(Gate::Plan)
            .and_then(|gate| gate.coverage().get(&Measure::Tasks).copied())
            .map(crate::workflow::Percent::get)
    };
    assert_eq!(tasks("0"), Some(0));
    assert_eq!(tasks("100"), Some(100));
    assert_eq!(tasks("80.0"), Some(80));
    assert_eq!(tasks("1e2"), Some(100));
    let range = ["workflow.gates.plan.coverage.tasks must be a whole number from 0 to 100"];
    assert_eq!(errors(&plan("101")), range);
    assert_eq!(errors(&plan("-1")), range);
    let whole = ["workflow.gates.plan.coverage.tasks must be a whole number"];
    assert_eq!(errors(&plan("99.5")), whole);
    assert_eq!(errors(&plan("high")), whole);
}

#[test]
fn owner_and_main_session_are_booleans_and_edits_is_off_warn_or_block() {
    assert_eq!(
        errors("gates:\n  spec: { owner: yes-please }"),
        ["workflow.gates.spec.owner must be true or false"]
    );
    assert_eq!(
        errors("hidden_scenarios: { main_session: 1 }"),
        ["workflow.hidden_scenarios.main_session must be true or false"]
    );
    assert_eq!(
        errors("edits: stop"),
        ["workflow.edits must be off, warn or block"]
    );
    for edits in ["off", "warn", "block"] {
        assert!(declaration(&format!("edits: {edits}")).edits().is_some());
    }
}

#[test]
fn an_agent_list_has_at_most_32_names_that_are_agent_names_in_every_form() {
    let names = |count: usize| {
        (0..count)
            .map(|number| format!("agent-{number}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    assert_eq!(
        errors(&format!("gates:\n  build: {{ agents: [{}] }}", names(32))),
        Vec::<String>::new()
    );
    assert_eq!(
        errors(&format!("gates:\n  build: {{ agents: [{}] }}", names(33))),
        ["workflow.gates.build.agents must hold at most 32 entries"]
    );
    assert_eq!(
        errors(&format!(
            "gates:\n  build: {{ checks: \"+[{}]\" }}",
            names(33)
        )),
        ["workflow.gates.build.checks must hold at most 32 entries"]
    );
    assert_eq!(
        errors("hidden_scenarios: { readers: [Not_An_Agent] }"),
        [
            "workflow.hidden_scenarios.readers[0] must be kebab-case: lower-case letters and digits in groups joined by '-'"
        ]
    );
    assert_eq!(
        errors("gates:\n  build: { agents: \"add [x]\" }"),
        ["workflow.gates.build.agents must be a list, or edits written +[..], -[..] and [..]"]
    );
    for form in ["+[a-b]", "-[a-b]", "[a-b]", "+[a-b] -[c-d]"] {
        assert!(
            errors(&format!("gates:\n  build: {{ agents: \"{form}\" }}")).is_empty(),
            "{form}"
        );
    }
}

#[test]
fn locked_and_overrides_take_key_paths_of_settings_and_the_start_of_one_for_locked() {
    let locked = |path: &str| declaration(&format!("locked: [\"{path}\"]")).locked().len();
    for path in [
        "gates",
        "gates.spec",
        "gates.spec.owner",
        "gates.verify.coverage",
        "gates.verify.coverage.scenarios",
        "hidden_scenarios",
        "hidden_scenarios.readers",
        "edits",
    ] {
        assert_eq!(locked(path), 1, "{path}");
    }
    assert_eq!(
        errors("locked: [gates.plan.coverage.tests]"),
        [
            "workflow.locked[0] must name a setting, or the start of one such as gates.spec or hidden_scenarios (see the key paths of overrides)"
        ]
    );
    for path in [
        "gates.deploy",
        "gates.spec.owner.x",
        "edits.warn",
        "owner",
        "",
    ] {
        assert_eq!(errors(&format!("locked: [\"{path}\"]")).len(), 1, "{path}");
    }
    let key_rule = "workflow.overrides[0].key must name one setting: gates.<gate>.agents, gates.<gate>.checks, gates.<gate>.owner, gates.<gate>.coverage.<measure> for a measure the gate takes, hidden_scenarios.readers, hidden_scenarios.main_session or edits";
    assert_eq!(
        errors("overrides:\n  - key: gates.spec\n    reason: why"),
        [key_rule]
    );
    assert_eq!(
        errors("overrides:\n  - key: gates.spec.owner"),
        ["workflow.overrides[0].reason is required"]
    );
    assert_eq!(
        errors("overrides:\n  - reason: why"),
        ["workflow.overrides[0].key is required"]
    );
    assert_eq!(
        errors("overrides:\n  - key: edits\n    reason: a\n  - key: edits\n    reason: b"),
        [
            "workflow.overrides[1].key must not repeat a key path that an earlier entry of overrides names"
        ]
    );
}

#[test]
fn a_reason_is_plain_text_of_1_to_500_characters() {
    let reason = |text: &str| {
        errors(&format!(
            "overrides:\n  - key: edits\n    reason: \"{text}\""
        ))
    };
    let rule = "workflow.overrides[0].reason must be text of 1 to 500 characters that is not blank, with no control or format character";
    assert_eq!(reason("   "), [rule]);
    assert_eq!(reason(&"x".repeat(501)), [rule]);
    let zero_width = format!("zero{}width", char::from_u32(0x200B).expect("a scalar"));
    assert_eq!(reason(&zero_width), [rule]);
    assert_eq!(reason(&"x".repeat(500)), Vec::<String>::new());
}

#[test]
fn locked_and_overrides_hold_at_most_64_entries() {
    let paths = vec!["edits"; 65].join(", ");
    assert_eq!(
        errors(&format!("locked: [{paths}]")),
        ["workflow.locked must hold at most 64 entries"]
    );
    let entries = (0..65)
        .map(|_| "  - key: edits\n    reason: r\n")
        .collect::<String>();
    assert_eq!(
        errors(&format!("overrides:\n{entries}")),
        ["workflow.overrides must hold at most 64 entries"]
    );
}

#[test]
fn the_review_key_is_refused_by_key_path_until_its_schema_is_read() {
    assert_eq!(
        errors("review:\n  unit: parent"),
        [
            "workflow.review is not read by this version of alz: the schema of the review key is not built yet"
        ]
    );
}

#[test]
fn no_error_prints_a_value_of_the_file() {
    let secret = "zz-secret-value";
    let documents = [
        format!("edits: {secret}"),
        format!("gates:\n  plan: {{ coverage: {{ tasks: {secret} }} }}"),
        format!("gates:\n  spec: {{ owner: {secret} }}"),
        format!("locked: [{secret}]"),
        format!("overrides:\n  - key: {secret}\n    reason: x"),
        format!("hidden_scenarios: {{ readers: [{secret}-Bad] }}"),
    ];
    for body in &documents {
        let printed = errors(body).join("\n");
        assert!(!printed.is_empty(), "{body}");
        assert!(!printed.contains(secret), "{printed}");
    }
}

#[test]
fn the_stack_manifest_does_not_take_a_workflow_section() {
    let manifest = tree("stack:\n  - source: path:./.layer\nworkflow:\n  edits: warn\n");
    let found = Manifest::from_yaml(&manifest)
        .err()
        .map_or_else(Vec::new, |errors| {
            errors
                .iter()
                .map(|error| error.message().to_string())
                .collect::<Vec<_>>()
        });
    assert_eq!(found, ["unknown field 'workflow'"]);
}

// ---- defaults and merging ----

#[test]
fn a_key_no_layer_sets_has_its_default() {
    let state = EffectiveWorkflow::default();
    assert!(!state.gates_take_effect());
    for gate in Gate::ALL {
        let cells = state.gate(gate).expect("every gate");
        assert_eq!(
            cells.owner(),
            matches!(gate, Gate::Spec | Gate::Design | Gate::Plan),
            "{gate:?}"
        );
        assert_eq!(cells.agents(), []);
        assert_eq!(cells.checks(), []);
        assert!(cells.coverage().all(|(_, percent)| percent.get() == 100));
    }
    assert_eq!(
        Gate::ALL
            .into_iter()
            .map(|gate| gate.measures().len())
            .collect::<Vec<_>>(),
        [0, 0, 0, 0, 1, 0, 5, 0]
    );
    assert_eq!(state.readers(), []);
    assert!(!state.main_session_reads());
    assert_eq!(state.edits().id(), "warn");
}

#[test]
fn the_first_layer_to_set_a_key_may_weaken_a_default_without_an_override() {
    let (state, found) = merged(&[(
        "personal",
        "gates:\n  spec: { owner: false }\n  verify: { coverage: { journeys: 50 } }\nedits: off",
    )]);
    assert!(found.is_empty(), "{found:?}");
    assert!(!owner(&state, Gate::Spec));
    assert_eq!(coverage(&state, Gate::Verify, Measure::Journeys), 50);
    assert_eq!(state.edits().id(), "off");
}

#[test]
fn a_later_layer_may_tighten_or_repeat_a_key_without_an_override() {
    let (state, found) = merged(&[
        (
            "personal",
            "gates:\n  contract: { owner: false, agents: [api-architect] }\n  verify: { coverage: { tests: 60 } }\nhidden_scenarios: { readers: [qa-engineer, other-agent], main_session: true }\nedits: warn",
        ),
        (
            "client",
            "gates:\n  contract: { owner: true, agents: \"+[extra-agent]\" }\n  verify: { coverage: { tests: 90 } }\nhidden_scenarios: { readers: \"-[other-agent]\", main_session: false }\nedits: block",
        ),
        (
            "repo",
            "edits: block\ngates:\n  verify: { coverage: { tests: 90 } }",
        ),
    ]);
    assert!(found.is_empty(), "{found:?}");
    assert!(owner(&state, Gate::Contract));
    assert_eq!(
        agents(&state, Gate::Contract),
        ["api-architect", "extra-agent"]
    );
    assert_eq!(coverage(&state, Gate::Verify, Measure::Tests), 90);
    assert_eq!(
        state
            .readers()
            .iter()
            .map(crate::item::AgentName::as_str)
            .collect::<Vec<_>>(),
        ["qa-engineer"]
    );
    assert!(!state.main_session_reads());
    assert_eq!(state.edits().id(), "block");
}

#[test]
fn a_later_layer_repeating_a_value_keeps_the_earlier_setter() {
    let (state, found) = merged(&[
        (
            "client",
            "gates:\n  verify: { coverage: { tests: 90 }, agents: [qa-engineer] }\nhidden_scenarios: { main_session: false }\nedits: block",
        ),
        (
            "repo",
            "gates:\n  verify: { coverage: { tests: 90 }, agents: [qa-engineer] }\nhidden_scenarios: { main_session: false }\nedits: block",
        ),
    ]);
    assert!(found.is_empty(), "{found:?}");
    let client = origin("client");
    for setting in [
        Setting::Coverage(Gate::Verify, Measure::Tests),
        Setting::Agents(Gate::Verify),
        Setting::MainSession,
        Setting::Edits,
    ] {
        assert_eq!(state.set_by(setting), Some(&client), "{}", setting.path());
    }
}

#[test]
fn a_later_layer_listing_the_same_agents_in_another_order_keeps_the_earlier_order_and_setter() {
    let (state, found) = merged(&[
        (
            "client",
            "gates:\n  build: { agents: [backend-engineer, frontend-engineer] }",
        ),
        (
            "repo",
            "gates:\n  build: { agents: [frontend-engineer, backend-engineer] }",
        ),
    ]);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(
        agents(&state, Gate::Build),
        ["backend-engineer", "frontend-engineer"]
    );
    assert_eq!(
        state.set_by(Setting::Agents(Gate::Build)),
        Some(&origin("client"))
    );
}

#[test]
fn a_first_layer_that_weakens_a_default_and_lists_an_override_gets_the_stale_override_warning() {
    let (state, found) = merged(&[(
        "personal",
        "gates:\n  spec: { owner: false }\noverrides:\n  - key: gates.spec.owner\n    reason: nothing earlier set it",
    )]);
    assert_eq!(
        found,
        [
            "warning [workflow] personal:layer.yaml: overrides[0] changes nothing an earlier layer set; remove it"
        ]
    );
    assert!(!owner(&state, Gate::Spec));
}

#[test]
fn a_looser_value_without_an_override_is_the_error_workflow_naming_both_layers_and_the_key() {
    let (state, found) = merged(&[
        ("personal", "gates:\n  spec: { owner: true }"),
        ("client", "gates:\n  spec: { owner: false }"),
    ]);
    assert_eq!(
        found,
        [
            "error [workflow] client:layer.yaml: layer 'client' weakens gates.spec.owner, which layer 'personal' set; list it in workflow.overrides with a reason"
        ]
    );
    assert!(owner(&state, Gate::Spec), "the value is not changed");
}

#[test]
fn every_kind_of_weakening_needs_an_override() {
    let weaker = [
        (
            "gates:\n  spec: { owner: true }",
            "gates:\n  spec: { owner: false }",
            "gates.spec.owner",
        ),
        (
            "gates:\n  plan: { coverage: { tasks: 90 } }",
            "gates:\n  plan: { coverage: { tasks: 80 } }",
            "gates.plan.coverage.tasks",
        ),
        (
            "gates:\n  build: { agents: [a-one, b-two] }",
            "gates:\n  build: { agents: \"-[b-two]\" }",
            "gates.build.agents",
        ),
        (
            "gates:\n  build: { checks: [a-one] }",
            "gates:\n  build: { checks: [c-three] }",
            "gates.build.checks",
        ),
        (
            "hidden_scenarios: { readers: [a-one] }",
            "hidden_scenarios: { readers: \"+[b-two]\" }",
            "hidden_scenarios.readers",
        ),
        (
            "hidden_scenarios: { main_session: false }",
            "hidden_scenarios: { main_session: true }",
            "hidden_scenarios.main_session",
        ),
        ("edits: block", "edits: warn", "edits"),
    ];
    for (first, second, key) in weaker {
        let (_, found) = merged(&[("personal", first), ("client", second)]);
        assert_eq!(found.len(), 1, "{key}: {found:?}");
        assert!(
            found[0].starts_with("error [workflow] client:layer.yaml:"),
            "{found:?}"
        );
        assert!(found[0].contains(&format!("weakens {key},")), "{found:?}");
        let listed = format!("{second}\noverrides:\n  - key: {key}\n    reason: a reason");
        let (_, found) = merged(&[("personal", first), ("client", &listed)]);
        assert_eq!(
            found,
            [format!(
                "warning [workflow] client:layer.yaml: override: layer 'client' weakens {key}, which layer 'personal' set"
            )],
            "{key}"
        );
    }
}

#[test]
fn an_override_changes_the_value_and_nothing_prints_its_reason() {
    let (state, found) = merged(&[
        (
            "personal",
            "gates:\n  verify: { coverage: { journeys: 100 } }",
        ),
        (
            "repo",
            "gates:\n  verify: { coverage: { journeys: 40 } }\noverrides:\n  - key: gates.verify.coverage.journeys\n    reason: SECRET-REASON",
        ),
    ]);
    assert_eq!(coverage(&state, Gate::Verify, Measure::Journeys), 40);
    assert!(found.iter().all(|line| !line.contains("SECRET-REASON")));
    assert!(
        state
            .report_lines()
            .iter()
            .all(|line| !line.contains("SECRET-REASON"))
    );
    assert!(
        state
            .report_lines()
            .contains(&"  override: gates.verify.coverage.journeys (layer repo)".to_owned())
    );
}

#[test]
fn an_override_entry_that_weakens_nothing_an_earlier_layer_set_is_a_warning() {
    let (_, found) = merged(&[
        ("personal", "gates:\n  spec: { owner: true }"),
        (
            "client",
            "gates:\n  spec: { owner: true }\n  build: { agents: [a-one] }\noverrides:\n  - key: gates.spec.owner\n    reason: not needed\n  - key: gates.build.agents\n    reason: first to set it\n  - key: edits\n    reason: not set at all",
        ),
    ]);
    assert_eq!(
        found,
        [
            "warning [workflow] client:layer.yaml: overrides[0] changes nothing an earlier layer set; remove it",
            "warning [workflow] client:layer.yaml: overrides[1] changes nothing an earlier layer set; remove it",
            "warning [workflow] client:layer.yaml: overrides[2] changes nothing an earlier layer set; remove it",
        ]
    );
}

#[test]
fn a_locked_key_can_only_be_tightened_override_or_not() {
    let personal = "gates:\n  spec: { owner: true }\nhidden_scenarios: { readers: [qa-engineer] }\nlocked: [gates.spec.owner, hidden_scenarios]";
    let (_, found) = merged(&[
        ("personal", personal),
        (
            "client",
            "gates:\n  spec: { owner: false }\nhidden_scenarios: { readers: \"+[extra-agent]\" }\noverrides:\n  - key: gates.spec.owner\n    reason: please\n  - key: hidden_scenarios.readers\n    reason: please",
        ),
    ]);
    assert_eq!(
        found,
        [
            "error [workflow] client:layer.yaml: layer 'client' cannot change gates.spec.owner: layer 'personal' locked it, and a locked key can only be tightened",
            "error [workflow] client:layer.yaml: layer 'client' cannot change hidden_scenarios.readers: layer 'personal' locked it, and a locked key can only be tightened",
        ]
    );
    let (state, found) = merged(&[
        ("personal", personal),
        ("client", "hidden_scenarios: { readers: [] }"),
        ("repo", "gates:\n  spec: { owner: true }"),
    ]);
    assert!(found.is_empty(), "{found:?}");
    assert_eq!(state.readers(), []);
}

#[test]
fn locking_the_prefix_hidden_scenarios_makes_the_main_session_a_lock_error_for_a_later_layer() {
    let (state, found) = merged(&[
        (
            "personal",
            "hidden_scenarios: { readers: [qa-engineer] }\nlocked: [hidden_scenarios]",
        ),
        ("repo", "hidden_scenarios: { main_session: true }"),
    ]);
    assert_eq!(
        found,
        [
            "error [workflow] repo:layer.yaml: layer 'repo' cannot change hidden_scenarios.main_session: layer 'personal' locked it, and a locked key can only be tightened"
        ]
    );
    assert!(!state.main_session_reads());
    let (_, only_readers) = merged(&[
        ("personal", "locked: [hidden_scenarios.readers]"),
        ("repo", "hidden_scenarios: { main_session: true }"),
    ]);
    assert_eq!(
        only_readers,
        Vec::<String>::new(),
        "a lock of the readers alone leaves the main session open"
    );
}

#[test]
fn a_lock_on_a_key_no_layer_set_binds_the_default_and_the_locks_of_all_layers_add_up() {
    let (_, found) = merged(&[
        ("personal", "locked: [gates.plan.owner]"),
        ("client", "locked: [edits]"),
        ("repo", "gates:\n  plan: { owner: false }\nedits: off"),
    ]);
    assert_eq!(
        found,
        [
            "error [workflow] repo:layer.yaml: layer 'repo' cannot change gates.plan.owner: layer 'personal' locked it, and a locked key can only be tightened",
            "error [workflow] repo:layer.yaml: layer 'repo' cannot change edits: layer 'client' locked it, and a locked key can only be tightened",
        ]
    );
    let (state, found) = merged(&[
        ("personal", "locked: [gates.plan.owner]"),
        (
            "repo",
            "gates:\n  plan: { owner: true }\n  build: { owner: false }",
        ),
    ]);
    assert!(found.is_empty(), "{found:?}");
    assert!(owner(&state, Gate::Plan) && !owner(&state, Gate::Build));
    assert_eq!(
        state
            .locked_by(Setting::Owner(Gate::Plan))
            .map(|origin| origin.layer().as_str()),
        Some("personal")
    );
}

#[test]
fn a_layer_does_not_lock_its_own_keys_against_itself() {
    let (state, found) = merged(&[(
        "personal",
        "gates:\n  spec: { owner: false }\nlocked: [gates.spec.owner]",
    )]);
    assert!(found.is_empty(), "{found:?}");
    assert!(!owner(&state, Gate::Spec));
}

#[test]
fn the_gates_part_takes_effect_only_when_a_layer_sets_one_of_its_keys() {
    let (only_locks, _) = merged(&[("personal", "locked: [edits]")]);
    assert!(!only_locks.gates_take_effect());
    assert!(only_locks.section().is_none());
    assert_eq!(only_locks.report_lines(), Vec::<String>::new());
    let (set, _) = merged(&[("personal", "edits: warn")]);
    assert!(set.gates_take_effect());
    assert!(set.section().is_some());
    assert_eq!(set.contributors().len(), 1);
}

#[test]
fn merging_the_same_layers_twice_gives_the_same_value_and_the_same_bytes() {
    let layers = [("personal", EVERY_FIELD), ("client", "edits: block")];
    let (first, found_first) = merged(&layers);
    let (second, found_second) = merged(&layers);
    assert_eq!(first, second);
    assert_eq!(found_first, found_second);
    assert_eq!(first.section(), second.section());
    assert_eq!(first.report_lines(), second.report_lines());
}

// ---- rendering and the report ----

#[test]
fn the_workflow_section_lists_the_gates_in_order_with_agents_checks_owner_and_thresholds() {
    let (state, found) = merged(&[("personal", EVERY_FIELD)]);
    // The example's override has no earlier layer to weaken, which is its one warning.
    assert_eq!(found.len(), 1, "{found:?}");
    let expected = "## Workflow

A change passes these gates in order. A gate passes only when each agent of its checks reports no blocker and, where it needs the owner, the owner has approved it.

1. Sources ready (`sources`): agents `designer`, `domain-expert`; checks none; owner approval not needed
2. Spec ready (`spec`): agents `domain-expert`; checks `spec-review`, `domain-review`; owner approval required
3. Design ready (`design`): agents `architect`; checks `architect-review`, `security-reviewer`, `domain-review`; owner approval required
4. Contract ready (`contract`): agents `api-architect`; checks `api-review`; owner approval not needed
5. Plan ready (`plan`): agents `engineering-manager`; checks none; owner approval required; coverage: tasks 100%
6. Build (`build`): agents `backend-engineer`, `frontend-engineer`; checks none; owner approval not needed
7. Verified (`verify`): agents `qa-engineer`; checks none; owner approval not needed; coverage: tasks 100%, tests 100%, operations 100%, journeys 100%, scenarios 100%
8. Released (`release`): agents `release-engineer`, `domain-expert`; checks none; owner approval not needed

- Hidden scenarios (`specs/scenarios/`): agents that may read them: `qa-engineer`; the main session may not read them.
- Code edits under a task whose change has not passed the design gate: warn.";
    assert_eq!(state.section().as_deref(), Some(expected));
}

#[test]
fn the_section_says_none_for_no_reader_and_names_each_edits_value() {
    let tail = |edits: &str, extra: &str| {
        merged(&[("personal", &format!("edits: {edits}\n{extra}"))])
            .0
            .section()
            .expect("a section")
            .lines()
            .rev()
            .take(2)
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tail("off", "hidden_scenarios: { main_session: true }"),
        [
            "- Code edits under a task whose change has not passed the design gate: not checked.",
            "- Hidden scenarios (`specs/scenarios/`): agents that may read them: none; the main session may read them too."
        ]
    );
    assert!(tail("block", "")[0].ends_with("design gate: refused."));
}

#[test]
fn the_report_shows_each_value_with_its_layer_and_each_lock_and_override() {
    let (state, _) = merged(&[
        (
            "personal",
            "gates:\n  spec: { owner: true }\nlocked: [gates.spec.owner]",
        ),
        ("repo", "gates:\n  build: { agents: [builder-one] }"),
    ]);
    let lines = state.report_lines();
    assert_eq!(lines.first().map(String::as_str), Some("workflow:"));
    assert!(lines.contains(
        &"  gates.spec.owner: true (layer personal, locked by layer personal)".to_owned()
    ));
    assert!(lines.contains(&"  gates.build.agents: builder-one (layer repo)".to_owned()));
    assert!(lines.contains(&"  gates.plan.owner: true (default)".to_owned()));
    assert!(lines.contains(&"  edits: warn (default)".to_owned()));
    assert!(lines.contains(&"  lock: gates.spec.owner (layer personal)".to_owned()));
    assert_eq!(lines.len(), 1 + Setting::all().len() + 1);
}

// ---- the design gate (spec §7.15 "Gates", "Defaults"; decision-59) ----

#[test]
fn the_eight_gates_are_numbered_one_to_eight_in_order_and_found_by_their_ids() {
    for gate in Gate::ALL {
        let index = usize::from(gate.number()) - 1;
        assert_eq!(Gate::ALL.get(index), Some(&gate), "{gate:?}");
        assert_eq!(Gate::from_id(gate.id()), Some(gate));
    }
    assert!(Gate::ALL.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(
        Gate::ALL.map(Gate::id),
        [
            "sources", "spec", "design", "contract", "plan", "build", "verify", "release"
        ]
    );
    assert_eq!(Gate::Design.title(), "Design ready");
    assert_eq!(Gate::Design.number(), 3);
    assert_eq!(Gate::Contract.number(), 4);
    assert_eq!(Gate::Design.measures(), []);
}

/// Texts a gate id is checked against: the real ids, near-misses of them (another case, white
/// space around, a prefix or a suffix) and random text.
fn gate_candidates() -> impl proptest::strategy::Strategy<Value = String> {
    use proptest::prelude::{Just, Strategy, prop_oneof};
    let real = (0..Gate::ALL.len()).prop_map(|index| {
        Gate::ALL
            .get(index)
            .map_or_else(String::new, |gate| gate.id().to_owned())
    });
    let near = (real.clone(), 0..5_u8, "[ a-z]{1,3}").prop_map(|(id, how, extra)| match how {
        0 => id.to_uppercase(),
        1 => format!(" {id} "),
        2 => format!("{extra}{id}"),
        3 => format!("{id}{extra}"),
        _ => {
            let mut shorter = id;
            shorter.pop();
            shorter
        }
    });
    prop_oneof![real, near, ".{0,12}", Just(String::new())]
}

proptest::proptest! {
    #[test]
    fn a_text_is_a_gate_id_exactly_when_it_is_the_id_of_one_of_the_gates(text in gate_candidates()) {
        let known = Gate::ALL.iter().any(|gate| gate.id() == text);
        proptest::prop_assert_eq!(Gate::from_id(&text).is_some(), known);
    }
}

#[test]
fn the_owner_approves_the_spec_design_and_plan_gates_by_default_and_no_other() {
    let owners = Gate::ALL
        .into_iter()
        .filter(|gate| gate.owner_default())
        .collect::<Vec<_>>();
    assert_eq!(owners, [Gate::Spec, Gate::Design, Gate::Plan]);
    let state = EffectiveWorkflow::default();
    assert!(owner(&state, Gate::Design));
    assert!(!owner(&state, Gate::Contract));
}

#[test]
fn the_design_gate_is_read_merged_locked_and_overridden_like_every_other_gate() {
    let (state, found) = merged(&[
        (
            "personal",
            "gates:\n  design: { agents: [architect], checks: [architect-review], owner: true }\nlocked: [gates.design.owner]",
        ),
        (
            "repo",
            "gates:\n  design: { agents: [architect, security-reviewer], checks: [architect-review, domain-review] }",
        ),
    ]);
    assert_eq!(found, Vec::<String>::new());
    assert_eq!(
        agents(&state, Gate::Design),
        ["architect", "security-reviewer"]
    );
    assert!(owner(&state, Gate::Design));
    assert_eq!(
        state
            .locked_by(Setting::Owner(Gate::Design))
            .map(|o| o.layer().as_str().to_owned()),
        Some("personal".to_owned())
    );
    let (_, refused) = merged(&[
        (
            "personal",
            "gates:\n  design: { owner: true }\nlocked: [gates.design]",
        ),
        ("repo", "gates:\n  design: { owner: false }"),
    ]);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused[0].contains("gates.design.owner"), "{refused:?}");
    let (weakened, warned) = merged(&[
        ("personal", "gates:\n  design: { owner: true }"),
        (
            "repo",
            "gates:\n  design: { owner: false }\noverrides:\n  - key: gates.design.owner\n    reason: a spike with no design",
        ),
    ]);
    assert!(!owner(&weakened, Gate::Design));
    assert_eq!(warned.len(), 1, "{warned:?}");
    assert!(
        weakened
            .overrides()
            .any(|(setting, _)| setting == Setting::Owner(Gate::Design))
    );
}

#[test]
fn key_paths_under_the_design_gate_are_accepted_in_locked_and_overrides() {
    for path in [
        "gates.design",
        "gates.design.agents",
        "gates.design.checks",
        "gates.design.owner",
    ] {
        assert_eq!(
            declaration(&format!("locked: [{path}]")).locked().len(),
            1,
            "{path}"
        );
    }
    assert_eq!(
        declaration("overrides:\n  - key: gates.design.checks\n    reason: why")
            .overrides()
            .len(),
        1
    );
    assert_eq!(
        errors("overrides:\n  - key: gates.design.owner\n    reason: why"),
        Vec::<String>::new()
    );
    assert_eq!(
        errors("gates:\n  design: { owner: true }"),
        Vec::<String>::new()
    );
    assert_eq!(
        errors("gates:\n  design: { coverage: { tasks: 50 } }"),
        ["unknown field 'tasks' in workflow.gates.design.coverage"]
    );
    assert_eq!(
        errors("locked: [gates.design.coverage.tasks]"),
        [
            "workflow.locked[0] must name a setting, or the start of one such as gates.spec or hidden_scenarios (see the key paths of overrides)"
        ]
    );
}

#[test]
fn the_report_lists_the_design_gate_between_the_spec_and_contract_gates() {
    let (state, _) = merged(&[("personal", "gates:\n  design: { agents: [architect] }")]);
    let lines = state.report_lines();
    let at = |text: &str| lines.iter().position(|line| line.starts_with(text));
    assert!(lines.contains(&"  gates.design.agents: architect (layer personal)".to_owned()));
    assert!(lines.contains(&"  gates.design.owner: true (default)".to_owned()));
    assert!(at("  gates.spec.owner") < at("  gates.design.agents"));
    assert!(at("  gates.design.owner") < at("  gates.contract.agents"));
}
