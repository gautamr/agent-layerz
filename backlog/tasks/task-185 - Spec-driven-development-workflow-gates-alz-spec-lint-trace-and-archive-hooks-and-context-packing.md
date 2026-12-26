---
id: TASK-185
title: >-
  Spec-driven development: workflow gates, alz spec lint, trace and archive,
  hooks and context packing
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-25T15:14:00Z'
updated_date: '2026-12-25T17:01:00Z'
labels:
  - area:spec
  - area:rust
  - area:cli
  - area:process
milestone: m-6
dependencies: []
references:
  - https://github.com/Fission-AI/OpenSpec
  - https://github.com/github/spec-kit
  - https://kiro.dev/docs/specs
  - https://martinfowler.com/articles/exploring-gen-ai/sdd-3-tools.html
  - https://www.thoughtworks.com/radar/tools/openspec
  - https://factory.strongdm.ai
  - https://alistairmavin.com/ears
priority: high
type: feature
ordinal: 340390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner requirement, 2026-12-25, generic: no client names. Agents should deliver a feature from design to release without ad hoc prompting, and frontend and backend teams should stop going back and forth, by working from a strict spec and a published API contract. The workflow, gates, agents and skills ship as personal-layer content (phase 1, on the personal-layer board); alz adds deterministic checks so any project can adopt it, up to unattended runs. A client hub pilots it on one real feature.

The model, from research of Spec Kit, Kiro, BMAD, OpenSpec, Tessl, Agent OS and a software-factory write-up (sources read 2026-12-25): adapt, do not install. Base: the OpenSpec spec-anchored change model, with one living spec per capability changed only through change folders holding ADDED, MODIFIED and REMOVED deltas that merge on archive. Borrowed: EARS requirements, the NEEDS CLARIFICATION marker as a hard gate, contracts then failing tests then code, hidden scenarios that builders never read, an analyze step before planning and a verify step for drift. Failure modes to design against: spec sprawl and review burden, one heavy flow for every change size (hence a fast lane), agents ignoring the spec or gaming visible tests, and drift between spec and code.

Owner decisions are recorded in the decision filed with this task: specs live in a client hub specs/ folder; the producing repository owns the OpenAPI contract and the spec links to it; requirement ids are REQ-<CONTEXT>-<nnn>, never changed or reused; contract first with a reviewed draft and a mock before implementation; intake is generic, mostly from design exports (PNG screens), also from a design-tool MCP, written documents and discussions; the slice model (new-slice, specs/NNN-slug) is retired.

This supersedes the use-case id approach of TASK-28.12 and TASK-29 (UC ids become REQ ids) and overlaps TASK-56: a review is one gate of the workflow section. Phase 2 starts after the phase-1 pilot has fixed the formats; brownfield projects write specs only for areas a change touches.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A pilot feature in a client hub goes from its sources (design exports, documents or discussions) to release with every gate recorded, as reported back by the hub session
- [ ] #2 The two owner approvals (spec ready, plan ready) are the only human steps besides answering clarification questions
- [ ] #3 alz spec trace reports full coverage for the pilot change
- [ ] #4 Builder agents cannot read the hidden scenarios, proven by a hook test
- [ ] #5 A breaking contract change without a matching delta fails CI
<!-- AC:END -->
