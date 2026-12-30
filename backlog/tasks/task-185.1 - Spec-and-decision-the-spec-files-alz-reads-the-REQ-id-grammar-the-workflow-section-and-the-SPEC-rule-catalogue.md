---
id: TASK-185.1
title: >-
  Spec and decision: the spec files alz reads, the REQ id grammar, the workflow
  section and the SPEC rule catalogue
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-25T15:15:00Z'
updated_date: '2026-12-28T15:19:00Z'
labels:
  - area:spec
  - needs:owner-approval
dependencies: []
parent_task_id: TASK-185
priority: high
type: task
ordinal: 341390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Code, the personal-layer skills and the hub pilot all cite the same formats and rule ids, so docs/LAYERING-SPEC.md fixes them first. The formats are defined by the personal-layer gr-spec skill (PL-26) and settled by the phase-1 pilot, so this spec follows that pilot instead of inventing formats. Specs, intake files and board files are untrusted repository content. The workflow section overlaps the review section of TASK-56.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC states the files alz reads (intake files from any source, capability specs, change folders with their deltas, hidden scenario folders), where they live in a hub, and which agents may read hidden scenarios, matching the gr-spec formats after the pilot
- [x] #2 The REQ-<CONTEXT>-<nnn> id grammar, the accepted EARS forms, the NEEDS CLARIFICATION marker and the delta grammar are specified so matching is linear and no regular expression is built from repository text
- [x] #3 A rule catalogue gives each rule a stable id, its roles and an example finding: lint, trace, archive and contract rules in separate id ranges, never reused
- [x] #4 The workflow section is specified: phases, gates, the agent per phase, owner gates, coverage thresholds per gate, which layers may set it, and how a lower layer may change a gate only by an explicit override; its relation to the review section of TASK-56 is settled
- [x] #5 The owner approves the spec section, and decision-57 records the context, decision and consequences
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Approach
Write the contract first, as TASK-180.1 did for the docs rules: spec text and a proposed decision now, on branch docs/spec-driven-spec-task-185.1; TASK-185.2 to 185.9 and TASK-56 build it. Formats follow the personal layer's gr-spec skill and its companions (PR on the personal-layer repo, not merged); where they are silent the stricter reading is taken and listed as an owner question.

### Spec changes (docs/LAYERING-SPEC.md)
- §7.15 Workflow (planned): seven fixed gates; workflow in a layer's layer.yaml (agents, checks, owner, coverage per gate; hidden_scenarios.readers; edits off|warn|block; review; locked; overrides); defaults; merging (tighten free, weaken only by an override with a reason, reported by lint and build); locks; two parts (gates, review); rendering (generated Workflow section in AGENTS.md, alz doctor); hooks (TASK-185.7, 185.9); gate records; the review key that replaces TASK-56's section.
- §9.6 Spec rules (planned): the spec store layout and names, untrusted content, hidden scenarios (read only with --scenarios), the README context table, Markdown reading, the REQ id grammar, requirement blocks, EARS shapes read in four linear steps, scenarios, the clarification marker, deltas and the proposal Board line, intake files and tables, hidden scenario files, links, gates, trace measures and integer thresholds, archive (one hardened git cat-file per file and commit), contract, read limits, findings and exit codes, the SPEC rule catalogue (SPEC1xx lint, 2xx trace, 3xx archive, 4xx contract, 9xx unreadable), limits.
- §4.4 hub tree and a rules bullet (specs/ is the spec store; slice labels dropped), §4.5 (only alz spec archive writes under specs/), §5.1 (workflow field rule), §10 planned rows for alz spec lint, trace and archive.
- docs/spec-coverage.md: 34 planned rows and the summary.

### Decision
decision-58 (proposed): rule ranges, the grammars, strict-first defaults, hidden-scenario readers, the workflow section and its override and lock model, review as workflow.review, archive as the one writer under specs/. decision-57 is unchanged.

### Untrusted inputs
Every file under specs/ (README table, spec.md, deltas, proposals, intake front matter and tables, hidden scenarios, image names); for trace and the contract check, board task files, test sources, the OpenAPI and Arazzo files; layer.yaml workflow sections of every layer. Read through the repository root without following links, 1 MiB per file, UTF-8, 10000 store entries; fixed-text matching in linear time, no regular expression built from repository text; findings print no file text; one git call in archive with a validated full commit id.

### User-facing and version
workflow is a new layer.yaml field (minor release; older alz refuses it); a stack that sets it gets a generated Workflow section and hooks (release note). The spec commands are new commands (minor release, TASK-185.12). Stacks without workflow build the same bytes.

### Checks
cargo test -p alz-test-support --test spec_coverage; cargo test -p alz --test diagnostic_codes; the init scaffold test that reads the spec; mise run alz:check.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Spec text written on branch docs/spec-driven-spec-task-185.1 (2026-12-26, architect): new §7.15 Workflow (planned) and §9.6 Spec rules (planned) in docs/LAYERING-SPEC.md; §4.4 hub tree and rules (specs/ is the spec store, slice labels dropped), §4.5 (only alz spec archive writes under specs/), §5.1 (workflow field rule), §10 planned rows for alz spec lint, trace and archive; 34 planned rows in docs/spec-coverage.md. Rule ids: SPEC1xx lint, SPEC2xx trace, SPEC3xx archive, SPEC4xx contract, SPEC9xx unreadable files (no SPEC id existed before; DOC is the only other rule prefix). TASK-56 relation: review becomes workflow.review (gate renamed blocks), part of the verify gate inside a change. Open questions follow in a later note.

Open questions for the owner (TASK-185.1, 2026-12-26). Each has the default written into the spec; answering differently changes §7.15 or §9.6 before TASK-185.2 starts.
Q1 Merge model: defaults bind only where no layer sets a key, so the first layer to set spec.owner may set false without an override. Alternative: count the defaults as an earlier value. Recommendation: keep, and lock the owner gates in the personal layer.
Q2 Hidden-scenario readers: empty by default, and the main session is denied like any agent not listed. Alternative: allow the main session. Recommendation: keep; the owner reads files outside agents.
Q3 TASK-56: the review becomes workflow.review, gate is renamed blocks, and removing an unlocked reviewer now needs an override (stricter than TASK-56's text). TASK-56.1's description and AC1 and the dependencies of TASK-56.2 and 56.3 on TASK-185.6 need the owner's update.
Q4 Archive overwrites spec.md and moves change folders: an exception to the repo invariant "never overwrite a file the tool did not generate". Recommendation: add the exception to .layer/instructions with TASK-185.3.
Q5 Cross-repository trace and contract check: the store is in the hub, tests and the contract in code repositories. Where trace runs and how it reaches the others (reading the hub through workspace.hub, or one report per repository merged) is left to TASK-185.4 and 185.5; reading outside the repository root needs the owner's approval.
Q6 Formats the skill does not fix (personal-layer gr-spec should state them): the not-applicable gate record (default Gate <n> <name>: not applicable; <reason>); how a requirement is marked client-only so the operations measure skips it (no default; it counts as a gap now); which intake files a change uses (default: all intake files of the contexts its deltas touch, so two open changes in one context block each other at the spec gate; alternative: a Sources section in proposal.md).
Q7 Strict readings chosen: prefix 2 to 10 upper-case letters and digits; one spelling per number (REQ-ORD-0004 is an error); Where clauses stand alone; And never after When; one id per intake Requirement cell; Based on is a full commit id; only PNG images in screens/png/.
Q8 Trace counts a test only when a line holds REQ-ORD-004 as written; a Rust test named req_ord_004_... does not count unless a comment or attribute holds the id. Alternative: accept the identifier form.
Q9 AC3 "roles": read as the gr-spec §8 role that owns the fix (routing), not hub or repo as in the DOC rules.
Q10 Placement: the owner brief put hidden scenarios at specs/<context>/scenarios/; the spec follows gr-spec, specs/scenarios/<context>/, so one path rule can deny them. workflow is a layer.yaml key, as the brief says, not a workflow.yaml file.
AC1 waits for the phase-1 pilot to fix the formats; AC5 waits for the owner. Neither is checked.

2026-12-28 owner answers (relayed by the coordinator), folded into LAYERING-SPEC §4.3, §4.5, §7.15, §9.6 and §10, and into decision-58, now accepted:
1. All recommendations approved: defaults may be weakened without an override, and the personal layer locks the owner gates; the strict readings where gr-spec is silent stand; only the literal REQ id text counts for trace, never a test name such as req_ord_004 (§9.6 "Trace"); roles in AC3 are the gr-spec roles that own the fix; hidden scenarios live under specs/scenarios/<context>/; workflow is a key of layer.yaml; the assumed not-applicable gate record and the intake files a change uses stand; a requirement with no client-only marking counts as a gap until gr-spec defines one (§9.6 "Trace").
2. Hidden scenarios: listed agents only, denied by default to every session and agent, the owner's main session included. Spec: hidden_scenarios.main_session (true or false, default false) lets a layer list the main session, which runs as no agent; tightening is true to false.
3. alz spec archive may rewrite spec.md and move change folders inside specs/ only, refuses on conflict and prints the diff before it writes; stated as the one exception in §4.3, §4.5, §9.6 "Archive" and the §10 row. The .layer invariant changes with TASK-185.3 (note added there).
4. Trace and the contract check run per repository, then in the hub: a code repository prints its own report (trace: the ids its tests, contract and journeys name; contract: its breaking changes and SPEC402), the hub reads its store, its board, its own sources and the reports named by --report (files inside the hub) and decides coverage and SPEC401. alz never reads outside the repository it runs in. New rules SPEC214 (bad trace report) and SPEC403 (bad contract report).
5. TASK-56.1 description and AC1 updated, TASK-56.2 and 56.3 depend on TASK-185.6, and TASK-56 has a note citing decision-58.
AC2 to AC5 checked on 2026-12-28. AC1 stays unchecked: it waits for the phase-1 pilot to fix the formats; the task stays In Progress until then.
<!-- SECTION:NOTES:END -->
