---
id: TASK-185.14
title: >-
  The design gate in the workflow section: eight gates, the design owner default
  and the edits line
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-31T09:58:00Z'
updated_date: '2027-01-01T04:20:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.13
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 354390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-59 adds the design gate (Design ready) as gate 3 of eight, between spec and contract, so gates 4 to 8 renumber and the edits line of the generated Workflow section names the design gate. The merged workflow code (TASK-185.6) and alz spec lint (TASK-185.2) know seven gates, in three separate lists: workflow::Gate, spec::lint::Gate and the --gate values of the CLI. This task builds the eighth gate wherever a gate is named, from LAYERING-SPEC §7.15 and §9.6 "Gates" and "Findings". It configures and renders the gate only; enforcing it on code edits is TASK-185.7 and TASK-185.9.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 workflow.gates.design is read, merged, locked and overridden like every other gate; owner defaults to true for the spec, design and plan gates; key paths under gates.design are accepted in locked and overrides
- [x] #2 The generated Workflow section lists eight gates with Design ready as gate 3, and its edits line names the design gate; fixtures/42-workflow and alz doctor show the design gate, and the same inputs build the same bytes
- [x] #3 alz spec lint --gate takes design; the rules of a gate apply at every later gate; the usage error lists the eight gates; one gate type serves the workflow section, spec lint and the CLI
- [x] #4 The §7.15 and §9.6 coverage rows that name this task are covered by tests written from the spec, and a review finds no blocker
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec: LAYERING-SPEC §7.15 "Gates", "The section", "Defaults", "Rendering", and §9.6 "Gates" and "Findings" (decision-59).

Types and states
- `workflow::Gate` gains `Design` between `Spec` and `Contract`: `ALL: [Gate; 8]`, numbers 1 to 8, id `design`, title `Design ready`, `owner_default` true for Spec, Design and Plan, and no measures for Design.
- One gate type. Remove `spec::lint::Gate`: spec lint's `Scope` takes `workflow::Gate`, and `gate_rules` compares gates by their order. The CLI's `--gate` (crates/alz/src/cli.rs) parses through `Gate::from_id`, or a value parser built from `Gate::ALL`, so the three lists of today become one.
- Settings and key paths come from `Gate::ALL`, so `gates.design.*` needs no table of its own. Check that the key-path list, the merge, the report and doctor iterate `Gate::ALL` and hard-code no seven.

Rendering: section.rs lists the eight gates, and the edits line reads "Code edits under a task whose change has not passed the design gate: …". Update the golden bytes of fixtures/42-workflow, and update `EVERY_FIELD` in workflow/tests.rs to the §7.15 example (the design gate and the block-form locked list: six locks).

Laws the tests state
- for every gate g: `Gate::ALL[g.number() - 1] == g` and `Gate::from_id(g.id()) == Some(g)`; `from_id` of any other text is None (a proptest over strings);
- `owner_default(g)` holds exactly for spec, design and plan;
- the CLI accepts `--gate x` exactly when `Gate::from_id(x)` is Some (a command test that runs over `Gate::ALL`, plus one refused id with exit 2);
- gate rules are monotone: the findings at a gate are a subset of those at each later gate (extend the SPEC121 and SPEC146 tests with Design);
- a stack without `workflow` builds the same bytes as before; a stack with it renders eight gates, the same bytes twice.

Capabilities: none new. This is a pure core change plus CLI parsing.
Untrusted input: `workflow.gates.design` in a layer's layer.yaml, and key paths under it in locked and overrides, validated as today (a key path read as at most 128 bytes and compared with the fixed list).
User-facing: the generated AGENTS.md Workflow section changes for every stack that sets workflow, and a layer that sets gates.design needs this alz, since an older one refuses it. This is a minor release, with the release note through TASK-185.12.
Files: crates/alz-core/src/workflow/{gate.rs, section.rs, report.rs, setting.rs, tests.rs}; crates/alz-core/src/spec/{lint.rs, cross.rs, tests.rs}; crates/alz/src/cli.rs and the spec lint command; crates/alz/tests/{workflow_section.rs, spec_lint.rs}; fixtures/42-workflow/**; docs/LAYERING-SPEC.md (drop the planned marks of the design gate in §7.15 and §9.6 Findings); docs/spec-coverage.md (the rows naming TASK-185.14 go back to covered).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Built: workflow::Gate has eight gates (Design is gate 3, owner default true, no measures); spec::lint::Gate and the CLI GateArg are removed, so spec lint (Scope.gate, gate_rules ordering) and --gate (parse_gate through Gate::from_id, usage error lists Gate::ALL) share workflow::Gate. Settings, key paths, merge, report and doctor already iterate Gate::ALL, so gates.design needed no table. Edits line names the design gate. fixtures/42-workflow personal layer sets gates.design and locks its owner; golden AGENTS.md and layer.lock regenerated by the build (only the Workflow lines and the two hashes changed). Spec: planned marks of the design gate dropped in 7.15 and 9.6 Findings; spec-coverage rows and summary updated; CHANGELOG line added (and the unreleased workflow line now says eight gates). Left planned: SPEC136/170-175/180-185 (TASK-185.15), hooks (185.7/185.9). Noticed: 9.6 intro still lists the workflow section as planned although 185.6 built it.

Reviews 2026-12-31: code review and security review in fresh contexts, no blocker. Review fixes in 6d17c61: Known-differences entry for the §7.15 Gates row (not-applicable records TASK-185.7, trace thresholds TASK-185.4), §9.6 intro no longer calls the workflow section planned, --gate possible values from Gate::ALL in help and completion, honest --gate help, stronger proptest and locked-path test. Security notes kept for later: a layer may set a gate owner to false when no earlier layer set or locked it (spec-conformant; the personal layer locks it via PL-28.2 before the TASK-185.12 release); --gate design adds no rule until TASK-185.15.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Built in PR #134 (5ce6992): eight gates with Design ready as gate 3, one gate type for the workflow section, spec lint and the CLI, the design owner default and the edits line naming the design gate. Code and security review: no blocker.
<!-- SECTION:FINAL_SUMMARY:END -->
