---
id: TASK-185.15
title: >-
  alz spec lint: design.md, element blocks and the living architecture (SPEC136,
  SPEC170 to SPEC175, SPEC180 to SPEC185)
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
- [x] #1 Lint reads design.md and specs/<context>/architecture.md as store files within the read limits, and architecture.md is part of the layout, no longer SPEC102
- [x] #2 Each of SPEC136, SPEC170 to SPEC175 and SPEC180 to SPEC185 has a test built from the catalogue example; SPEC136 runs from the spec gate on, and SPEC170, SPEC173 and SPEC174 from the design gate on
- [x] #3 A fast-lane deltas.md takes one Board line between its heading and its first section, a Board line there in a change with proposal.md is SPEC130, and a position in an Addresses line that is not an id is SPEC110
- [x] #4 A fast-lane change without design.md gets neither SPEC170 nor SPEC173 at any gate, and a change without proposal.md that breaks SPEC136 gets SPEC170 when design.md is missing; law tests prove both
- [x] #5 With --change, another open change's design.md is read for its element ids and keeps its SPEC102 and SPEC901 to SPEC904 findings; a file that is not read, or a walk that stops early, leaves undecided every rule §9.6 says needs it; findings print only ids, paths and lines
- [x] #6 The coverage rows that name TASK-185.15 are covered, and a security review finds no blocker
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec: LAYERING-SPEC §9.6 "Deltas" (the fast lane's Board line), "Design", "Elements", "The living architecture", "Requirement ids" and "Findings" (Addresses lines), "Gates", "Read limits" and the rule catalogue (decision-59). It needs `Gate::Design` from TASK-185.14.

Types and states
- `ElementId` is `ARC-<Prefix>-<Number>`. It shares `Prefix` and `Number` with the requirement id in ids.rs and names.rs: one grammar with two kinds, either a generic id with kind markers or two newtypes over one parsed (prefix, number). Parsed once at the boundary, compared as bytes. The prefix decides the element's context.
- `Lane { Fast, Full }` is derived from the change folder, never passed as a flag. Fast means no proposal.md, and a deltas.md with exactly one ADDED or MODIFIED block and one valid Board line between its heading and its first section. Anything else is Full. A change without proposal.md that is not Fast gets SPEC136 from the spec gate on.
- delta_file.rs: the text before the first section may hold one `Board:` line (the `BoardId` grammar of proposal.md). It is kept as the change's parent task when the folder has no proposal.md, and is SPEC130 when the folder has one. Any other text there stays SPEC130.
- `ElementDelta = Added(ElementBlock) | Modified { based_on: Commit, was: Text, block } | Removed { based_on: Commit, reason: Text, heading }` and `LivingElement { id, line, citations }`. `Commit` is the type SPEC132 already uses; a REMOVED block holds only its Based on and Reason lines.
- `Citation { line, ids, place: Prose | Element }`. `DesignFile { change, deltas: Vec<ElementDelta>, citations }` is parsed from design.md, and `LivingArchitecture { context, elements: BTreeMap<ElementId, Line>, citations }` from architecture.md, in new modules design_file.rs, element.rs and architecture_file.rs beside delta_file.rs and spec_file.rs.
- The parsers are linear in the line length, look only for fixed strings, reuse markdown.rs (headings, fences) and lines.rs, and return their SPEC171 and SPEC180 findings with the parsed value. An unclosed fence is SPEC171 in prose and SPEC180 in an element block or in architecture.md. A second "## Elements" heading is SPEC180.

Rules
- per file: SPEC171 (the design.md grammar, an empty prose Addresses line, an unclosed fence), SPEC180 (element blocks in both files, an empty element Addresses line, misplaced or repeated Based on, Was and Reason lines, text in a REMOVED block) and SPEC110 (a position in an Addresses line that is not an id);
- across files (cross.rs): SPEC172 (prose Addresses names a requirement the change does not add, modify or remove), SPEC175 (an element's Addresses names a requirement no living spec defines and the change does not add, or one the change removes; in architecture.md, one no living spec defines), SPEC181, SPEC182 (in a living architecture or in the design.md of an archived change or of another open change, REMOVED included), SPEC183, SPEC184 and SPEC185;
- gate rules (gate_rules): SPEC136 from the spec gate on; SPEC170 (a Full change without design.md), SPEC173 (only in a change that has design.md) and SPEC174 from the design gate on;
- layout.rs and survey.rs: specs/<context>/architecture.md joins the layout;
- --change: another open change's design.md is read like its deltas.md, for the used element ids, and keeps its SPEC102 and SPEC901 to SPEC904 findings;
- undecided: SPEC172, SPEC174, SPEC175, SPEC181, SPEC182 and SPEC184 need the whole walk, and SPEC172 to SPEC175 and SPEC181 to SPEC185 need every file they read.

Laws the tests state
- the example store, with a design.md and an architecture.md, has no finding, and each file is read once;
- each rule: a store that breaks it once yields exactly that finding, with the catalogue's example message;
- monotone gates: the findings at a gate are a subset of those at each later gate;
- the fast lane: a Fast change never gets SPEC170, and never SPEC173 without design.md; a change without proposal.md that is not Fast gets SPEC136 at the spec gate and later, and SPEC170 at the design gate and later exactly when design.md is missing;
- citations as sets: SPEC173's ids are (ADDED ∪ MODIFIED) minus every cited id; SPEC172's ids are the prose-cited ids minus those touched; SPEC175's ids are the element-cited ids minus (living ∪ ADDED), plus those that are also REMOVED;
- a modified element that cites an untouched living requirement has no finding, and keeps the citation after archive (TASK-185.3);
- an unread file or a partial walk never yields a decided finding from a rule that needs it.

Capabilities: none new. design.md and architecture.md are store files read through the spec reader of alz-io (no link followed, at most 1 MiB, UTF-8).
Untrusted input: both files, and the Board line of deltas.md, are repository content that anyone who can open a pull request can write. No pattern is built from their text, and messages print only ids, paths and lines.
User-facing: lint accepts architecture.md (today SPEC102), accepts a Board line in a fast-lane deltas.md (today SPEC130), and reports the new rule ids. No layer format, generated file or lock changes.
Files: crates/alz-core/src/spec/{ids.rs, names.rs, delta_file.rs, design_file.rs, element.rs, architecture_file.rs, layout.rs, survey.rs, cross.rs, lint.rs, model.rs, rule.rs, tests.rs}; crates/alz/tests/spec_lint.rs; fixtures/spec-lint/**; docs/spec-coverage.md; docs/LAYERING-SPEC.md (drop the planned marks that name TASK-185.15).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-31 (re-review of PR #132): a fenced code block that an element block opens must close inside that same block: before the next line that would be a heading of level 1 to 3 if it stood outside the fence, and before the end of the file. Otherwise it is SPEC180, so no fence hides a later element (LAYERING-SPEC §9.6 "Elements"). Test it with a fence that holds a "### ARC-…" line and one that never closes. SPEC170 fires for a change not on the fast lane: one with proposal.md, or one without it that breaks SPEC136. A fast-lane deltas.md holds at most one Board line.

Implemented in crates/alz-core/src/spec (parts, citation, element, design_file, architecture_file, lane, design_rules; ids, names, lines, survey, delta_file, cross, lint extended). Decisions and limits: SPEC185 is reported once per id, at its second heading; first-only findings for repeated stray lines (Board lines, stray text, stray ARC- headings) bound the output; SPEC136 is not raised when deltas.md is absent (SPEC135 covers it) and the change is then treated as not fast-lane; SPEC173 needs only the change's own deltas and design; SPEC172, 174, 175, 181, 182 and 184 need the whole store walk and the files they compare, otherwise they are undecided. Element fences are bounded: inside an architecture section or Elements section a fence must close before the next heading of level 1 to 3, so no fence hides a later element. Tests: spec/tests/design.rs (one per rule and example message), spec/tests/design_laws.rs (monotone gates, fast-lane laws, citations as sets, undecided cases, other open change and archive reads, linear-time pathological inputs), crates/alz/tests/spec_lint.rs (command level). Tests were written alongside the code in one pass; the first compile was green, so the tests were not seen red first. Checks: mise run rust:check exit 0 (fmt, clippy -D warnings, 97 test binaries ok, 0 failed), mise run alz:check passed, spec_coverage 9 passed, diagnostic_codes 2 passed. Left for the security review (criterion 6).

Security and review round: B1 the three completeness answers are computed once in Lookups::new (Complete), no per-element walk of the store; S1 SPEC170 and SPEC136 of a change without deltas.md need a walk that reached its end, and lane_of leaves an absent deltas.md open otherwise; S2 offending() makes at most one SPEC172 or SPEC175 per citation line; N1 doubling tests (context folders x elements, open changes with designs, one Addresses line with many ids) time the rules over the kept models, and the whole run for the line, because the in-memory test store lists a folder by scanning every entry. Review: a folder named design.md or deltas.md in another change keeps its SPEC102 in a --change run; any fence in a REMOVED element is SPEC180; SPEC136 is also reported for a change with no deltas.md and no proposal.md; SPEC185 is reported at every later heading of an id; twice() folds instead of mutating inside filter_map; ElementId::number removed. For TASK-185.3: archive needs an ElementDelta sum type (Based on, Was and Reason kept; no citations on REMOVED); it is not built here.

Reviews 2026-12-31 to 2027-01-01: security review found B1 (design rules rescanned the store per element: elements × folders), S1 (SPEC170 decided on a halted walk), S2 (one finding per cited id); all fixed in 306758d and 4c0918c and re-reviewed with no blocker. B1 confirmed and its fix measured on a release binary: 4000 contexts × 40000 elements 0.70 s user before, 0.04 s after. Code review: no blocker; its three SHOULD items (folder named design.md or deltas.md in another change, the halted-walk SPEC170 test, fences in a REMOVED element) fixed in the same commits.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Built in PR #135 (7f61309): spec lint reads design.md and architecture.md, element blocks, the fast-lane Board line, Addresses citations, rules SPEC136, SPEC170 to SPEC175 and SPEC180 to SPEC185 with their gate start points and undecided handling. Security review found an elements × folders cost (B1), fixed and measured on a release binary (0.70 s to 0.04 s user), plus S1 and S2; re-review no blocker. Code review no blocker, its SHOULD items fixed. TASK-185.3 needs the ElementDelta sum type (see notes).
<!-- SECTION:FINAL_SUMMARY:END -->
