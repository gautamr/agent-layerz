---
id: TASK-180.6
title: >-
  Release alz with the docs check, with release notes that say what each rule
  blocks
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-23T11:10:00Z'
labels:
  - area:release
milestone: m-6
dependencies:
  - TASK-180.5
parent_task_id: TASK-180
priority: high
type: chore
ordinal: 336390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The client hub bumps its layer ref once this release is out, and the personal-layer release that adds the documentation skills pins it. Releases are published only by CI from the owner's tag. This release also proves TASK-179 AC #1 (packages on a real release).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The release pull request bumps the version and dates the CHANGELOG; the release notes list each docs rule ID and what it blocks (diff)
- [ ] #2 CI publishes the release from the owner's tag; checksums and attestation verify and the published binary reports the new version (command output)
- [ ] #3 The client-hub session that asked for this is told the version (message)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: if TASK-182 is done by then, use its reconcile step in this release pull request; do not hold this release for it, because the client hub waits for the docs check.
<!-- SECTION:NOTES:END -->
