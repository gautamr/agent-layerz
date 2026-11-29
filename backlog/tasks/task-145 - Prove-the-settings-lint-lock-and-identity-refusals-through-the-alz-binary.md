---
id: TASK-145
title: Prove the settings, lint, lock and identity refusals through the alz binary
status: Done
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
updated_date: '2026-11-29T13:07:00Z'
labels:
  - area:rust
  - area:testing
milestone: m-7
dependencies: []
priority: high
type: task
ordinal: 246390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Command tests in crates/alz/tests/ for refusals that today have unit tests only, and spec §13 item 29 brought in line with §7.9's open target ids.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 alz build refuses a settings.yaml whose top-level key is not a target id, writing no .claude/settings.json (command test)
- [x] #2 alz lint refuses Codex keys that duplicate a first-class item below the top level, and profile and profiles (command test)
- [x] #3 alz build leaves an unmarked lock-listed file with a different hash unchanged (command test)
- [x] #4 The identity step refuses a .git or .git/config that is a symbolic link (command test, or the existing one named)
- [x] #5 Spec §13 item 29 matches §7.9 on which top-level settings keys are accepted (diff)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Tests added: settings_targets::a_key_that_is_no_target_id_is_refused_whatever_settings_it_holds_and_no_settings_file_is_written (7.9, 13.29); layer_checks::codex_keys_that_duplicate_a_first_class_item_or_are_reserved_are_each_refused_without_their_value (7.9); repository_edges::a_lock_listed_file_without_the_mark_and_with_another_hash_is_not_overwritten and ::a_lock_listed_file_that_is_no_longer_made_and_is_not_alzs_own_is_not_deleted (4.3, 13.30); identity_steps::a_link_at_the_git_folder_is_not_written_through_and_is_a_warning (7.12, 13.32). Reused: identity_steps::a_link_at_the_config_file_is_not_written_through_and_is_a_warning already proves the .git/config link through the binary. Spec 13 item 29 now says settings.yaml accepts target ids, as 7.9 does. Under a managed folder an unmarked lock-listed file the build no longer makes is a collision (exit 1), per 4.3; the file is untouched. mise run rust:check passes.

Merged as 646d74b (#59) on 2026-11-29.

Evidence, 2026-11-29: mise run rust:check on main plus the release-prep branch passed 2433 tests, including settings_targets::a_key_that_is_no_target_id_is_refused_whatever_settings_it_holds_and_no_settings_file_is_written (AC 1), layer_checks::codex_keys_that_duplicate_a_first_class_item_or_are_reserved_are_each_refused_without_their_value (AC 2), repository_edges::a_lock_listed_file_without_the_mark_and_with_another_hash_is_not_overwritten (AC 3), identity_steps::a_link_at_the_git_folder_is_not_written_through_and_is_a_warning with the existing a_link_at_the_config_file_is_not_written_through_and_is_a_warning (AC 4). AC 5: spec §13 item 29 now names target ids, as §7.9 does (#59).
<!-- SECTION:NOTES:END -->
