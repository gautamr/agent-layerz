---
id: TASK-151.7
title: >-
  Cover the PowerShell tool in generated shell-command rules and hook matchers
  on Windows
status: Done
assignee:
  - '@architect'
created_date: '2026-11-30T09:49:00Z'
updated_date: '2026-11-30T16:47:00Z'
labels:
  - area:spec
  - area:windows
  - discovered
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: medium
ordinal: 259390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On native Windows the PowerShell tool is the primary shell whenever it is on: always without Git Bash, and by default with Git Bash for claude.ai and Console accounts (docs/target-facts.md section 18, W3). Generated permissions name shell commands only as Bash(...) rules, for example Bash(cargo publish*) and Bash(git push --force*). With Git Bash, any Bash deny rule silently turns the PowerShell tool off for the session; without Git Bash there is no Bash tool and Bash rules do not restrict PowerShell commands. Hook matchers that name only Bash never fire for PowerShell calls. Decide whether the adapter mirrors each Bash(...) rule as PowerShell(...) and each Bash matcher as Bash|PowerShell, whether the layer format names the shell tool once, or whether the pilot turns the PowerShell tool off. Security only gets stricter down the stack. A change to generated output is user-facing and needs a version bump.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The spec says how a layer's shell-command permission rules and hook matchers apply to the PowerShell tool on Windows
- [x] #2 An adapter test shows the rendered settings.json for a layer with a shell deny rule and a Bash hook matcher follows the spec
- [x] #3 docs/target-facts.md has a SMOKE row for what a Bash deny rule does to the PowerShell tool on Windows, or this task records why DOCS suffices
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Decision
decision-49 (proposed): option (a). The Claude adapter writes each `bash` permission rule as `Bash(p)` then `PowerShell(p)` and gives a hook on `bash` the matcher `Bash|PowerShell`. Options (b) keep PowerShell off, (c) a neutral `shell` tool and (d) document only are compared there. This plan waits for the owner to accept decision-49 (label needs:owner-approval).

### Spec changes (drafted on the architect's worktree, uncommitted; they land with the code)
- docs/target-facts.md §21 (PS1 to PS7), header date line, and the §20.2 bullet pointing to §21.
- LAYERING-SPEC §7.5: `match.tools` bullet points to §7.6 **Shell-command rules.** (planned).
- §7.6: new bold lead **Shell-command rules.** (planned): `bash` names every shell-command tool of a target; how a pattern matches in each shell; a hook on `bash` sees PowerShell commands.
- §8.1: the Tools bullet points on; new bold lead **Shell commands on Windows.** (planned): rule pairs, matcher `Bash|PowerShell`, handler order, native matchers and agent `tools` unchanged, coverage expressed, user-facing note.
- docs/spec-coverage.md: rows `§7.6 Shell-command rules.` and `§8.1 Shell commands on Windows.` planned (TASK-151.7); summary updated. `cargo test -p alz-test-support --test spec_coverage` passes (9 tests).
- At implementation: drop the "(Planned, TASK-151.7...)" markers, turn both rows to covered with the test names below, add a CHANGELOG [Unreleased] "Changed" entry (generated settings.json gains `PowerShell(...)` rules and `Bash|PowerShell` matchers; on Windows with Git Bash the PowerShell tool now stays on, restricted by the same rules).

### Design (Rust, alz-target-claude only; no model change, no new capability, no I/O)
- `tools.rs`: the neutral `bash` has two native tools in rules. Add `const SHELL_COMMAND_TOOLS: [&str; 2] = ["Bash", "PowerShell"]` and `fn rule_tools(name: &str) -> impl Iterator<Item = String>` (one native name, or both for `bash`), and `fn rules(entry: &str) -> impl Iterator<Item = String>` (one or two Claude rules for one neutral entry). Keep `tool()` for agents, so an agent's `bash` stays `Bash`. Keep `neutral_tool` (adoption) unchanged.
- `permissions.rs`: `allow`, `ask`, `deny` map with `flat_map(tools::rules)`; order otherwise kept.
- `hooks.rs::group`: the natives of `HookMatch::Neutral` come from `flat_map(tools::rule_tools)`; the matcher joins them with `|`; handlers stay one per (native tool, path), tool-major, so PowerShell handlers follow the Bash ones. `HookMatch::Native` and `Any` unchanged.
- `lib.rs` coverage: unchanged (`Coverage::all(.., Expressed)`), which is now true on Windows too; a test pins it.
- Model version, descriptor and verified range unchanged (target-facts §21 PS6). No new settings key, so the facts check of output keys needs no row; confirm `claude_stacks/facts.rs` stays green.
- Adoption unchanged: a hand-written `PowerShell(...)` rule is still reported as a tool agent-layerz does not know (`adopt/settings_json.rs`).

### Tests (from the spec; names are proposals)
1. Unit, `alz-target-claude/src/tests.rs`: `a_bash_rule_is_written_for_bash_and_then_for_powershell` (`bash:git push*` gives `Bash(git push*)`, `PowerShell(git push*)`; bare `bash` gives `Bash`, `PowerShell`); `a_rule_of_another_tool_is_written_once` (`read:.env*`, `mcp__x`).
2. Law (proptest, as the crate's other laws): for any list of neutral rules, the rendered list with every `PowerShell(...)` entry removed equals today's rendering, and each `Bash(p)` is followed by exactly `PowerShell(p)`.
3. Hooks: `a_hook_on_bash_matches_bash_and_powershell` (matcher `Bash|PowerShell`); `a_hook_on_read_and_bash_with_paths_has_a_handler_per_native_tool_and_path` (`Read|Bash|PowerShell`, handler order Read, Bash, PowerShell per path order); `a_native_matcher_is_written_as_the_layer_wrote_it` (`claude:PreToolUse` with `Bash` stays `Bash`).
4. Agents: `an_agent_with_bash_keeps_bash_alone` (pin).
5. AC #2, adapter test in `crates/alz-core/src/adapter_model/claude_stacks/settings.rs`: `a_shell_deny_rule_and_a_bash_hook_cover_the_powershell_tool`: a layer with `deny: ["bash:git push*"]`, `allow: ["bash:mise run *"]` and a locked `pre_tool` hook on `match.tools: [bash]` renders settings.json byte for byte, with both rule pairs, matcher `Bash|PowerShell`, and the coverage report giving the deny rule as expressed.
6. Golden trees rebuilt and reviewed by diff: `crates/alz/tests/fixtures/golden/{01-determinism,07-permission-floor/repo-combine}` and every other golden settings.json with a Bash rule or matcher; `crates/alz-core/tests/fixtures/claude-settings/{mix,01-determinism,07-permission-floor}`; `fixtures/20-adopt-native*` expected outputs if they render rules. `golden_trees.rs::every_golden_tree_is_what_build_writes_and_check_accepts` passes.
7. This repository: `mise run alz:build`, then `mise run alz:check`; `.claude/settings.json` gains the PowerShell twins.
8. `mise run rust:check` (lint and tests) green; `cargo test -p alz-test-support --test spec_coverage` green with both rows covered.

### Untrusted input
The pattern of a `bash:` rule and a hook's path come from layer files. They are written as JSON strings by the stable emitter, a second time with another tool name; nothing is parsed, run or joined into a shell line. Claude's own parser takes the same `Tool(content)` shape for both tools (target-facts §21 PS1, SMOKE).

### User-facing and version
Generated output changes for every stack with a `bash` rule or a hook on `bash`. CHANGELOG "Changed"; it ships in the next minor release (0.3.0, CI publishes). The layer format does not change.

### AC #3
DOCS suffices for what a Bash deny does to PowerShell: the design does not depend on it. With a `PowerShell` rule present the tool stays on and its own rules restrict it (PS3), and if the tool were off the rules are moot; either way the deny holds. What still needs Windows is that `PowerShell(git push *)` blocks `git push` in the PowerShell tool: a step for TASK-151.8.

### Split
One reviewable change (tools.rs, permissions.rs, hooks.rs, tests, golden files, docs). Follow-ups only if the owner wants them: agent `tools` `bash` as `Bash, PowerShell`; a neutral `powershell` tool for PowerShell-only rules; adoption folding a `PowerShell(p)` that has a `Bash(p)` twin.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Architect draft 1 (2026-11-30), facts from the docs, fetched with curl 2026-11-30 (code.claude.com/docs/en/{tools-reference,permissions,hooks,env-vars,errors,settings-reference}.md), Claude Code 2.1.326 installed:
- P1 DOCS: the tool is named `PowerShell`; rules have the Bash shape, `PowerShell(git push *)`; a bare `PowerShell` or `PowerShell(*)` matches every command; aliases canonicalized (`PowerShell(Get-ChildItem *)` matches gci/ls/dir), case-insensitive; compound commands split on `|`, `;`, `&&`, `||` (PS 7) via the PowerShell AST (permissions.md "PowerShell").
- P2 DOCS: on Windows with Git Bash, any Bash deny (bare or scoped, settings or --disallowedTools) turns the PowerShell tool off for the session, silently for a scoped rule, unless CLAUDE_CODE_USE_POWERSHELL_TOOL=1 or a scoped PowerShell(...) rule is in a settings file. A bare Bash deny leaves no shell tool (warning "Denying Bash also turns off the PowerShell tool, so Claude has neither", 2.1.287+). Without Git Bash: no Bash tool, Bash rules restrict nothing (tools-reference "Bash deny rules also turn off the PowerShell tool"; errors.md).
- P3 DOCS: defaultShell only routes the interactive ! commands; no settings key forces Bash for Claude's tool calls. The switch is the env var CLAUDE_CODE_USE_POWERSHELL_TOOL (0 off, 1 on), settable in a settings env block. A bare PowerShell deny removes the tool (bare-name deny rule).
- P4 DOCS: hook matcher is the tool name `PowerShell`; docs say match `Bash|PowerShell`; `if` takes one rule, so one handler per tool; PreToolUse input has tool_input.command as for Bash.
Next: SMOKE on macOS in a throwaway folder whether a PowerShell(...) deny loads and whether it warns "matches no known tool" where the tool is off.

Architect draft 2 (2026-11-30): SMOKE on macOS, Claude Code 2.1.326, throwaway HOME and CLAUDE_CONFIG_DIR, project .claude/settings.json then claude -p hi --max-turns 1: deny PowerShell(git push *), bare PowerShell, ask PowerShell(git push *) and a PreToolUse matcher Bash|PowerShell with if PowerShell(git push *) load with no message; Pwsh(...) and Bsh(x) give 'matches no known tool'; 'PowerShell(git push *) x' is skipped as malformed. Recorded as target-facts §21 (PS1 to PS7). Drafts on the architect worktree, uncommitted: docs/target-facts.md §21, LAYERING-SPEC §7.5 pointer, §7.6 **Shell-command rules.**, §8.1 **Shell commands on Windows.** (all planned), docs/spec-coverage.md two planned rows; cargo test -p alz-test-support --test spec_coverage: 9 passed; cargo test -p alz-test-support: ok; cargo test -p alz-core facts: 6 passed. decision-49 proposed: the CLI created an empty file in the main checkout; the filled body is the worktree copy (replace the main copy with it when merging).

Implementer (2026-11-30), branch worktree-agent-af3b22b822fee8362, four commits on origin/main 6f3f8f9: docs drafts (4681d49), code and goldens (ba05f13), docs flipped to covered with CHANGELOG [Unreleased] Changed and README Limits (8f0fedf), this repository's own config rebuilt (0ad8c9f). Code: tools.rs gains SHELL_COMMAND_TOOLS, rule_tools and rules (replacing rule); permissions.rs and hooks.rs use them; tool() is kept for agents so an agent's bash stays Bash. Tests: 8 unit tests and one proptest law in alz-target-claude/src/tests.rs, AC#2 test a_shell_deny_rule_and_a_bash_hook_cover_the_powershell_tool in alz-core claude_stacks/settings.rs with a new golden claude-settings/shell-commands. Goldens regenerated with the built alz and reviewed by diff: golden 01-determinism and 07-permission-floor/repo-combine (settings.json and layer.lock), claude-settings 01, 07 and mix. Not in the plan: crates/alz/tests/adopt.rs rendered_native_settings_equal_the_adopted_ones now ignores the PowerShell twins of an adopted Bash rule. Deny floor: this repository's settings.json has 12 Bash deny rules and 12 PowerShell twins, every earlier deny kept. alz explain hook shows the pair of handlers and the Bash|PowerShell matcher. Checks: mise run rust:ci exit 0 (85 test result: ok lines, 0 others), alz:check --skip-identity passed. Open: PowerShell rule matching on Windows is TASK-151.8; target-facts §21 was not changed beyond the §20.2 bullet.

Implementer rework (2026-11-30) for decision-50, superseding decision-49, as four more commits on the same branch: 076325d (code, tests, goldens, coverage rows), 385c5fe (spec §7.5/§7.6/§8.1, target-facts §20.2 and §21.2, CHANGELOG, README), then the alz:build commit. A bash deny rule (bare or scoped) adds one bare PowerShell entry at the end of permissions.deny; nothing else is mirrored and hook matchers are as on main. Goldens: only the two trees with bash denies change (one added PowerShell deny line plus lock hashes); this repository's settings.json differs from main by one added PowerShell deny line. Adoption proptest: needed a smaller change than reverting, it drops the added 'deny: PowerShell' line before comparing. Test names: a_shell_deny_rule_denies_the_powershell_tool_and_nothing_else_is_mirrored (core, AC#2) and the bare-deny tests in alz-target-claude/src/tests.rs. rust:ci exit 0, 85 test result: ok lines and 0 others; alz:check --skip-identity passed.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T14:37:00Z

---

Owner questions (decision-49, proposed; recommendation (a)): 1. Accept decision-49, option (a): every bash permission rule written for Bash and PowerShell, hook matchers Bash|PowerShell? Default (a); (b) is out because CLAUDE_CODE_USE_POWERSHELL_TOOL=0 stops Claude Code on Windows without Git Bash. 2. Mirror allow rules too, or deny and ask only? Recommend all three, so dont_ask/auto sessions on PowerShell keep working. 3. Mirror hooks that may answer allow too? Recommend yes, with the spec warning hook authors. 4. Agents' tools: bash -> Bash, PowerShell as a follow-up? Recommend a follow-up task. 5. A neutral powershell tool for PowerShell-only rules (Remove-Item)? Recommend later, on demand. 6. Release: next minor 0.3.0 with a Changed entry? Blocked: implementation waits for 1.

---

author: @owner
created: 2026-11-30T14:58:00Z

---

Owner accepted decision-49, option (a), on 2026-11-30 with every recommendation: mirror allow, ask and deny bash rules onto PowerShell; mirror hooks that may answer allow, with the spec's warning; an agent's bash tool giving PowerShell is a follow-up task; no neutral powershell tool for now. Target release 0.4.0 (0.3.0 is already out).

---

author: @owner
created: 2026-11-30T15:33:00Z

---

Owner, 2026-11-30, after the security review of the mirroring branch: decision-50 replaces decision-49. Deny the PowerShell tool as a whole when the stack has a bash deny rule; mirror nothing. The branch is reworked accordingly.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
decision-50, which superseded decision-49 after a security review: when the stack holds a bash: deny rule, the Claude adapter adds one bare PowerShell entry to permissions.deny, and mirrors nothing. With Git for Windows Claude uses Bash; without it Claude has no shell. AC #3 is met as recorded: the design does not depend on PS3, and DOCS suffices. Spec §7.6 and §8.1 and target facts §21. Merged in #79 (2569 tests passed). Open: the Windows smoke test (TASK-151.8) and an agent's bash tool (TASK-151.11). Ships in 0.4.0.
<!-- SECTION:FINAL_SUMMARY:END -->
