---
id: decision-59
title: 'Design gate: design.md and a living architecture per context'
date: '2026-12-31T09:56:00Z'
status: accepted
---
## Context

decision-57 made a change's `design.md` optional, with no gate and no review, and decision-58 fixed seven gates: sources, spec, contract, plan, build, verify, release. On 2026-12-31 the owner set the direction that the spec and the architecture design are the most vital pieces of the method and get the most time: after the sources and the spec, an architecture design document is written and reviewed before anything else. The owner answered five questions the same day, and the coordinator recorded them: (1) a new gate, design (Design ready), between spec and contract, written by the architect; (2) design lives in two places, the change's `specs/changes/<id>/design.md` and a living architecture per context that archive updates from the design's lasting parts, in the spirit of the spec deltas (stable ids, ADDED, MODIFIED and REMOVED, refusal on conflict), with design.md citing the requirement ids it addresses; (3) the design gate passes only when architect-review, security-reviewer and domain-review each report no blocker in a fresh context, and then the owner approves; (4) the spec gate passes only when spec-review and domain-review report no blocker in fresh contexts and `alz spec lint` is clean, and then the owner approves; (5) only a fast-lane change may record the design gate as not applicable, with a reason the owner approves. TASK-185.13 writes this into LAYERING-SPEC §7.15 and §9.6; the choices below are the architect's where the answers left room.

## Decision

This amends decision-57 (the gate set and order, and design.md as optional) and decision-58 (seven gates, the owner defaults, the locks of the personal layer, and the archive exception).

1. **Eight gates.** sources, spec, design, contract, plan, build, verify, release. Design is gate 3, "Design ready", the architect's phase. The set, ids and order stay fixed. Gate records are read by number and name, and a record whose name is not its number's counts as no record, so a record written with the seven-gate numbering is never read as another gate's.
2. **design.md.** A change's `design.md` holds prose that explains this change only (options, migration steps, risks, test strategy), which stays in the archived change, and *architecture deltas*, its lasting parts: element blocks under `## Architecture ADDED`, `## Architecture MODIFIED` and `## Architecture REMOVED`. A level-2 heading that starts with "Architecture" and is none of the three is an error, so a misspelt section is never left out of the merge.
3. **Elements.** A lasting part is an element with the id `ARC-<PREFIX>-<number>`, the context's prefix and the number grammar of requirement ids; it is never changed or reused. MODIFIED and REMOVED elements carry `Based on: <commit>` of the context's architecture, MODIFIED a `Was:` line and REMOVED a `Reason:` line, as requirement deltas do.
4. **The living architecture** is `specs/<context>/architecture.md`: element blocks under `## Elements` and free prose. `alz spec archive` merges the architecture deltas into it as it merges requirement deltas into `spec.md`, creates it for a context's first element, and refuses when an element changed after its Based on commit (SPEC304). The archive exception of decision-58 item 7 widens to `architecture.md`, still only inside `specs/`, with the diff printed first.
5. **Citations.** Only `Addresses: <ids>` lines cite; an id in prose does not. A cited id must be a requirement the change touches; an element that outlives the change cites no requirement the change removes; from the design gate on, every ADDED and MODIFIED requirement is cited, and no living element is left addressing a requirement the change removes. There is no design coverage threshold: the check is all or nothing, so no override can lower it.
6. **Fast lane.** A change folder without `proposal.md` is on the fast lane, and from the spec gate on it holds exactly one ADDED or MODIFIED requirement (SPEC136), so leaving out the proposal cannot take a larger change past the design gate. Only such a change may record the design gate as not applicable, and that record counts only when it ends with the owner's approval: `Gate 3 Design ready: not applicable; <reason>; owner <comment link>`.
7. **Defaults and locks.** The owner approves the spec, design and plan gates by default. alz still names no agent (decision-58): the check lists stay empty by default, and the personal layer sets `gates.spec.checks: [spec-review, domain-review]` and `gates.design.checks: [architect-review, security-reviewer, domain-review]` and locks `gates.spec.owner`, `gates.spec.checks`, `gates.design.owner`, `gates.design.checks`, `gates.plan.owner` and `hidden_scenarios`. A later layer may add a reviewer and may neither remove one nor waive the owner.
8. **Edits key on the design gate.** The edit hook warns about, or refuses, a code edit under a task whose change has not passed the design gate, not the spec gate, so no code is written before the design is approved. A fast-lane change is still never refused.
9. **Rule ids.** SPEC136 (fast lane), SPEC170 to SPEC174 (design.md and its citations), SPEC180 to SPEC185 (elements) and SPEC304 (element conflict) are new. The architect owns their fixes, which is why they do not reuse the requirement rules that the domain expert owns. SPEC302 widens to the architecture, and its role becomes author.

## Alternatives

- **alz defaults that name the reviewers**, as the brief first put it: rejected, because decision-58 keeps alz from naming agents, and a stack without those agents would render reviewers it does not have. For this owner the effect is the same, since the personal layer sets and locks the lists.
- **A separate architecture deltas file per change**, beside `deltas.md`: rejected, because the owner asked for design.md with its lasting parts marked, and one file keeps the reasoning beside the parts it produces.
- **Lasting parts marked inline** (a marker per paragraph): rejected, because sections with id headings parse in linear time, show in review and merge like requirement blocks.
- **A design coverage measure in trace**: rejected (item 5).
- **Keeping the spec gate as the edit gate**: rejected (item 8).

## Consequences

- **User-facing.** The generated Workflow section of `AGENTS.md` changes for every stack that sets `workflow`: eight gates, and an edits line that names the design gate. A layer that sets `gates.design` needs the alz that adds it, and an older alz refuses that layer. TASK-185.12 ships this as a minor release with a release note, and so does any release that ships the seven-gate section first.
- Until TASK-185.15, today's `alz spec lint` reports a `specs/<context>/architecture.md` as SPEC102, outside the layout.
- The personal layer renumbers the gr-spec gates and adds the design format, the architect phase and the design reviewers. It sets and locks `workflow` only once an alz release has the design gate (brief in the TASK-185.13 notes).
- TASK-185's second criterion counts three owner approvals: spec, design and plan.
- Gate records of changes in flight that use the seven-gate numbering are rewritten, or alz reads them as missing.
- Work: TASK-185.13 (spec and this decision), TASK-185.14 (the eighth gate in the workflow code), TASK-185.15 (the design lint rules), and additions to TASK-185.3 (archive), TASK-185.7 and TASK-185.9 (edit hooks) and TASK-185.12 (release and locks).
