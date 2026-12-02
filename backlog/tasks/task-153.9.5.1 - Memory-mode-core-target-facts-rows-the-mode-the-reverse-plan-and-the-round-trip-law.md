---
id: TASK-153.9.5.1
title: >-
  Memory mode core: target-facts rows, the mode, the reverse plan and the
  round-trip law
status: In Progress
assignee: []
created_date: '2026-12-02T01:06:00Z'
updated_date: '2026-12-02T01:25:00Z'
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
- [ ] #1 The core decides the memory mode, plans a store-to-account migration, and treats a note that differs only by alz's provenance keys as the same in both directions; target-facts records the opt-out facts; laws and tests prove each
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
<!-- SECTION:NOTES:END -->
