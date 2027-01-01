---
id: TASK-185.13
title: >-
  Spec and decision: the design gate, design.md and the living architecture per
  context
status: Done
assignee:
  - '@architect'
created_date: '2026-12-31T09:57:00Z'
updated_date: '2026-12-31T15:57:00Z'
labels:
  - area:spec
dependencies: []
parent_task_id: TASK-185
priority: high
type: task
ordinal: 353390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner direction, 2026-12-31: the spec and the architecture design are the most vital pieces of the method and get the most time. After the sources and the spec, an architecture design document is written and reviewed before anything else. Today a change's design.md is optional, with no gate and no review (decision-57), and the workflow has seven gates (decision-58). Specify the design gate as gate 3 of eight; the design.md format with its architecture deltas; a living architecture per context that archive keeps current; how design.md cites the requirement ids it addresses, with the lint rules that check it; and the reviewers and locks of the spec and design gates. Record decision-59.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The owner approves the spec text of LAYERING-SPEC §7.15 and §9.6 and decision-59
- [x] #2 LAYERING-SPEC §7.15 lists eight gates with design as gate 3, the owner default of the spec, design and plan gates, the checks and locks the personal layer sets, and the edit hook keyed on the design gate
- [x] #3 LAYERING-SPEC §9.6 specifies design.md, the fast lane, element ids and blocks, the living architecture.md, the Addresses citations, the archive merge of architecture deltas, and the rules SPEC136, SPEC170 to SPEC175, SPEC180 to SPEC185 and SPEC304, each marked planned
- [x] #4 docs/spec-coverage.md has a planned row for every new anchor and for every anchor the change leaves partly built; the coverage guard, the diagnostic code test and mise run alz:check pass
- [x] #5 TASK-185.14 and TASK-185.15 are planned; TASK-185, TASK-185.3, TASK-185.4, TASK-185.7, TASK-185.8, TASK-185.9, TASK-185.10 and TASK-185.12 are updated; the personal-layer brief is in this task's notes
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
Spec change (docs/LAYERING-SPEC.md, all planned):
- §7.15 "Gates": eight gates, with design (Design ready) as gate 3. Only the fast lane may record it as not applicable. A sentence on what lint and trace check at each gate.
- §7.15 "The section" (the example), "Defaults", "Locks", "Rendering", "Hooks", "Gate records" and "Review": design in the example; the owner default for spec, design and plan; the personal layer's six locks and both check lists; eight rendered lines; the edits hook and line keyed on the design gate; records read by number and name, and the design gate's not-applicable record with the owner's approval.
- §9.6: the layout gains architecture.md, and design.md becomes required from the design gate on. New bold leads "Design", "Elements" and "The living architecture". Addresses lines are a place where ids are read. The design gate's rules join "Gates". "Archive" merges architecture deltas (SPEC304). "Read limits" and "Findings" list the undecided design rules, and the usage error includes design. The catalogue gains SPEC136, SPEC170 to SPEC174, SPEC180 to SPEC185 and SPEC304, and SPEC302 widens. "Limits" grows.
- §4.3, §4.4 and the §10 archive row: archive also writes architecture.md, inside specs/ only.

Decision: decision-59 (accepted), which amends decision-57 and decision-58.

Coverage: three new planned rows (Design, Elements, The living architecture). The §7.15 and §9.6 rows that this change leaves partly built become planned and name TASK-185.14 or TASK-185.15 with the tests that still prove the rest. The summary is regenerated.

Tests that prove it: the coverage guard (cargo test -p alz-test-support --test spec_coverage), the diagnostic code test (cargo test -p alz --test diagnostic_codes; no new diagnostic code, since the findings use spec), and mise run alz:check.

Untrusted inputs specified: design.md and architecture.md are store files with the read limits of §9.6; Addresses lines are read with the id grammar; no pattern is built from repository text.

User-facing: the generated Workflow section changes (eight gates, the edits line), and the layer format accepts gates.design. This is a minor release (TASK-185.12).

Split: TASK-185.14 (the eighth gate in the workflow code, spec lint and the CLI) and TASK-185.15 (the design lint rules), plus additions to TASK-185.3, .4, .7, .9 and .12.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-31 (architect): what I decided where the owner's answers left room, all recorded in decision-59:
1. alz defaults name no agent, as decision-58 already says. The brief put the reviewer lists in alz's defaults; instead the personal layer sets gates.spec.checks [spec-review, domain-review] and gates.design.checks [architect-review, security-reviewer, domain-review] and locks both. The effect for this owner is the same, and a stack without those agents never renders reviewers it lacks.
2. The fast lane is a change folder without proposal.md, and from the spec gate on it holds exactly one ADDED or MODIFIED requirement (SPEC136), so leaving out the proposal cannot take a large change past the design gate.
3. The design gate's not-applicable record must carry the owner's approval: "Gate 3 Design ready: not applicable; <reason>; owner <comment link>". Gate records are read by number and name, so seven-gate records are never misread.
4. The edit hook keys on the design gate (as the coordinator recommended).
5. Lasting parts are elements (ARC-<PREFIX>-<number>) under "## Architecture ADDED|MODIFIED|REMOVED" in design.md, which merge into specs/<context>/architecture.md under "## Elements". Prose sections stay in the archived change.
6. Citations are only "Addresses:" lines. A cited id must be touched by the change. Every ADDED and MODIFIED requirement is cited from the design gate on, and no living element is left addressing a removed requirement.
7. No design coverage measure in trace: the check is all or nothing (SPEC173), so no override can lower it.
8. The design rules get their own ids (architect-owned) instead of reusing SPEC111/112/131/132 (domain-expert-owned).

Open questions for the owner (why this task is labelled needs:owner-approval):
- Q1: confirm item 1 (the personal layer sets and locks the reviewer lists; alz defaults stay empty).
- Q2: confirm that the fast lane excludes REMOVED (a removal needs a proposal and a design).
- Q3: should every element carry at least one Addresses line? The spec lets an element address none (deployment topology, say), so context packing (TASK-185.8) cannot reach such an element through a requirement.

Personal-layer brief (for the personal layer's board; decision-59):
1. gr-spec §5 Gates: eight gates, with "3. Design ready" between Spec ready and Contract ready. Renumber contract 4, plan 5, build 6, verify 7, release 8. The owner approves gates 2, 3 and 5.
   - Gate 2 passes when `alz spec lint --change <id> --gate spec` is clean and spec-review and domain-review each report no blocker in a fresh context, and then the owner approves.
   - Gate 3 passes when the architect's design.md exists, `alz spec lint --change <id> --gate design` is clean, and architect-review, security-reviewer and domain-review each report no blocker in a fresh context, and then the owner approves.
   - §4: any delta edit after gate 2 reopens gate 2 and gate 3 for the requirements it touches, and the gate 5 coverage check.
2. gr-spec §4 step 2: "Design, only when needed" becomes "Design (gate 3), for every change except the fast lane". Contract changes still go in the contract.
3. gr-spec §6 fast lane: a change folder with deltas.md only, holding one ADDED or MODIFIED requirement. Gates 1, 4 and 5 are recorded not applicable when they are, and gate 3 as "Gate 3 Design ready: not applicable; <reason>; owner <comment link>" with the owner's approval.
4. references/formats.md: design.md is no longer "only when needed".
   - Its heading is "# <change-id> design", followed by the prose sections (options considered; data model and migrations; events between contexts; non-functional targets; risks and decisions; test strategy, with an Addresses line per requirement).
   - Then "## Architecture ADDED", "## Architecture MODIFIED" and "## Architecture REMOVED", each holding element blocks "### ARC-<PREFIX>-nnn <title>": Based on and Was in MODIFIED, Based on and Reason in REMOVED, and Addresses lines.
   - Add an entry for <context>/architecture.md: "# <context> architecture", prose, then "## Elements". Add architecture.md to the §1 store layout.
5. gr-spec §8 Roles:
   - change design and architecture deltas: architect;
   - design review (gate 3): architect-review, security-reviewer and domain-review, read-only, fresh context;
   - spec review (gate 2): spec-review and domain-review;
   - archive: also merges the architecture.
6. Commands:
   - new /spec-design <change-id>: the architect writes design.md, then alz spec lint --gate design, the three reviewers in fresh contexts and the owner's approval, and gate 3 is recorded;
   - /spec-propose: domain-review at gate 2, design through /spec-design, contract as gate 4, plan as gate 5;
   - /spec-apply: ready means gates 2 to 5 recorded, and the builder's brief adds design.md and the living elements that address its requirements;
   - /spec-status: reads gates 1 to 8;
   - /verify-change: gate 7;
   - /spec-archive: merges the architecture and names SPEC304.
7. Agents: the architect writes design.md in this format. architect-review, security-reviewer and domain-review get a design-review checklist; domain-review gets a spec-review checklist too.
8. layer.yaml, only once an alz release has the design gate (TASK-185.12; an older alz refuses gates.design), with a minimum alz version pinned: workflow with
   - gates.spec.checks [spec-review, domain-review];
   - gates.design {agents: [architect], checks: [architect-review, security-reviewer, domain-review]};
   - owner true on spec, design and plan;
   - hidden_scenarios.readers [qa-engineer];
   - locked [gates.spec.owner, gates.spec.checks, gates.design.owner, gates.design.checks, gates.plan.owner, hidden_scenarios].
9. Route the new rule ids to the architect: SPEC136 (domain-expert), SPEC170 to SPEC174, SPEC180 to SPEC185, SPEC304.
10. Rewrite the gate records of any change in flight to the eight-gate numbering.

2026-12-31 (owner decisions, second round, recorded in decision-59): (a) the personal layer, not alz, sets and locks the reviewer lists of the spec and design gates; (b) a change that removes a requirement is never on the fast lane; (c) an element need not address a requirement. Questions Q1 to Q3 above are settled. Only AC1 still waits on the owner, for approval of the spec text in PR #132, so the needs:owner-approval label stays.

2026-12-31 (architect, fixes from the fresh-context architect-review of PR #132):
- BLOCKER 1: SPEC173 runs only in a change that has design.md, so a fast-lane change without one passes --gate design, every later gate and archive.
- BLOCKER 2: citations split in two. A prose Addresses line names a requirement of the change (SPEC172). An element's Addresses line names a requirement a living spec defines or the change adds, and none it removes (new SPEC175). So a modified element keeps its citations of untouched requirements, and a new element may cite an existing one.
- The fast lane is no proposal.md, plus exactly one ADDED or MODIFIED requirement and a Board line in deltas.md (SPEC136); anything else needs design.md. The edit hook treats the fast lane like any other change: it needs the spec gate passed, and the design gate passed or carrying a not-applicable record that counts. A change names its task in one place: the Board line of proposal.md, or on the fast lane that of deltas.md (SPEC130 elsewhere).
- Not-applicable records: for a gate whose owner setting is true, the record counts only with "; owner <comment link>", and "owner n/a" never counts. The spec gate is never not applicable.
- Archive runs every lint rule and the rules of --gate design on the change (SPEC121, SPEC136, SPEC146, SPEC170, SPEC173, SPEC174). SPEC182 now uses the wording of SPEC112. Fences must close (SPEC171, SPEC180).
- Defined: an empty Addresses line; that a REMOVED block holds only Based on and Reason; a second Based on line; a second "## Elements"; a final line feed on archive; that the prefix decides an element's context. Also: SPEC180 in the git-argument sentence, the --change change marked planned, and the wrapping evened out.
- TASK-185.8, TASK-185.9, TASK-185.10, TASK-185.14 and TASK-185.15 updated with the CLI.

Personal-layer brief, additions:
11. Every agent that the locked check lists name (spec-review, domain-review, architect-review, security-reviewer) must exist in the personal-layer release that ships the lock. The personal layer this repository pins has no spec-review agent yet.
12. Fast lane: no proposal.md, so deltas.md holds a "Board: <task id>" line between its heading and its first section, and exactly one ADDED or MODIFIED requirement. A removal is never on the fast lane.
13. Not-applicable records of gates the owner approves (spec, design and plan by default) end with "; owner <comment link>". On the fast lane, gate 5 (plan) needs it too, and the spec gate is never recorded not applicable.
14. formats.md: an element's Addresses line may cite any living requirement or one the change adds; a prose Addresses line cites only requirements of the change. An element need not cite any. Fences in design.md and architecture.md must close.

Personal-layer brief, addition 15 (re-review of PR #132): the personal layer must not write a Board: line in a fast-lane deltas.md until the alz release that ships TASK-185.15. Until then, the built alz spec lint reports any text before the first section of deltas.md as SPEC130, so the fast-lane Board line of formats.md and gr-spec §6 ships together with, or after, that release.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The owner approved the spec text of LAYERING-SPEC §7.15 and §9.6 and decision-59 in session on 2026-12-31; PR #132 merged as b778ed4 after two architecture reviews with no blocker left and green CI. Follow-up work: TASK-185.14 (eighth gate in the workflow code) and TASK-185.15 (design lint rules); personal layer PL-28.
<!-- SECTION:FINAL_SUMMARY:END -->
