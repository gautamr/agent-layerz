---
id: TASK-185.3
title: 'alz spec archive: merge a change into the living specs and refuse on conflict'
status: In Progress
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2027-01-01T07:28:00Z'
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

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Split (owner, 2027-01-01; decision-60)
This task is the parent of two pull requests. Its acceptance criteria hold when both are done.
- TASK-185.3.1: the archive plan in alz-core, pure: the Checked, Reconciled and ArchivePlan states, the merge byte for byte, the conflict check through a History port (SPEC301, SPEC302, SPEC304), the link rewrite (SPEC307), SPEC303, the history cap (SPEC306), the read-back (SPEC305), the lint of the merged store, and their laws.
- TASK-185.3.2, after TASK-185.3.1: the hardened git read, the clock, the lock, the write protocol and its undo, `alz spec archive <id> [--dry-run]` with its output and exit codes, the .layer/ invariant, the docs and the security review.
- TASK-185.16 (follow-up, discovered): a lint rule for a fenced code block that does not close inside its requirement block in spec.md or deltas.md.
- TASK-186 (discovered in review): the same empty GIT_ALLOW_PROTOCOL for the tree reads of §6, since git honours GIT_NO_LAZY_FETCH only from 2.45.

### Where the design lives
- The contract: docs/LAYERING-SPEC.md §9.6 "Archive" (all seven owner answers, marked planned for TASK-185.3.1 and TASK-185.3.2), §4.3, §4.5, §9.6 "Links", "Limits", the rule catalogue (SPEC302 widened, SPEC305 to SPEC307 new) and the §10 row.
- The decision: decision-60, citing decision-58 item 7 and decision-59 item 4; its items 8 to 15 are the refinements from the architecture and security reviews of 2027-01-01.
- The git facts: docs/target-facts.md §22.
- The plans: on TASK-185.3.1 and TASK-185.3.2. The first, single plan of this card, with the seven owner questions, is in the history of this file (commit "docs(spec): plan for alz spec archive (task-185.3)").

### Criteria by subtask
- #1 merge bytes and determinism: TASK-185.3.1 (plan), TASK-185.3.2 (command and tree).
- #2 refusals with a rule id and no file changed: TASK-185.3.1 (rules), TASK-185.3.2 (no file changed, tree compare).
- #3 removed ids recorded and the board pointer kept: TASK-185.3.1.
- #4 dry run, the repository-root capability and the security review: TASK-185.3.2.
- #5 the architecture deltas and SPEC304: TASK-185.3.1.

### Release
The command is new and changes no layer format, generated file or lock: a minor release through TASK-185.12, which depends on TASK-185.3.2 and TASK-185.16. CI that runs archive needs the full history (fetch-depth 0).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-28 (owner, through TASK-185.1; decision-58): alz spec archive may rewrite spec.md and move change folders, only inside specs/, refusing on conflict and printing the diff before it writes. LAYERING-SPEC §4.3, §4.5 and §9.6 "Archive" state this as the one exception to never overwriting a file alz did not generate. The repository invariant "Never overwrite a file the tool did not generate" (AGENTS.md Invariants, generated from .layer/) changes with this task: add the archive exception to the .layer/ source and rebuild with mise run alz:build in the same pull request.

2026-12-31 (TASK-185.13, decision-59): archive also merges the architecture deltas of design.md (## Architecture ADDED, MODIFIED and REMOVED, element blocks ARC-<PREFIX>-<number>) into specs/<context>/architecture.md under ## Elements, the same way as requirement deltas, without their Based on and Was lines. It creates the file for a context's first element, as LAYERING-SPEC §9.6 "Archive" gives its bytes. It reads architecture.md at each element's Based on commit with the same hardened git cat-file call, and a changed element is SPEC304 (role architect). Before writing it runs the design gate's rules SPEC170, SPEC173 and SPEC174 on the change, and SPEC182 and SPEC184 for elements. The archive exception now covers architecture.md too, still only inside specs/: update the .layer/ invariant text accordingly. Depends on TASK-185.15 for the element parser.

2026-12-31 (review of PR #132, decision-59): before writing, archive runs every lint rule and, on the change, the rules of --gate design, those of the spec gate included (SPEC121, SPEC136, SPEC146, SPEC170, SPEC173, SPEC174). A modified element keeps its Addresses lines of requirements the change does not touch (SPEC175 allows them). A file that does not end with a line feed gets one before archive adds anything at its end. SPEC180 checked the element's Based on commit, which is what makes it safe as a git argument.

2027-01-01: the owner approved the archive spec text and decision-60 (PR #137, 02a4494), including the 64-read cap of SPEC306.
<!-- SECTION:NOTES:END -->
