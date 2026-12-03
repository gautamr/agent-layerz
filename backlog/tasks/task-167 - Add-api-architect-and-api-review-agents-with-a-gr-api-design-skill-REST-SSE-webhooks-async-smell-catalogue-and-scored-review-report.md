---
id: TASK-167
title: >-
  Add api-architect and api-review agents with a gr-api-design skill (REST, SSE,
  webhooks, async; smell catalogue and scored review report)
status: To Do
assignee: []
created_date: '2026-12-03T06:36:00Z'
labels:
  - area:personal-layer
dependencies: []
priority: medium
ordinal: 301390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner-approved on 2026-12-03 (requested from another session). An API design and review skill for HTTP APIs: REST, SSE streaming, webhooks and async request-reply, with notes for GraphQL and gRPC. Two agents use it: api-architect designs contracts; api-review is a read-only reviewer that detects API smells and writes a detailed report with a score. The skill is built from current standards (RFC 9110, 9205, 9457, 9745, 8594, OpenAPI 3.1/3.2, the WHATWG SSE spec, OWASP API Top 10 2023), the published practice of leading API providers (versioning, deprecation, lifecycle), books and peer-reviewed smell research. It is client-neutral because the personal layer is public; a client adds a profile at docs/standards/api.md. Built by the requesting hub session under its personal-layer exception and reviewed by architect-review; this card only tracks it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A gr-api-design skill with references: resource modelling and naming; HTTP semantics and status codes; errors (RFC 9457); pagination, filtering and caching; evolution, versioning and deprecation; security (OWASP API Top 10 2023); streaming and async (SSE, webhooks, long-running operations); a review checklist. Every rule cites its source, and a sources file keeps every reference with its access date
- [ ] #2 A smell catalogue with stable IDs; each smell has a detection heuristic, a default severity, a fix and a source
- [ ] #3 A scoring model: category weights, deductions by severity, and caps when a BLOCKER is found; the skill states which weights rest on evidence and which on judgement
- [ ] #4 A report template: summary, score card, findings in delivery-protocol format, and checks not run
- [ ] #5 An api-architect agent that builds and an api-review agent that is read-only and never reviews its own work; both use profiles (client hub, then repository) the same way gr-postgres does
- [ ] #6 Optional evidence tools (an OpenAPI linter, a breaking-change diff) are pinned through mise; the skill says what each can and cannot detect, and a review without them states which checks did not run
- [ ] #7 Evals: trigger queries and at least three review cases with graders, in the claude plugin eval layout; existing tests pass
- [ ] #8 A maintenance section on how the skill improves over time
<!-- AC:END -->
