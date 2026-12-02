---
id: TASK-153.9.5.2
title: alz memory use account|project and the memory mode in alz doctor and alz ls
status: Done
assignee: []
created_date: '2026-12-02T01:06:00Z'
updated_date: '2026-12-02T03:00:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 296390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a), (b), points 5 and 7. alz memory use prints the exact .claude/settings.local.json line to add or remove and writes nothing. doctor and ls show 'memory mode: <mode> (<source>)'; account mode warns that switching accounts loses that memory, drops memory-migrate and notes the store's notes the active account lacks; doctor warns when a tracked settings.local.json sets a memory key. build reads settings.local.json for that warning only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 alz memory use prints the line and writes nothing; doctor and ls report the mode and its source with the account-mode warnings; doctor warns on a tracked settings.local.json with a memory key; command tests prove each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 (@implementer, from the review of TASK-153.9.5.1) Decide how the settings reader maps an autoMemoryDirectory or autoMemoryEnabled value that is present but neither a string nor a bool (a number, an object, an array): the core takes DirectoryValue::parse(&str) and Option<bool>, so the reader must choose. Not observed on Claude Code 2.1.326; either smoke it (scratch HOME, env -i, as target-facts §19.0) or treat a value of the wrong type as unusable for the directory and as unset for the switch, say so in the spec, and have alz memory use and alz doctor report that the file has an unreadable value. Also: the Windows forms are classified unusable in the core (POSIX only).

2026-12-02 (@implementer) Built on branch feat/memory-use. Reviewer's question answered by SMOKE on Claude Code 2.1.326 (scratch HOME, env -i, non-git folder; target-facts §19.1 rows added): a settings file that does not fit the schema is ignored WHOLE and the lower scopes apply. That holds for invalid JSON (truncated, trailing comma, // comment), a non-object top level, autoMemoryDirectory as number, object, array or null, autoMemoryEnabled as string, number or null, and even an unrelated key of the wrong type (permissions: 5) beside a valid autoMemoryDirectory: "". So alz maps a wrong-typed value, a non-object and invalid JSON to Ignored (no values from that file, one note line in doctor, ls and memory use), not to unusable-for-the-directory. A leading UTF-8 BOM is read by Claude (alz drops it); a repeated key: Claude takes the last, alz's strict reader (decision-33) refuses it, so the local file is Unreadable and the mode unknown. Only exact CLAUDE_CODE_DISABLE_AUTO_MEMORY=1 counts. Design: core settings.rs (parse), mode_report.rs (ModeReport over local+committed file; project scope holds the store unless the committed file sets the key), switch.rs (memory use wording and refusals, code memory-use); alz-io memory_mode.rs reads both files through RepoRoot::look_at (no link, 1 MiB cap), RepositoryGit::tracking uses git ls-files --error-unmatch; a linked worktree's local file is not read (Claude reads it at the main checkout's root) so the mode is unknown there. User settings are NOT read (they lie in an account folder; no new invariant exception) so a user-scope key is unseen; stated in spec §7.14 and §9.1. In account mode build and doctor drop memory-migrate; doctor notes the store's notes the active account (alz account which for claude) lacks WITHOUT suggesting alz memory migrate --to account, since the command is TASK-153.9.5.3 and the README rule forbids naming unbuilt commands; the sentence gains it then. Not built here: the --live comparison of memory_paths.auto with the mode, and the doctor warning for a Claude version outside the verified range of the opt-out (both in decision-52 (a)/(b), not in this task's scope list). rust:check: 2774 tests passed, 0 failed, 2 ignored.

2026-12-02 (@implementer) Security review fixes, same branch. S1: git ls-files reads the index and so runs core.fsmonitor of the untrusted .git/config; confirmed by a failing test (a hook that writes a marker), fixed with git -c core.fsmonitor=false --literal-pathspecs ls-files; no other alz git call reads the index (rev-parse, var, config, clone --no-checkout, ls-tree, cat-file, tag), recorded in spec §9.4. S2: json::JsonErrorKind gained Beyond(Nesting | LoneSurrogate | NumberOutOfRange), found by a lexical scan only after serde_json refuses (same message as Syntax, so lock output is unchanged); settings: only plain syntax errors, a non-object top level and wrong-typed keys stay Ignored; a repeated key, those three, and invalid UTF-8 are Unreadable, so the mode is unknown. N1: an unreadable committed settings.json leaves the mode unknown; an ignored one holds nothing. N2: build and doctor decide memory-migrate from the rendered settings.json. N4: memory use names the main checkout's file in a linked worktree; the copy-by-hand wording stays, with a note on TASK-153.9.5.3 to switch it. N5: check_never_reads_the_local_file now includes a mode 000 file and compares full output.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz memory use account|project prints the settings.local.json line and writes nothing; alz doctor and alz ls show the memory mode and its source; account mode warns, drops memory-migrate (decided from the settings the build renders) and notes the store's notes the active account lacks; doctor warns on a tracked settings.local.json with a memory key. Settings files are read strictly through the repository handle; what Claude ignores whole is ignored, what alz refuses but Claude may accept gives unknown. A security review found no blockers; its fsmonitor finding was real (test failed first) and is fixed with -c core.fsmonitor=false and --literal-pathspecs. rust:check: 2781 passed, 0 failed.
<!-- SECTION:FINAL_SUMMARY:END -->
