---
id: TASK-180.1
title: >-
  Spec and decision: the docs section of layer.yaml, the hub and repo roles, and
  the docs rule catalogue with stable rule IDs
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-21T14:27:00Z'
labels:
  - area:spec
  - area:docs
  - needs:owner-approval
milestone: m-6
dependencies: []
parent_task_id: TASK-180
priority: high
type: task
ordinal: 331390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Code and the personal-layer documentation skill both cite the rules, so their IDs and meaning are fixed in docs/LAYERING-SPEC.md first. To decide in the plan: which layers may set the docs section and how it merges (security only gets stricter down the stack, so a lower layer should not lift a rule a higher one set; whether allow-list entries belong only in the repository's own manifest); the syntax of history ID patterns such as T-<n> (a template rather than a free regex keeps matching linear on untrusted text); what counts as a raw source (extension, content sniffing or both); how the hub role decides that the sources folder is ignored (reading .gitignore files, or git check-ignore, which runs a subprocess over untrusted config: see the threat-model skill); the default required front matter keys (created, last-reviewed, owner) and date format; read limits on file size and line length; and the exit code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 docs/LAYERING-SPEC.md §5 defines the docs section: role (hub or repo), allowed doc folders, required front matter keys, ignore globs, history ID patterns and allow-list entries (path plus non-empty reason), with defaults, merge rule and validation errors (diff)
- [ ] #2 The spec lists every docs rule with a stable rule ID, the role it applies to, what it blocks and an example finding, as one table the personal-layer documentation skill can cite (diff)
- [ ] #3 §10 states alz check docs, its path:line rule-ID finding format, its exit codes and that alz check runs it (diff)
- [ ] #4 A decision records the choices the description leaves open, proposed and then accepted by the owner (decision ID)
<!-- AC:END -->
