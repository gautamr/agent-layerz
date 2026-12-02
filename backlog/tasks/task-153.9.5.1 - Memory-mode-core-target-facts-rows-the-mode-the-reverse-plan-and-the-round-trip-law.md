---
id: TASK-153.9.5.1
title: >-
  Memory mode core: target-facts rows, the mode, the reverse plan and the
  round-trip law
status: Done
assignee: []
created_date: '2026-12-02T01:06:00Z'
updated_date: '2026-12-02T01:44:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 295390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a), (c), point 4. Record the empty autoMemoryDirectory fallback and the pinned-path fallback in target-facts §19.1 with the verified Claude version range. Pure core in alz-core: the memory mode from the settings files' values, the reverse migration plan (store to one account folder), and the widened 'same' rule: a note and the same note plus only alz's provenance keys count as one, in both directions, with a new law. No I/O.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The core decides the memory mode, plans a store-to-account migration, and treats a note that differs only by alz's provenance keys as the same in both directions; target-facts records the opt-out facts; laws and tests prove each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 (@implementer) Built the pure core, no I/O, no command.
- target-facts §19.1: new rows for the empty local value (per-person opt-out), invalid local values (no variable expansion), null and user settings not overriding, --settings, the pinned folder, where Claude reads settings.local.json, and the verified version range (Claude Code 2.1.326 only). The autoMemoryEnabled row is corrected: memory_paths is absent, not null. Re-run safely on 2.1.326 on 2026-12-02 (env -i, scratch HOME and CLAUDE_CONFIG_DIR under the session scratchpad, non-git folder because git outside the worktree is refused): project only, local empty, local null, local with ${CLAUDE_CONFIG_DIR}, local autoMemoryEnabled false, user empty all matched decision-52. Not re-run: the git-repository case, --settings, invalid values other than the variable form, a second CLAUDE_CONFIG_DIR; those rows keep decision-52's SMOKE of 2026-12-01.
- alz-core memory/mode.rs: MemoryMode::decide(store, scopes, env) -> Project|Account|Pinned|Off with the deciding Scope; StoreFolder knows the store in its ~/ and absolute spellings.
- alz-core memory/migrate: Target {Store, AccountKey(real path)} and plan_to(target, sources, snapshot); plan() is plan_to(Store, ..) and keeps its digests. The digest of an account plan starts with the direction and the key folder's real path. The account's MEMORY.md is secret-scanned (IndexRefusal::TargetIndexSecret, counted by has_secret_findings), a link or non-regular index is IndexRefusal::NotReplaceable (StoreSnapshot::with_unreplaceable_index).
- Widened same: StoreFile::is_same_as replaces holds; provenance::unedited_copy_of verifies by hash that a note is exactly an original plus alz's two keys. The rule applies in both directions, so the shipped alz memory migrate also treats an unedited copy as same. Tests: memory/migrate/tests/reverse.rs (examples plus round-trip laws both ways, no overwrite and idempotence into an account folder); checked that the round-trip laws fail without the widened clause.
- Spec §7.14 gets Memory mode and Moving memory back to an account (planned) and the widened same bullet; spec-coverage rows added.
- Left for the command tasks: the report text (plan_lines header, backup folder suffix -to-account, ledger by real path), the store listing must leave handoff/, inbox/, .alz/ out of the source entries, and the user-settings scope is only an input here (alz never reads it).

2026-12-02 (@implementer) Review fixes. M1: StoreFile keeps a provenance-stripped digest and is_same_as has a fifth clause (the source records the target's digest or recorded hash, and both are equal once alz's key lines are taken out); contents() now has notes with key lines of their own, and the assertion in the provenance law accounts for them. Without the clause the two round-trip laws fail. M2: the fourth clause (unedited source against a target copy of the same original) has examples both ways with two different from paths, and fails when removed; spec §7.14 same bullet and Round trips list all five clauses. M3: scope precedence of autoMemoryEnabled, unusable project and user values and the // and /./ forms are SMOKE-recorded in target-facts §19.1 (Claude Code 2.1.326, scratch HOME, env -i, non-git folder), the module doc and tests say they pin observed behaviour. L1: unedited_copy_of parses the recorded path as a TildePath and requires with_provenance to rebuild the bytes exactly. L2: a pinned store-plan digest (86eb80651a09), taken from main c60f44d for the same inputs. L4: the account-index secret refusal says it is left as it is. L6: POSIX only, Windows forms unusable; StoreFolder::is ignores empty and . components (Claude does too), .. is not resolved and reports pinned. Board notes added to 153.9.5.2 (value of the wrong type), .3 (forward index guard, reverse-only constructor, report text) and .4 (the extra copy converges). rust:check: 2738 passed, 0 failed, 2 ignored; rust:doc passes.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz-core decides the memory mode (project, account, pinned, off, with its source scope) from the settings scopes as observed on Claude Code 2.1.326; plans a store-to-account migration whose digest covers the direction and the key folder's real path; and treats notes as the same in both directions under five clauses, so project-account-project and account-project-account round trips plan nothing on the second leg. target-facts §19.1 records the opt-out and precedence facts (SMOKE, 2.1.326). A review found nothing unsafe; its three medium items are fixed. rust:check: 2738 passed, 0 failed.
<!-- SECTION:FINAL_SUMMARY:END -->
