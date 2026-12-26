---
id: decision-57
title: >-
  Spec-driven delivery: a spec-anchored change model with REQ ids, contract
  first and generic intake from any source, mostly design images; the slice
  model is retired
date: '2026-12-26T04:26:00Z'
status: accepted
---
## Context

The owner wants agents to deliver a feature from design to release without ad hoc prompting, and frontend and backend teams to stop going back and forth, by working from a strict spec and a published API contract (owner requirement, 2026-12-25; a client hub pilots it). Spec Kit, Kiro, BMAD, OpenSpec, Tessl and Agent OS were compared (sources read 2026-12-25, listed in TASK-185). None is installed whole: Spec Kit writes repetitive markdown, Kiro is a paid IDE with its own layout, BMAD duplicates role agents and a board, and spec-as-source is unproven. OpenSpec's spec-anchored change model fits brownfield work best.

## Decision

Accepted by the owner, 2026-12-25:

1. Specs live in a client hub, in a specs/ folder at the hub root, because one spec spans several repositories. The producing repository owns the API contract (an OpenAPI bundle); the spec links to it and never restates fields.
2. Requirement ids are REQ-<CONTEXT>-<nnn>, one prefix per bounded context, never changed and never reused.
3. Contract first: the contract change for a new operation is reviewed and published as a draft, with a mock, before any implementation starts.
4. Intake is generic: the method never depends on one kind of source. Most features start from design exports (PNG screens from the design tool), because design-tool MCP servers hit token limits; a design-tool MCP path is supported but optional; written documents and discussions (chat exports, call notes, email threads) are sources too, and one feature may mix several. Every intake item cites its source.
5. The slice model (new-slice, specs/NNN-slug with spec.md, plan.md, review.md and NOTES.md) is retired in favour of the change model: one living spec per capability, changed only through change folders with ADDED, MODIFIED and REMOVED deltas that merge on archive. Borrowed: EARS requirements, the NEEDS CLARIFICATION marker as a hard gate, contracts then failing tests then code, hidden scenarios, analyze and verify steps, and a fast lane for small changes.

## Consequences

- Phase 1 ships the method as personal-layer content (PL-26) with no alz code; phase 2 adds alz spec lint, trace and archive, the workflow section and its hooks (TASK-185); phase 3 adds context packing, evals and a hard block option.
- The use-case id approach of TASK-28.12 and TASK-29 (UC ids) is superseded by REQ ids, and the trace-report skill of PL-24 by spec-verify.
- The review section of TASK-56 becomes one gate of the workflow section; TASK-185.1 settles how.
- Brownfield projects write specs only for the areas a change touches, never as a full backfill.
- decision-57 replaces a draft that was never merged and whose title named only image intake; the owner asked for a title that says intake is generic (2026-12-26).
