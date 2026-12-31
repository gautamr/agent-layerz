---
id: TASK-185.15
title: >-
  alz spec lint: design.md, element blocks and the living architecture (SPEC136,
  SPEC170 to SPEC174, SPEC180 to SPEC185)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-31T09:58:00Z'
updated_date: '2026-12-31T09:58:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.13
  - TASK-185.14
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 355390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-59 makes design.md the architecture design document of every change outside the fast lane. Its architecture deltas merge on archive into specs/<context>/architecture.md, the living architecture of each context, and Addresses lines cite the requirements it addresses. Lint must read both files, check their grammars and check that the requirement and element ids line up, so the design gate is checkable by program (LAYERING-SPEC §9.6 "Design", "Elements", "The living architecture", "Gates" and the rule catalogue).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Lint reads design.md and specs/<context>/architecture.md as store files within the read limits, and architecture.md is part of the layout, no longer SPEC102
- [ ] #2 Each of SPEC136, SPEC170 to SPEC174 and SPEC180 to SPEC185 has a test built from the catalogue example; SPEC136 runs from the spec gate on, and SPEC170, SPEC173 and SPEC174 from the design gate on
- [ ] #3 A file that is not read, or a walk that stops early, leaves undecided every rule §9.6 says needs it; findings print only ids, paths and lines
- [ ] #4 The coverage rows of Design, Elements and The living architecture are covered, and a security review finds no blocker
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec: LAYERING-SPEC §9.6 "Design", "Elements", "The living architecture", "Requirement ids" (Addresses lines), "Gates", "Read limits", "Findings" and the rule catalogue (decision-59). It needs `Gate::Design` from TASK-185.14.

Types and states
- `ElementId` is `ARC-<Prefix>-<Number>`. It shares `Prefix` and `Number` with the requirement id in ids.rs: one grammar with two kinds, either a generic id with kind markers or two newtypes over one parsed (prefix, number). Parsed once at the boundary, compared as bytes.
- `Lane { Fast, Full }` is derived from the change folder: Fast when proposal.md is absent. It is a value of the change, never a flag passed around.
- `ElementDelta = Added(ElementBlock) | Modified { based_on: Commit, was: Text, block } | Removed { based_on: Commit, reason: Text, heading }`, and `LivingElement { id, line, citations }`; `Commit` is the type SPEC132 already uses.
- `DesignFile { change, deltas: Vec<ElementDelta>, citations: Vec<Citation { line, ids, in_lasting_element: bool }> }` is parsed from design.md, and `LivingArchitecture { context, elements: BTreeMap<ElementId, Line>, citations }` from architecture.md, in new modules design_file.rs, element.rs and architecture_file.rs beside delta_file.rs and spec_file.rs.
- The parsers are linear in the line length, look only for fixed strings, reuse markdown.rs (headings, fences) and lines.rs, and return their SPEC171 and SPEC180 findings with the parsed value.

Rules
- per file: SPEC171 (the design.md grammar, an empty Addresses line) and SPEC180 (element blocks in both files);
- across files (cross.rs): SPEC172 (three cases), SPEC181, SPEC182 (used element ids: the living files and the design.md of open and archived changes, REMOVED included), SPEC183, SPEC184 and SPEC185;
- gate rules (gate_rules): SPEC136 from the spec gate on, and SPEC170, SPEC173 and SPEC174 from the design gate on;
- layout.rs and survey.rs: specs/<context>/architecture.md joins the layout;
- undecided: SPEC172, SPEC174, SPEC181, SPEC182 and SPEC184 need the whole walk, and SPEC172 to SPEC174 and SPEC181 to SPEC185 need every file they read.

Laws the tests state
- the example store, with a design.md and an architecture.md, has no finding, and each file is read once;
- each rule: a store that breaks it once yields exactly that finding, with the catalogue's example message;
- monotone gates: the findings at a gate are a subset of those at each later gate;
- the fast lane: without proposal.md, SPEC170 never fires; with it, SPEC170 fires at the design gate and later exactly when design.md is missing;
- citations as sets: SPEC173's ids are (ADDED ∪ MODIFIED) minus those cited, and SPEC172's design.md ids are those cited minus those touched;
- an unread file or a partial walk never yields a decided finding from a rule that needs it.

Capabilities: none new. design.md and architecture.md are store files read through the spec reader of alz-io (no link followed, at most 1 MiB, UTF-8).
Untrusted input: both files are repository content that anyone who can open a pull request can write. No pattern is built from their text, and messages print only ids, paths and lines.
User-facing: lint accepts architecture.md (today SPEC102) and reports the new rule ids. No layer format, generated file or lock changes.
Files: crates/alz-core/src/spec/{ids.rs, design_file.rs, element.rs, architecture_file.rs, layout.rs, survey.rs, cross.rs, lint.rs, model.rs, tests.rs}; crates/alz/tests/spec_lint.rs; fixtures/spec-lint/**; docs/spec-coverage.md; docs/LAYERING-SPEC.md (drop the planned marks that name TASK-185.15).
<!-- SECTION:PLAN:END -->
