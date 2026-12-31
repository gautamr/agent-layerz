---
id: TASK-185.3
title: 'alz spec archive: merge a change into the living specs and refuse on conflict'
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-31T10:18:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.2
  - TASK-185.15
parent_task_id: TASK-185
priority: medium
type: feature
ordinal: 343390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the change model a living spec changes only when a finished change is archived. Merging deltas by hand drops or duplicates requirements and lets two changes overwrite each other, which is the spec-to-code drift the method exists to prevent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz spec archive merges the ADDED, MODIFIED and REMOVED requirements of one change into its capability specs, with byte-identical output for the same inputs
- [ ] #2 It refuses, with a rule id and no file changed, when an ADDED id already exists, a MODIFIED or REMOVED id is missing, or a target requirement changed after the change was proposed
- [ ] #3 Removed ids stay recorded so lint refuses their reuse, and the archived change keeps a pointer to its board task
- [ ] #4 A dry run prints the merge without writing; writes go only through the repository-root capability; a security review finds no blocker
- [ ] #5 It merges the architecture deltas of the change's design.md into each context's specs/<context>/architecture.md, creating the file for a context's first element, and refuses with SPEC304 when an element changed after its Based on commit (decision-59)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-28 (owner, through TASK-185.1; decision-58): alz spec archive may rewrite spec.md and move change folders, only inside specs/, refusing on conflict and printing the diff before it writes. LAYERING-SPEC §4.3, §4.5 and §9.6 "Archive" state this as the one exception to never overwriting a file alz did not generate. The repository invariant "Never overwrite a file the tool did not generate" (AGENTS.md Invariants, generated from .layer/) changes with this task: add the archive exception to the .layer/ source and rebuild with mise run alz:build in the same pull request.

2026-12-31 (TASK-185.13, decision-59): archive also merges the architecture deltas of design.md (## Architecture ADDED, MODIFIED and REMOVED, element blocks ARC-<PREFIX>-<number>) into specs/<context>/architecture.md under ## Elements, the same way as requirement deltas, without their Based on and Was lines. It creates the file for a context's first element, as LAYERING-SPEC §9.6 "Archive" gives its bytes. It reads architecture.md at each element's Based on commit with the same hardened git cat-file call, and a changed element is SPEC304 (role architect). Before writing it runs the design gate's rules SPEC170, SPEC173 and SPEC174 on the change, and SPEC182 and SPEC184 for elements. The archive exception now covers architecture.md too, still only inside specs/: update the .layer/ invariant text accordingly. Depends on TASK-185.15 for the element parser.

2026-12-31 (review of PR #132, decision-59): before writing, archive runs every lint rule and, on the change, the rules of --gate design, those of the spec gate included (SPEC121, SPEC136, SPEC146, SPEC170, SPEC173, SPEC174). A modified element keeps its Addresses lines of requirements the change does not touch (SPEC175 allows them). A file that does not end with a line feed gets one before archive adds anything at its end. SPEC180 checked the element's Based on commit, which is what makes it safe as a git argument.
<!-- SECTION:NOTES:END -->
