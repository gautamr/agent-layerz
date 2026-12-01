---
id: TASK-153.7
title: Memory provider contract, and the migrate, digest, curate and forget verbs
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T12:15:00Z'
updated_date: '2026-12-01T03:32:00Z'
labels:
  - area:memory
  - area:spec
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: low
ordinal: 284390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-47 (d) and (g). A versioned contract in the style of decision-40, so an external memory store can supply the store path, the restore output and the lifecycle verbs, while alz keeps the wiring. Migrate and digest read account folders, which §9.1 forbids today; the owner decides per feature (2026-11-30). Each writes into a review inbox, with a backup and a ledger.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The contract is specified with its version and conformance check
- [ ] #2 Each verb that would read account folders has an owner decision before it is built
<!-- AC:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-01T03:32:00Z

---

decision-51 (proposed, TASK-153.9) makes migrate the provider contract's first verb: planning is a pure core function, the built-in file provider applies the plan, a provider receives the notes alz read and the plan, and the account-folder read stays in alz. It also proposes that Claude auto memory goes into the store root, not inbox/; inbox/ stays for the digest.

---
<!-- COMMENTS:END -->
