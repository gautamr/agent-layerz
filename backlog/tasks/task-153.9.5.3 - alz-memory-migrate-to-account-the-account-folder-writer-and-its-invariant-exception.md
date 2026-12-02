---
id: TASK-153.9.5.3
title: >-
  alz memory migrate --to account: the account-folder writer and its invariant
  exception
status: To Do
assignee: []
created_date: '2026-12-02T01:07:00Z'
updated_date: '2026-12-02T01:40:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 297390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (c), (d), points 2, 3 and 6. The writer into <account>/projects/<key>/memory/ only, through one alz-io capability, with the decision-51 rules in reverse: person only, dry run then --apply <plan> (the digest covers the direction and the target's real path), no overwrite, secret scan, backup in <store>.alz/backup/<UTC time>-to-account/, MEMORY.md replaced by rename only if unchanged and not a link. Exception text in §9.1, AGENTS.md (through .layer/) and the threat-model skill; CHANGELOG. Security review before the PR.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz memory migrate --to account copies store notes into one account folder's key folder with the decision-51 rules, writes nowhere else in the account folder, and command tests prove each; a security review finds no blocker
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 (@implementer, from the review of TASK-153.9.5.1) (1) Guard the forward direction too: a store index that is a link or not a regular file must be refused or reported before it is read into a StoreSnapshot (StoreSnapshot::with_unreplaceable_index exists for the target side only; the store as a source has no such state). (2) Target::AccountKey must only be built with the store as its one source folder. The core's plan_to takes any sources, so encode it in the types: a reverse-only constructor (for example a function that takes the store's SourceRead and the account snapshot and returns the plan) so a plan to an account cannot be made from account folders. (3) The plan's report text is still the forward one: plan_lines header and apply hint, the backup folder suffix -to-account, the ledger by real path.
<!-- SECTION:NOTES:END -->
