---
id: TASK-177
title: alz account allow can block on a FIFO at a linked allowed.yaml's real name
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T15:25:00Z'
labels:
  - area:security
  - area:rust
  - discovered
dependencies: []
priority: low
type: bug
ordinal: 327390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 2026-12-04 by the security review of TASK-175.3 (pre-existing, not caused by it). StateDir::linked_identity (crates/alz-io/src/account/state_dir.rs) is the only caller of sys::Wait::Allowed and opens the real target of a linked allowed.yaml without O_NONBLOCK or O_NOCTTY. If a FIFO sits at that name, the open blocks before the fstat regular-file check can refuse it. Impact: the person's own alz account allow hangs (a denial of service against oneself, in a person-only command).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 linked_identity opens with Wait::Never, and the Wait::Allowed variant is removed
- [ ] #2 A test with a FIFO at the linked target shows alz account allow refusing promptly instead of blocking
- [ ] #3 mise run rust:check passes
<!-- AC:END -->
