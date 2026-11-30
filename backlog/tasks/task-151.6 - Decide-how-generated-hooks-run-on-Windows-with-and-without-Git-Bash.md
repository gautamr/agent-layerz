---
id: TASK-151.6
title: Decide how generated hooks run on Windows with and without Git Bash
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T09:49:00Z'
labels:
  - area:spec
  - area:windows
  - discovered
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: high
ordinal: 258390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The Claude adapter (crates/alz-target-claude/src/hooks.rs) writes a script hook as a shell-form command, "\"${CLAUDE_PROJECT_DIR}/<path>\"", with no shell and no args, and on_fail: deny as onFailure: block. Per docs/target-facts.md section 18: with Git Bash, Claude Code runs it as bash <command> with CLAUDE_PROJECT_DIR in C:/ form, which works with spaces (W1, W5, W6). Git for Windows is optional for Claude Code (W4); without it the hook runs in PowerShell, which prints a command made only of quoted strings instead of running it, so the hook fails and a PreToolUse guard blocks every call it matches (W9). Decide: require Git for Windows (teammate guide, alz doctor), emit shell: bash so the failure names Git Bash, emit exec form (command bash, args [path]), or another option; state it in spec section 7.5. A change to generated output is user-facing and needs a version bump and a CHANGELOG entry.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec section 7.5 states which shell a generated hook runs in on native Windows and what a session without Git Bash does with it
- [ ] #2 The Claude adapter's rendered settings.json follows the spec, proven by an adapter test
- [ ] #3 Rows W1, W5, W6 and W9 of docs/target-facts.md section 18 are SMOKE before the change ships, or the plan records why DOCS and SOURCE suffice
- [ ] #4 CHANGELOG.md notes the generated-output change and the version it ships in
<!-- AC:END -->
