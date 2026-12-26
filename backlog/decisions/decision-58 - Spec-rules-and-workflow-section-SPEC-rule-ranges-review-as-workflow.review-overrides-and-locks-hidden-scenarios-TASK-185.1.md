---
id: decision-58
title: >-
  Spec rules and workflow section: SPEC rule ranges, review as workflow.review,
  overrides and locks, hidden scenarios (TASK-185.1)
date: '2026-12-26T04:51:00Z'
status: proposed
---
## Context

decision-57 settles the method: a spec-anchored change model with REQ ids, contract first, generic intake and hidden scenarios. TASK-185.1 turns it into the contract alz builds from (LAYERING-SPEC §7.15 Workflow and §9.6 Spec rules, both planned), following the personal layer's gr-spec skill and its companions (personal-layer PR, not merged yet). Several choices are not fixed by the skill or the owner's brief and are made here so that TASK-185.2 to TASK-185.9 and TASK-56 build one thing. Proposed until the owner approves the spec section (TASK-185.1 AC5).

## Decision

1. **Rule ids.** One prefix, SPEC, with a range per command: SPEC1xx lint, SPEC2xx trace, SPEC3xx archive, SPEC4xx contract, SPEC9xx files no command can read. An id is never reused. The only other rule prefix in the spec is DOC (decision-55), so nothing collides. The catalogue's Role column is the gr-spec §8 role that owns the fix, used to route a finding.
2. **Grammars without repository-built patterns.** Requirement ids are `REQ-<PREFIX>-<number>` with a prefix of 2 to 10 upper-case ASCII letters and digits starting with a letter, and one spelling per number (three digits up to 999, then no leading zero). EARS shapes, scenario steps, the clarification marker, the delta grammar and intake tables are fixed texts matched in linear time; prefixes from `specs/README.md` are compared as strings. Findings print only paths, lines, rule ids and grammar-checked ids and names.
3. **Strict first.** Where the skill is silent the stricter reading is chosen, because loosening later breaks no spec: Where clauses stand alone; `And` never follows When; an intake Requirement cell holds one id, `needs requirement` or one marker; `Based on:` is a full commit id; images are PNG.
4. **Hidden scenarios.** Readers are named only by `workflow.hidden_scenarios.readers`, empty by default, so alz names no agent; every other agent, the main session included, is denied by the hooks of TASK-185.7. The spec commands read `specs/scenarios/` only with `--scenarios` and print nothing about it otherwise. This is a guard for agents that follow instructions, not a security boundary.
5. **The workflow section** is `workflow` in a layer's `layer.yaml`, set by any layer and not by the repository's stack manifest. Its seven gates are fixed (set, ids, order); layers configure agents, checks, owner approval and coverage thresholds. A later layer may tighten freely; any other change to a key an earlier layer set needs an `overrides` entry with a reason, which lint and build report; a `locked` key can only be tightened. Defaults bind only where no layer sets a key.
6. **Review (TASK-56).** The review policy is `workflow.review`, not a section of its own. TASK-56's `gate` field is named `blocks`, a locked reviewer is a key path in `locked`, and removing a reviewer is an override. Inside a change the review of the parent task belongs to the verify gate; outside a change it gates its unit as TASK-56 says. The gates and the review take effect separately, so a repository without a spec store can set only the review.
7. **Archive** writes `spec.md` files and moves change folders under `specs/`, the one place alz writes repository content it did not generate, only through `alz spec archive` and never through the build. Its Based on check reads `spec.md` at the commit with one hardened `git cat-file blob` per file and commit.

Alternatives considered: one prefix per command (LINT, TRACE) rather than ranges, rejected because the skills cite one family; a separate `workflow.yaml` layer file, rejected because the owner's brief names a layer.yaml section; review as a sibling section that a gate references, rejected because decision-57 makes it one gate of the workflow; defaults counted as an earlier value (so the first layer would need overrides to weaken them), left as an owner question.

## Consequences

- TASK-185.2 to TASK-185.5 build the SPEC rules from §9.6, one test per rule; TASK-185.6 builds §7.15; TASK-185.7 and 185.9 build the hooks after recording their target facts.
- TASK-56.1 specifies the review schema inside §7.15 "Review" instead of a section of its own; its description and dependencies need the owner's update (TASK-56.2 and 56.3 build on TASK-185.6's parser and merge).
- The repository invariant "never overwrite a file the tool did not generate" needs an explicit exception for `alz spec archive` under `specs/`, added to the repo layer with TASK-185.3.
- A layer that sets `workflow` needs the minor release that adds it; a stack that sets it gets a generated Workflow section in AGENTS.md and new hooks, which a release note announces. The spec commands are new commands in a minor release (TASK-185.12).
- The personal layer's gr-spec formats should state what this spec had to assume: the form of a not-applicable gate record, how a requirement is marked client-only, and which intake files a change uses (TASK-185.1 notes).
