---
id: TASK-180.2
title: Parse and validate the docs section of layer.yaml
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-23T05:18:00Z'
labels:
  - area:rust
  - area:spec
milestone: m-6
dependencies:
  - TASK-180.1
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 332390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The docs section is read from layer.yaml, which is untrusted repository content, so it is validated before any rule runs. Behaviour of manifests without the section must not change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 alz-core parses the docs section into a typed value; an unknown key, an unknown role, an invalid glob, an invalid ID pattern, a folder outside the repository and an allow-list entry without a reason are each rejected with the spec's error, with a test each (test names)
- [x] #2 A manifest without a docs section builds and checks exactly as before: output for every existing fixture is byte-identical (test name)
- [x] #3 A docs section in a layer's layer.yaml (not the repository's own manifest) is refused with the spec's error, with a test (test name)
- [x] #4 alz lint reports docs section errors (test name)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Read spec 5.2 "The docs section", 9.5, decision-55; reuse Section, KeyPath, refine_list, zip and WorkspaceDir normalisation in alz-core.
2. Tests first (alz-core stack tests, plus one alz lint command test): each rule of 5.2 refused with a key-path error that never prints the value; defaults and normalisation; a manifest without docs unchanged; docs in a layer's layer.yaml is an unknown field.
3. New module alz-core/src/stack/docs (pure): DocsSection with DocsRole, DocsPath, SourceFileName, IgnoreGlob, HistoryTemplate, FrontMatterKey, RuleId (DOC101..DOC903), Reason, AllowEntry, one flat DocsRefusal wired into schema::Refusal.
4. Manifest gains an optional docs section; no DOC rule, no alz check docs, no check wiring (TASK-180.3 to 180.5).
5. Spec: mark 5.2 docs section as built; fix any ambiguity found. Run mise run lint, test, alz:check; commit per slice.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC #3 reworded on 2026-12-23: decision-55 (accepted) lets only the repository's own layer.yaml set docs, so a layer's docs section is refused instead of merged.

Test names per criterion (all pass in mise run test; lint and alz:check also pass).
AC1 (alz-core, crates/alz-core/src/stack/docs/tests.rs): an_unknown_key_in_docs_sources_or_an_allow_entry_is_refused_as_an_unknown_field; a_missing_role_and_an_unknown_role_are_refused_naming_docs_role; an_invalid_glob_is_refused_naming_the_entry; an_invalid_id_pattern_is_refused_naming_the_entry_and_the_listed_task_template_changes_nothing; a_folder_outside_the_repository_is_refused_naming_the_entry_and_not_the_path; an_allow_entry_without_a_reason_is_refused_naming_docs_allow_reason. Also covered: defaults, list limits, front matter keys, sources names, rule ids, reasons, repeated allow entries, no value printed (an_error_is_a_manifest_error_at_layer_yaml_with_a_position_and_never_prints_the_value).
AC2: golden_trees every_golden_tree_is_what_build_writes_and_check_accepts (no existing fixture or golden file changed, passes unchanged); a_manifest_without_a_docs_section_has_none_and_reads_as_before; crates/alz/tests/docs_section.rs a_manifest_with_a_docs_section_builds_the_same_tree_as_one_without.
AC3: docs_in_a_layers_layer_yaml_is_refused_as_an_unknown_field (core); a_layer_that_sets_docs_is_refused_as_an_unknown_field (alz lint --layer). A layer file with both stack and docs is the existing stack-manifest error (a_layer_yaml_with_both_stack_and_docs_is_a_stack_manifest_and_not_a_layer).
AC4: lint_reports_the_errors_of_the_docs_section_naming_each_field_and_no_value, lint_accepts_a_valid_docs_section (crates/alz/tests/docs_section.rs).
Decisions where spec 5.2 was silent, written into the spec: a ".." segment is looked for in the path as written, so a/../b is refused; a glob of only white space is refused as empty; the repeated-allow error names docs.allow[n]; a sources name clash names docs.sources.checksums (or manifest when only that is written); a rule listed twice in one entry is read once. Not done, left to TASK-180.3: nested folders are kept as written (read once is a reading concern); Windows drive paths such as C:/x are not refused by the docs path rule, as the spec does not list them and later reads go through the repository-root capability.

Follow-up on the coordinator's request: a docs path with a Windows drive prefix (C:/x, C:\x, c:x) is refused with PathNotRelative, a ":" in any segment (docs/a:b, docs:stream) with the new PathColon, and \\?\C:\x was already refused as absolute. Test: a_windows_drive_a_colon_in_a_segment_and_a_device_path_are_refused_without_printing_the_value; spec 5.2 updated. This replaces the earlier note that drive paths were left to TASK-180.3.

Review changes applied (all stricter, spec 5.2 updated): SourceFileName refuses ":"; ignore globs at most 512 characters with no control or format character; docs paths at most 1024 bytes, segments at most 255; segments and sources names refuse leading or trailing white space, a trailing "." and Windows device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9, CONIN$, CONOUT$, with or without an extension). Allow-list repeat check is one scan with the shared distinct helper; coverage row for 5.2 is covered (docs/spec-coverage.md); CHANGELOG line added; the TASK-180.3 and 180.4 notes carry the review security checklist. Tests: a_docs_path_segment_that_is_not_the_same_on_every_platform_is_refused, a_docs_path_is_at_most_1024_bytes_and_each_segment_at_most_255, a_sources_file_name_is_refused_for_a_colon_a_trailing_dot_white_space_or_a_device_name, a_sources_name_with_a_colon_cannot_dodge_the_clash_check, an_ignore_glob_is_at_most_512_characters_and_holds_no_control_or_format_character.

2026-12-23: fresh-context code review and security review found no blocker; all their findings applied in ae5482c, d47f10c, afc978a. Rechecked locally after the fixes: mise run lint exit 0, mise run test exit 0 (no failures), mise run alz:check passed.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

decision-55 (proposed) and spec §5.2 "The docs section" define this task. Point 1 recommends that only the repository manifest sets docs, so AC #3 (a lower layer cannot lift a rule a higher layer set) would become "docs in a layer layer.yaml is an unknown field and refused"; the owner decides (question 1 on TASK-180.1).

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Parse and validation of the docs section of the repository's layer.yaml, in alz-core (crates/alz-core/src/stack/docs.rs and docs/): DocsSection with DocsRole, DocsPath, SourceFileName, HistoryTemplate, FrontMatterKey, IgnoreGlob, RuleId (the 13 catalogue ids), Reason, AllowEntry, Sources, and one DocsRefusal wired into schema::Refusal. Manifest::docs() returns it. Every error is a manifest error naming the key path and never the value; alz lint reports them with no change to the command. docs in a layer's layer.yaml stays an unknown field. No DOC rule, alz check docs or check wiring. Spec 5.2 updated (built; clarifications listed in the notes). Checks: mise run lint clean, mise run test exit 0 (alz-core 1781 passed, golden trees pass unchanged), mise run alz:check passed. Open: the clarifications above for the architect to confirm.
<!-- SECTION:FINAL_SUMMARY:END -->
