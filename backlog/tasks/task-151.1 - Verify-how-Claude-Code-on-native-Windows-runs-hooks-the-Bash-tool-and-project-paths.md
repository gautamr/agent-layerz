---
id: TASK-151.1
title: >-
  Verify how Claude Code on native Windows runs hooks, the Bash tool and project
  paths
status: In Progress
assignee:
  - '@architect'
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T09:51:00Z'
labels:
  - area:spec
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: high
ordinal: 253390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The pilot team uses native Windows. Before the adapter or any layer relies on it, docs/target-facts.md must say how Claude Code runs hook commands there: which shell (Git Bash or PowerShell, the defaultShell setting), whether Git for Windows is required, how ${CLAUDE_PROJECT_DIR} expands (backslashes, spaces) inside a quoted hook command, and what a hook with onFailure: block does when its script cannot start or a tool such as jq is missing. Follow the verify-target-fact skill. A SMOKE row needs a Windows machine or a windows-latest runner; record DOCS rows first if neither is available yet.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/target-facts.md has a row for each of: the shell that runs hook commands, the Git for Windows requirement, the expansion of ${CLAUDE_PROJECT_DIR} in a hook command, and a blocking hook that cannot start; each row names its source and level
- [x] #2 Every adapter output the pilot relies on that conflicts with a recorded fact has a follow-up task
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Evidence (2026-11-30, Claude Code 2.1.326 on macOS; no Windows machine). Docs fetched with curl from code.claude.com/docs/en/{setup,hooks,tools-reference,settings-reference,env-vars,troubleshoot-install,desktop-wsl}.md and the changelog (main, newest 2.1.332). SOURCE (bundle): strings of the installed 2.1.326 binary, the hook runner read for its Windows branches. Rows W1 to W12 are in docs/target-facts.md section 18 in the TASK-151.1 worktree, uncommitted. The board lives in the main checkout (TASK-151 and m-9 are not yet committed), so the board edits went there through BACKLOG_CWD.

Follow-ups filed: TASK-151.5 (personal-layer path guards on Windows paths, jq), TASK-151.6 (shell and form of generated hooks with and without Git Bash), TASK-151.7 (PowerShell tool vs Bash-only rules and matchers), TASK-151.8 (run the smoke steps below). Line endings stay with TASK-151.2.

### Windows smoke steps (for TASK-151.8)
S0 Setup. Windows 11 or a windows-latest runner; Git for Windows (the runner has it in C:\Program Files\Git); Claude Code 2.1.326 or later from PowerShell: irm https://claude.ai/install.ps1 | iex. Record claude --version, git --version and the Windows build. Fixture in a folder with a space: C:\alz smoke\repo, git init, and .gitattributes with '*.sh text eol=lf'. Write files with LF endings. Steps S1 to S5 need a model turn, so a logged-in teammate (or an API key secret on a runner: owner decision). S6 needs no login: set CLAUDE_CONFIG_DIR and USERPROFILE to empty temporary folders and read only the init event.
S1 Shell and project path (W1, W5, W7). .claude/hooks/probe.sh: '#!/usr/bin/env bash', then 'cat > "$CLAUDE_PROJECT_DIR/probe-stdin.json"', then printf '%s\n' "BASH=$BASH_VERSION" "DIR=$CLAUDE_PROJECT_DIR" "PWD=$PWD" "ZERO=$0" > "$CLAUDE_PROJECT_DIR/probe-out.txt", then 'exit 0'. .claude/settings.json: PreToolUse, matcher Edit|Write, one command hook whose command is exactly what alz writes: "\"${CLAUDE_PROJECT_DIR}/.claude/hooks/probe.sh\"", timeout 10, onFailure block. Run in the repo: claude -p "Create hello.txt containing MARKER-WIN-HOOK" --allowedTools Write --max-turns 3 --debug-file debug.txt. Expect: hello.txt exists; BASH non-empty; DIR = C:/alz smoke/repo (forward slashes, drive letter); PWD form recorded; probe-stdin.json has file_path C:\\alz smoke\\repo\\hello.txt.
S2 No exec bit, no shebang (W6). Remove the shebang line, run git update-index --chmod=-x .claude/hooks/probe.sh, repeat S1. Expect the same result.
S3 Blocking guard that cannot decide (W8, W12). In Git Bash run 'command -v jq' and record. Replace probe.sh with a script that runs 'jq -r .tool_input.file_path' and exits 1 when jq fails; with jq absent from PATH repeat S1. Expect Write blocked with 'failed; blocking because onFailure is "block"'. Then point the command at a missing script: expect blocked as well.
S4 No Git Bash (W3, W4, W9). On a throwaway runner only: rename C:\Program Files\Git and remove every Git folder from PATH; start a new session; repeat S1. Expect the Write blocked, with 'blocking because Git Bash wasn't found' or 'PowerShell started no program' in the error or debug.txt. Restore afterwards.
S5 CRLF (W10). Commit probe.sh, clone with git clone -c core.autocrlf=true into a second folder without the .gitattributes line, repeat S1 there. Record the error and exit code.
S6 PowerShell tool (W3), no login. With Git Bash: claude -p hi --max-turns 1 --output-format stream-json --verbose; record whether tools in the init event has Bash and PowerShell. Add permissions.deny ["Bash(cargo publish*)"] to .claude/settings.json, repeat, record whether PowerShell is still listed and any startup warning. Repeat with env CLAUDE_CODE_USE_POWERSHELL_TOOL=1.
S7 WSL (W11). In WSL 2 Ubuntu, clone the repo under /home and once under /mnt/c, run S1 in each; expect DIR to be a Linux path and record the result under /mnt/c.
Write each result as a SMOKE row in target-facts section 18 with the versions from S0.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Recorded rows W1 to W12 in docs/target-facts.md section 18 (worktree of this task, uncommitted): DOCS from the official docs and changelog, SOURCE (bundle) from the installed 2.1.326 binary, UNVERIFIED for CRLF and jq. None is SMOKE: no Windows machine. Smoke steps S0 to S7 are in the notes; TASK-151.8 runs them. Conflicts filed: TASK-151.5 (personal-layer path guards and jq), TASK-151.6 (generated hook shell and form without Git Bash), TASK-151.7 (Bash-only rules and matchers vs the PowerShell tool); line endings stay with TASK-151.2. No code or spec changed; nothing committed. Left In Progress until a review.
<!-- SECTION:FINAL_SUMMARY:END -->
