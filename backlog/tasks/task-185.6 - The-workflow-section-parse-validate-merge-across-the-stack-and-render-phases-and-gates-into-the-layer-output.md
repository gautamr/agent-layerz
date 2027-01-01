---
id: TASK-185.6
title: >-
  The workflow section: parse, validate, merge across the stack and render
  phases and gates into the layer output
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-31T09:39:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.1
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 346390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phases, gates, the agent per phase and the owner gates are written today only as prose in skills, so a client or repository cannot see or adjust them and nothing checks that a gate ran. A declared workflow section lets alz validate it, render it into the commands and skills that run it, and report it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 alz parses and validates the workflow section; each schema error names the field and never prints its value
- [x] #2 The section merges across the stack, and a lower layer changes a gate only through an explicit override that alz lint reports
- [x] #3 alz build renders the effective phases and gates into the output the personal-layer change commands read, deterministically
- [x] #4 alz doctor shows the effective workflow and where each gate came from
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented 2026-12-30 (implementer), branch feat/workflow-section-task-185.6, commits 634560b and 36d1c46.

What was built (all in alz-core, pure; the binary only wires):
- crates/alz-core/src/workflow/: Gate and Measure enums (the seven fixed gates), Percent (0 to 100), Edits (off < warn < block), Setting (typed key path, parsed by slice pattern over at most 128 bytes split at '.', no regular expression) and LockedPath (a setting or the start of one), WorkflowDeclaration (one layer's section, errors by key path without values), Strength/Direction (what tighter means per setting), EffectiveWorkflow (fold of layers: defaults, tightening free, override needed otherwise, locks), section.rs (AGENTS.md text) and report.rs (doctor lines).
- LayerMeta gains workflow (layer.yaml field 11); Merged::workflow(); Code::Workflow ("workflow") and Refusal::Workflow; render/instructions.rs puts the Workflow section after Project memory and before Commits and adds the layer.yaml of each contributing layer to the header sources; alz doctor shows it; alz lint of a stack runs workflow::of_stack (alz lint --layer checks the schema only).
- Tests: crates/alz-core/src/workflow/tests.rs (29, from the spec), crates/alz/tests/workflow_section.rs (9 command tests incl. the time-bounded large input), golden tree crates/alz/tests/fixtures/golden/42-workflow/repo from fixtures/42-workflow (golden_trees), a case in diagnostic_codes.rs. docs/spec-coverage.md rows of 7.15 Gates, The section, Defaults, Merging, Locks, Two parts and Rendering are covered; Hooks, Gate records and Review stay planned. CHANGELOG line added.

Checks run: mise run rust:check (fmt, clippy -D warnings, all tests): exit 0. mise run alz:check: passed (67 generated files match; this repository sets no workflow so alz:build was not needed). rust:ci was not run.

Spec ambiguities decided (all recorded in LAYERING-SPEC 7.15):
1. review: TASK-56.1 has not specified its schema, so a non-null workflow.review is refused by key path ("is not read by this version of alz"), and review.* key paths in locked or overrides are refused as unknown. The review part therefore never takes effect yet; TASK-56.2 replaces the refusal.
2. A lock on a key no earlier layer set binds the value so far, the default: a later layer may tighten it and not weaken it. A lock binds only later layers, never its own.
3. An overrides entry is used up when it lets a weakening through, or when a lock stops the change (the lock error is then the only one). An entry for a key that the layer sets first, sets to a stricter or equal value, or does not set is the stale warning. So the spec's own example, in one layer, warns once.
4. Attribution of a value set to the value it already has: the earlier layer stays the setter; a key still at its default is attributed to the layer that wrote it.
5. Agent lists are counted as written (a YAML list by items; a text edit by the items of all segments), at most 32.
6. Rendering: exact text fixed in 7.15 and the golden tree; section placed after Project memory, before Commits; the header names each contributing layer.yaml; doctor prints one line per setting ("<key path>: <value> (<layer N | default>[, locked by layer M])"), then locks and applied overrides, never reasons; nothing is printed when no layer sets a gates-part key. Merge diagnostics are at <layer>:layer.yaml without a line.
7. Merge errors and warnings use the code workflow; schema errors use layer, as 5.1 says. The workflow row was added to the 10.1 merge table.

Left open: hooks (TASK-185.7/185.9), gate records, review schema and merge (TASK-56.1 to 56.4); a fuzz target for the section was not added (it is read by the existing layer.yaml parser).

Review follow-ups done: the AGENTS.md header names each layer.yaml once; the spec says a repository sets only workflow.review once TASK-56.2 lifts the refusal; the personal layer locks the prefix hidden_scenarios (readers and main_session, a lock error is tested); tests pin the repeated-value setter, the stale first-layer override, the reorder-keeps-earlier case and the doctor order, exit code and silence about reasons; doctor names go through the same stripping as diagnostics; settle moved to effective/settle.rs. Release gate recorded in TASK-185.12.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The workflow section of layer.yaml merged in PR #131 (8c43809): parsed, validated, merged across the stack with overrides and locks, rendered into AGENTS.md and reported by alz doctor; security- and code-reviewed. workflow.review stays refused until TASK-56.2; the release gate for the personal-layer locks is on TASK-185.12.
<!-- SECTION:FINAL_SUMMARY:END -->
