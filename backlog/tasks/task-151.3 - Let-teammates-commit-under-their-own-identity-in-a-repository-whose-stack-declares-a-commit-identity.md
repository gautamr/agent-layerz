---
id: TASK-151.3
title: >-
  Let teammates commit under their own identity in a repository whose stack
  declares a commit identity
status: Done
assignee:
  - '@architect'
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - area:spec
  - area:identity
milestone: m-9
dependencies: []
references:
  - decision-44
documentation:
  - docs/LAYERING-SPEC.md
parent_task_id: TASK-151
priority: high
ordinal: 255390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
commit_identity was designed for one owner. The rendered Commits section of AGENTS.md names that person as author and committer, and tells the agent not to commit and to report when git var GIT_AUTHOR_IDENT shows another identity. In a team repository every other person's agent therefore refuses to commit. alz init and alz build --adopt also write the declared identity into a fresh clone's .git/config when it has none, which on a teammate's machine is their own clone. TASK-57 lists the same problem for the author's personal layer. Decide how a team repository works: for example a team layer stacked first without the personal layer, an identity that applies only to its owner, or a Commits section that names the rule instead of the person.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The spec says what AGENTS.md tells an agent about commit identity in a repository several people work in, and a test proves that a teammate's session is not told to refuse to commit
- [x] #2 In a repository whose stack declares each-person, alz init and alz build --adopt write no git identity into the clone, and a test proves it
- [x] #3 The decision is recorded with backlog decision create and linked from this task
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Recommendation (decision-44, proposed: the owner decides)
`commit_identity: each-person`, a second form of the existing field. Any layer may declare it; when any layer does, it wins over every named identity; `AGENTS.md` gets a Commits section that states a rule (each person commits under their own git identity, agent trailer, no CI or shared identity) instead of naming a person; `init`, `build`, `build --adopt` and `check` start no git command for it and write nothing. Named identities and stacks without a declaration build byte-identical output.

Options weighed (full text in decision-44):
1. Stack convention only (team or client layer first, no personal layer, no declaration): no code, but it drops the trailer and no-CI rules, guarantees nothing, and does not help a public repository with contributors (this one: CONTRIBUTING.md already works around the section).
2. Owner-only identity (machine-local acceptance list or a terminal prompt): fixes the setup write per machine, but `AGENTS.md` is committed and must be byte-identical everywhere, so it cannot say one thing on the owner's machine and another elsewhere. alz cannot know who runs it without such a file. Kept as a possible later addition for one-person repos.
3. Rule instead of a person (`each-person`): recommended.
4. A separate switch (new layer field or manifest `options:`): needs its own precedence against `commit_identity`, and a manifest option cannot be set once for all of a client's repositories.
5. Soften the named text: the agent cannot tell another person from the owner with a wrong identity, so the named section would lose its purpose.

### Spec (written at plan time, uncommitted, in worktree agent-acb088034059d35a6; ships with the code)
- docs/LAYERING-SPEC.md: Status header (planned, next minor); §3.1 and §5.1 wording; §7.12 intro names the "named identity" and a new bold-lead anchor "Each person's own identity" at the end of §7.12 (form, who may declare, it wins, the generated section text, no git identity step, a person's own identity, output and version); §9.4, §10 command table and §10.3 identity step say "named"; §13.33 acceptance test; §14 rollout steps 2 and 5.
- docs/spec-coverage.md: planned rows for "§7.12 Each person's own identity" and "§13.33" (TASK-151.3); summary updated. Guard run: `cargo test -p alz-test-support --test spec_coverage` → 9 passed.
- When built: drop "(planned …)" from the anchor and the status header, flip both rows to covered with the test names below.

### Rust design (gr-rust, doc-6, decision-22)
Types and states:
- `alz_core::identity::CommitIdentityDeclaration` = `Named(CommitIdentity) | EachPerson`. Parsed at the `layer.yaml` boundary: a mapping as today (`CommitIdentity::from_node`), a plain text node equal to `each-person`, nothing else. Precedent for text-or-mapping: `AccountDeclaration::from_node` in crates/alz-core/src/account/declaration.rs.
- `LayerMeta.commit_identity: Option<CommitIdentityDeclaration>`; accessors `named_identity() -> Option<&CommitIdentity>` (feeds the unchanged declarer rule: `DeclarerState::absorb(context, LayerMeta::named_identity)`) and `declares_each_person() -> bool`.
- `Merged` keeps `Declarations<CommitIdentity>` (decision-13 rule, shared with `account`, unchanged) and adds `each_person: Option<Origin>`: the fold replaces it at each later declarer, so it holds the most specific one. It adds no diagnostic.
- `CommitRule<'a>` = `None | Named { origin, identity } | EachPerson { origin }`, from a pure `CommitRule::decide(&Declared<CommitIdentity>, Option<&Origin>)`. `None` covers no declaration and a named conflict (already a build error). `Merged::commit_rule()` exposes it.
- render/instructions.rs: `AgentsMd::compose` matches on `CommitRule`; the named section keeps its exact bytes; `each_person_section(layer)` writes the §7.12 text; the header source is the rule's origin.
- crates/alz/src/command/identity.rs: `declared_of` builds a `DeclaredIdentity` from `CommitRule::Named` only. `DeclaredIdentity` is the only way to a `Step`, and `Step` is the only identity code that holds a `GitRunner` and `RepositoryGit`, so with `each-person` no git command starts and nothing is written, by construction.
Capabilities: none new. `each-person` needs none; the named path keeps `RepoRoot` + `GitRunner` through `RepositoryGit` (§9.4 unchanged).
Laws the tests state:
- L1 absorption: every stack with an `each-person` declaration gives `EachPerson` with the origin of the last such layer, whatever named declarations it has and in any order (proptest over position, kind, visibility, placement and form).
- L2 conservativity: without `each-person`, the rule and the diagnostics equal today's (`Winner` → `Named`, `None`/`Conflict` → `None`).
- L3 free to declare: an `each-person` declaration never adds a diagnostic, in any position, kind, visibility or placement.
- L4 idempotence: one more `each-person` declaration before the last one changes nothing.
- L5 byte identity: named-only and no-declaration stacks render the same bytes (fixture 26 and every golden tree unchanged).

### Untrusted inputs
The `commit_identity` node of every layer's `layer.yaml`: remote layers, the hub layer and the repo layer. Closed parse to the enum; any other node is the schema error `layer` at `<layer>:layer.yaml` naming `commit_identity`, never the value (§10.1). The layer name printed in the section is a validated `LayerName`, as today.

### Files touched
- crates/alz-core/src/identity/ (new `declaration.rs` or in `commit_identity.rs`), identity.rs re-export
- crates/alz-core/src/layer/meta.rs, meta/tests.rs
- crates/alz-core/src/merge/stack.rs (+ a `commit_rule.rs` beside declarers.rs), tests
- crates/alz-core/src/render/instructions.rs, instructions/tests.rs
- crates/alz/src/command/identity.rs
- fixtures/<next free number, 40 today>-commit-each-person/ (personal with a named identity using reserved domains; a private kind-client layer outside the repo with `each-person`; a repo; a second repo whose `.layer/layer.yaml` declares it), crates/alz-core/tests/fixtures/instructions/<n>-…/AGENTS.md, crates/alz/tests/fixtures/golden/<n>-…/
- crates/alz/tests/identity_each_person.rs (new, git stand-in helpers as in identity_steps.rs)
- docs/spec-coverage.md, README.md "Commit identity" (each-person bullet, `--skip-identity` wording), CONTRIBUTING.md (the contributor note), CHANGELOG.md (Unreleased)

### Tests (spec-test skill, §13.33)
1. meta: `each_person_is_the_text_form_of_commit_identity`; `a_commit_identity_text_other_than_each_person_is_refused_naming_the_field_and_not_the_value` (`Each-Person`, `each_person`, quoted `"each-person "`, `true`, `1`, a list); `~` stays absent.
2. merge: L1 to L4 as proptests; `each_person_in_the_repo_layer_wins_over_the_named_identity_of_the_first_layer`; `a_refused_named_identity_is_still_an_error_next_to_each_person`; `two_client_layers_with_named_identities_still_conflict_next_to_each_person`.
3. render: `the_each_person_section_names_the_last_declaring_layer_and_its_layer_yaml_in_the_header`; fixture AGENTS.md compared byte for byte; no `GIT_AUTHOR_IDENT`, no `do not commit`, no named name or email in any generated file (AC #1).
4. command (AC #2): `with_each_person_init_and_build_adopt_write_no_identity_and_start_no_git_for_it` (fresh repo, global config with another identity, `.git/config` has no `user.*` afterwards, the recorded git calls hold none, no `[identity]` line); `with_each_person_check_passes_without_skip_identity`; `skip_identity_changes_nothing_with_each_person`.
5. `alz lint --layer` of a public layer with `each-person` passes; golden_trees picks up the new tree and fixture 26 stays unchanged.

### Checks
`mise run rust:check`; `cargo test -p alz-test-support --test spec_coverage`; `cargo test -p alz --test diagnostic_codes` (no new code: the schema error is `layer`); `mise run alz:check` (this repository's output unchanged).

### Version
User-facing: the layer format (a new value) and generated output (a new section). Next minor release (0.3.0 today) with a CHANGELOG entry; layers that declare `each-person` fail on 0.2.0 with a schema error.

### Out of scope
Machine-local owner acceptance (option 2); switching this repository's `.layer/` to `each-person` (agent-layer change, owner); the private hub's team layer; TASK-57's starter-first stacking against the first-layer rule (TASK-57.1); the teammate guide (TASK-151.4: teammates set their own git identity once).

### Risks
`each-person` is user-facing and hard to rename after a release. The owner loses alz's identity check in repositories that declare it. A layer update that flips a stack to it changes `AGENTS.md` without a separate note (visible in the build diff).

### Split
One reviewable change for the implementer: parse, merge, render, wiring, fixtures and docs. No subtasks.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30 (@architect): claimed and planned. Research: spec §7.12, §9.4, §10.3, §13.18, §14; decisions 11, 13, 14 (title-only bodies); code crates/alz-core/src/{layer/meta.rs,merge/declarers.rs,merge/stack.rs,render/instructions.rs,identity/setup.rs}, crates/alz/src/command/identity.rs; tests identity_steps.rs, identity_acceptance.rs, init.rs, render fixture 26; README "Commit identity"; CONTRIBUTING.md (already tells contributors to work around the Commits section); TASK-57 and subtasks.
Spec text written at plan time, uncommitted, in worktree .claude/worktrees/agent-acb088034059d35a6: docs/LAYERING-SPEC.md and docs/spec-coverage.md (two planned rows, summary). `cargo test -p alz-test-support --test spec_coverage` -> 9 passed. diagnostic_codes guard not run (no code-table lines changed).
decision-44 created (proposed) on the main board with the CLI; its body could not be filled from the isolated worktree (the shared checkout refuses direct edits). The body is ready for the coordinator to fill by hand under the owner-approved exception.
No target fact is needed: each-person starts no git command and relies only on AGENTS.md being read (target-facts §3) and the trailer being instruction-only (§10). Discovered: TASK-57.2 stacks the personal layer on a starter, which makes it a second layer that §7.12 does not let declare a named identity (comment on TASK-57.1).

2026-11-30 (@implementer): built in worktree branch worktree-agent-acb088034059d35a6, commits ba33910 (feat, spec + code + tests + fixture 40 + golden trees) and 7c72436 (docs: README, CONTRIBUTING, CHANGELOG). AC #2 reworded per the owner's acceptance of decision-44. Types: CommitIdentityDeclaration (Named | EachPerson) parsed at the layer.yaml boundary, CommitIdentityShapeError as a new Refusal (schema error layer, names commit_identity, never the value); LayerMeta::named_identity and declares_each_person; Merged::commit_rule() = CommitRule (None | Named | EachPerson) from the pure CommitRule::decide; DeclaredIdentity::from_rule is the only way to a git Step, so each-person starts no git command by construction. Checks: mise run rust:check green (83 test binaries ok), mise run rust:ci green, mise run alz:check passed (67 generated files unchanged), spec_coverage guard 9 passed. Left for the owner: this repository's .layer/ is unchanged; switching it to each-person is a separate commit.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T09:52:00Z

---

Owner questions (plan waits on decision-44, proposed):
1. Accept option 3, `commit_identity: each-person`? Options: (a) each-person, recommended: AGENTS.md states a rule, nothing is written, named stacks unchanged; (b) stack convention only, no code, no guarantee; (c) owner-only identity through a machine-local acceptance list: fixes writes but not the shared AGENTS.md.
2. Who may declare it: any layer (recommended: it writes nothing and the repo already chooses its stack), or only the first layer, one client layer and the repo layer?
3. The spelling `each-person` (alternatives: `per-person`, `own`; `shared` rejected because the rule forbids a shared identity).
4. AC #2 as worded needs alz to know who runs it. The plan meets it for every repository that declares each-person; in a one-person (named) repository setup still writes the named identity for whoever runs it. Proposed rewording: "In a repository whose stack declares each-person, alz init and alz build --adopt write no git identity into the clone, and a test proves it."
5. Should this repository's own .layer/ declare each-person for contributors (agent-layer change)?
Blocked until answered: the implementation (one PR for the implementer). Default if no answer: (a), any layer, each-person.

---

author: @owner
created: 2026-11-30T10:22:00Z

---

Owner accepted the proposed decision on 2026-11-30 ("yes to all"), including every recommended default for the open questions.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
commit_identity: each-person (decision-44): any layer may declare it, it wins over a named identity, AGENTS.md states a rule instead of naming a person, and init, build --adopt and check run no git command for the identity. Merged in #67, with 10 command tests in crates/alz/tests/identity_each_person.rs, proptests for the laws and fixture 40. Ships in 0.3.0. Follow-up: declare each-person in this repository's own .layer (owner agreed).
<!-- SECTION:FINAL_SUMMARY:END -->
