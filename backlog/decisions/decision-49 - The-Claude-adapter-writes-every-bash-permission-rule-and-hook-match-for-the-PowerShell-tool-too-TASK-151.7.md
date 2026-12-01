---
id: decision-49
title: >-
  The Claude adapter writes every bash permission rule and hook match for the
  PowerShell tool too (TASK-151.7)
date: '2026-11-30T14:29:00Z'
status: superseded
---
## Context

On native Windows Claude Code may run shell commands through its PowerShell tool (target-facts §20 W3, §21). The neutral tool `bash` of spec §7.2 maps only to Claude's `Bash` (§8.1), so the adapter writes `bash:git push*` as `Bash(git push*)`, and a hook on `match.tools: [bash]` gets the matcher `Bash`. Then (target-facts §21, DOCS unless noted):

- Windows without Git Bash: there is no `Bash` tool; the PowerShell tool runs every shell command, and no `Bash` rule or `Bash` matcher applies to it (PS2, PS3, PS5). A layer's deny floor such as `bash:git push*` is silently not enforced, which spec §8.0 forbids: a security item a target cannot enforce is an error, never silent.
- Windows with Git Bash: a `Bash` deny turns the PowerShell tool off, without a warning, unless `CLAUDE_CODE_USE_POWERSHELL_TOOL=1` or a scoped `PowerShell(...)` rule is present (PS3). Any layer can set `claude.env.CLAUDE_CODE_USE_POWERSHELL_TOOL: "1"` today (`env` is a typed key of §7.9), which keeps PowerShell on and unrestricted beside the floor.
- macOS and Linux: the tool is opt-in, and a `PowerShell(...)` rule loads there with no warning (SMOKE, PS1).

Options compared:

- (a) The Claude adapter writes each `bash` permission rule (allow, ask and deny) as `Bash(p)` and `PowerShell(p)`, and a hook that matches `bash` with `Bash|PowerShell` (a handler per tool when it has paths). The deny floor holds on every branch: PowerShell is on and restricted by the same rules, or it is off. No new layer syntax. The output changes for every stack with a `bash` rule or hook.
- (b) alz emits a setting that keeps the PowerShell tool off when the stack has shell deny rules. The only switch is `CLAUDE_CODE_USE_POWERSHELL_TOOL=0` (PS4), which stops Claude Code at startup on Windows without Git Bash (SOURCE, bundle); a bare `PowerShell` deny instead leaves such a machine with no shell tool. It also takes PowerShell away from teams that want it, and a variable set to `1` in a person's environment can override it, which the build cannot see.
- (c) A new neutral tool `shell` that covers both. It changes the layer format (user-facing), the covering rules of §7.2 and the future Codex mapping, and it leaves every existing `bash:` floor, the pilot team's included, uncovered until each author rewrites it. It can come later as another spelling on top of (a).
- (d) Document only. A floor stays silently unenforced on the pilot's machines; this contradicts §8.0 and §9.3.

## Decision

Proposed (the owner accepts or rejects): option (a). In the Claude adapter, the neutral tool `bash` names both shell-command tools in permission rules and hook matches:

1. Each rule `bash:<pattern>` of `allow`, `ask` and `deny` is written as `Bash(<pattern>)` followed by `PowerShell(<pattern>)`, and a bare `bash` as `Bash` followed by `PowerShell`; the order of the list is otherwise kept.
2. A hook whose `match.tools` holds `bash` gets `PowerShell` right after `Bash` in its matcher (`Bash|PowerShell`, `Read|Bash|PowerShell`), and, when it has `paths`, one handler per native tool and path as today, so the `if: PowerShell(<path>)` handlers come right after the `if: Bash(<path>)` ones.
3. A native matcher (`claude:<Event>`) and an agent's `tools` are written as today.
4. The coverage report (§8.0) reports a `bash` deny rule as expressed, since both tools carry it.
5. The pattern is written as the layer wrote it. A pattern that names an external program (`git`, `cargo`, `npm`) means the same command in both shells. One that names a Unix tool PowerShell has as an alias (`rm -rf *`) does not catch the PowerShell form (`Remove-Item -Recurse -Force`), just as a Bash prefix rule does not catch every Bash spelling (PS7). The spec says so. A neutral `powershell` tool for PowerShell-only rules is a follow-up if the owner wants one.

## Consequences

- The generated `.claude/settings.json` changes for every stack with a `bash` rule or a hook that matches `bash`, this repository's included. That is user-facing: a CHANGELOG entry under Changed and the next minor release (0.3.0). The golden fixtures and this repository's generated files are rebuilt in the same change.
- On Windows with Git Bash and a claude.ai or Console account, the PowerShell tool stays on (a scoped `PowerShell` rule keeps it on, PS3) and becomes the primary shell, restricted by the same rules; today the `Bash` deny turns it off. Hook scripts still run in Git Bash (W1).
- Hooks on `bash` also see PowerShell command text in `tool_input.command`. A guard that blocks gains coverage. A hook that answers `allow` would now approve PowerShell commands its author may not have had in mind; the spec tells hook authors that a `bash` hook sees both shells.
- Allow rules are written for both tools too, so a `dont_ask` or `auto` session on PowerShell keeps the commands the layer allows. PowerShell's own parse splits compound commands (PS1).
- Rules alz did not write keep working. Adoption reads a `PowerShell(...)` rule as it does today, as a rule with an unknown tool.
- Until a Windows SMOKE run (TASK-151.8), what a rule does rests on DOCS; its name and syntax are SMOKE.
