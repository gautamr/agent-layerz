---
id: decision-50
title: >-
  The Claude adapter denies the PowerShell tool as a whole when the stack has a
  bash deny rule, instead of mirroring bash rules (supersedes decision-49,
  TASK-151.7)
date: '2026-11-30T15:33:00Z'
status: accepted
---

## Context

decision-49 (TASK-151.7) chose to write every `bash:` permission rule as `Bash(p)` followed by
`PowerShell(p)`, and every Bash hook matcher as `Bash|PowerShell`. A security review of the built
branch on 2026-11-30 found three problems with it:

- Mirroring allow rules can widen access. Inside the arguments of an allowed command, PowerShell
  evaluates code with no separator: `git log (Remove-Item ...)`, `$(...)` subexpressions,
  expandable strings and .NET method calls. The docs record splitting only on `|`, `;`, `&&` and
  `||` (target-facts §21 PS1), so `PowerShell(git log*)` may approve such a command. This is
  unverified, but plausible.
- Any scoped `PowerShell(...)` rule switches the PowerShell tool back on where Git Bash is
  installed (§21 PS3). Before decision-49, a Bash deny switched it off there. Prefix denies are
  then the only guard, and PowerShell has many re-spellings of a denied command (`& git push`,
  `git.exe push`, `iex '...'`, `Start-Process`). For teams that require Git for Windows, this
  made the posture weaker.
- Hooks on `bash` that answer allow would silently start receiving PowerShell commands.

The deny floor itself was intact. A bare `PowerShell` deny loads without a message (§21 PS1,
SMOKE on macOS). No setting forces the Bash tool, and setting the environment variable that
switches PowerShell off stops Claude Code on Windows without Git Bash (§21 PS4).

## Decision

Accepted by the owner on 2026-11-30. It supersedes decision-49.

- When the merged stack holds at least one `bash:` deny rule, the Claude adapter adds one bare
  `PowerShell` entry to `permissions.deny`, which blocks every PowerShell command. No `bash:`
  rule (allow, ask or deny) and no hook matcher is mirrored onto PowerShell.
- Where Git Bash is installed, which teams are told to require, Claude keeps using the Bash
  tool, and the Bash rules apply as before. Without Git Bash, Claude has no shell instead of an
  unguarded one: it fails closed, and the fix is to install Git for Windows.
- The coverage report treats the stack's shell deny rules as expressed for the PowerShell tool
  through the bare deny.
- A stack with no `bash:` deny rule gets no PowerShell entry, so its output is unchanged.

## Consequences

- Generated `.claude/settings.json` gains one deny entry for every stack with a shell deny rule.
  This is user-facing, so it needs a minor version (0.4.0) and a CHANGELOG entry.
- Teammates on native Windows without Git for Windows cannot run shell commands through Claude.
  The teammate guide and the README must say that Git for Windows is required.
- Whether the bare deny blocks PowerShell commands on native Windows, and whether Claude then
  offers no shell rather than failing, goes into the Windows smoke run (TASK-151.8).
- An opt-out for a stack that deliberately wants PowerShell, a neutral `powershell` tool, and an
  agent's own `bash` tool (TASK-151.11) stay out of scope until someone needs them.
