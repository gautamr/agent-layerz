---
id: TASK-180.1
title: >-
  Spec and decision: the docs section of layer.yaml, the hub and repo roles, and
  the docs rule catalogue with stable rule IDs
status: Done
assignee:
  - '@architect'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-22T19:41:00Z'
labels:
  - area:spec
  - area:docs
  - needs:owner-approval
milestone: m-6
dependencies: []
parent_task_id: TASK-180
priority: high
type: task
ordinal: 331390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Code and the personal-layer documentation skill both cite the rules, so their IDs and meaning are fixed in docs/LAYERING-SPEC.md first. To decide in the plan: which layers may set the docs section and how it merges (security only gets stricter down the stack, so a lower layer should not lift a rule a higher one set; whether allow-list entries belong only in the repository's own manifest); the syntax of history ID patterns such as T-<n> (a template rather than a free regex keeps matching linear on untrusted text); what counts as a raw source (extension, content sniffing or both); how the hub role decides that the sources folder is ignored (reading .gitignore files, or git check-ignore, which runs a subprocess over untrusted config: see the threat-model skill); the default required front matter keys (created, last-reviewed, owner) and date format; read limits on file size and line length; and the exit code.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/LAYERING-SPEC.md §5 defines the docs section: role (hub or repo), allowed doc folders, required front matter keys, ignore globs, history ID patterns and allow-list entries (path plus non-empty reason), with defaults, merge rule and validation errors (diff)
- [x] #2 The spec lists every docs rule with a stable rule ID, the role it applies to, what it blocks and an example finding, as one table the personal-layer documentation skill can cite (diff)
- [x] #3 §10 states alz check docs, its path:line rule-ID finding format, its exit codes and that alz check runs it (diff)
- [x] #4 A decision records the choices the description leaves open, proposed and then accepted by the owner (decision ID)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Approach
Write the contract first (spec + proposed decision); TASK-180.2 to 180.6 build it. Spec text is written now, on branch docs/docs-rules-spec (from chore/board-docs-rules), because the brief asks for it; every new part is marked planned.

### Spec changes (docs/LAYERING-SPEC.md)
- §5.2: `docs` in the YAML example; field-rules bullet; new paragraph "The docs section": fields role, folders, front_matter, history_ids, ignore, sources (folder, manifest, checksums), allow (path, rules, reason); defaults; repo manifest only (no cross-layer merge); errors are `manifest` at layer.yaml by key path; version note (minor release 0.7.0, no lock or output change).
- §9.5 Documentation rules (planned): roles, scope, rule catalogue (DOC101-DOC108, DOC201-DOC202, DOC901-DOC903), lines, history id templates, pointers, evidence folders, raw sources, front matter, the sources folder (in-repo gitignore evaluation + one hardened git ls-files), read limits, findings, allow-list, Windows, limits.
- §10 table: `alz check` row note and `alz check docs` row; §10.3 `alz check` bullet and "`alz check docs`" paragraph (lines, exit codes 0/1/2/70); §10.4 lock-only reads and runs the docs check, one git call exception.
- docs/spec-coverage.md: 18 planned rows and the summary.

### Decision
decision-55 (proposed): 12 points, each with a recommendation; needs the owner (AC #4).

### Untrusted inputs
layer.yaml docs section; file and folder names in the root, doc folders and sources folder; Markdown text and front matter YAML; .gitignore files; .git/config and the index (via git ls-files). Read through the repository-root capability, no links followed, 1 MiB per read file, 4096 bytes per .gitignore line, 16 bytes per sniffed file; findings never print file text; names stripped (class 1).

### Rust design for TASK-180.2 to 180.4 (gr-rust, decision-22)
- alz-core `docs` module, pure. Types: `Role { Hub, Repo }`, `DocsPath` (validated, case-folded key), `IdTemplate { prefix: AsciiPrefix }`, `RuleId` (closed enum, `as_str` "DOC101"..., `FromStr`), `AllowEntry { path, rules: NonEmpty<RuleId>, reason: Reason }`, `DocsConfig` (always holds the defaults: task-<n>, created/last-reviewed/owner). Parsed from the manifest; `Option<DocsConfig>` on the stack manifest.
- Snapshot built by alz-io (effects at the edge): `DocTree { entries: Vec<Entry { path: RepoPath, kind: File { len, head: [u8; 16] } | Folder | Link } >, docs: Vec<(RepoPath, Read<String>)>, gitignores: Vec<(RepoPath, Read<String>)>, tracked: Tracked::{NotARepo, Paths(BTreeSet<RepoPath>)} }`, where `Read<T>` = Ok(T) | TooLarge | NotUtf8 | Link.
- Pure `check(&DocsConfig, &DocTree, &GeneratedPaths) -> Report { findings: BTreeSet<Finding>, unused_allow: Vec<usize> }`; `Finding` orders by (path bytes, line: Option<NonZeroU32>, rule). Gitignore matcher pure in alz-core (own or `ignore` crate after intake).
- Capabilities: the existing repository-root read capability (list, open no-follow, bounded read); the existing git runner for `rev-parse --git-dir` and `ls-files`; nothing writes.
- Laws (property tests): same snapshot in any listing order gives the same bytes; adding an allow entry or an ignore glob never adds a finding; hub role never yields DOC1xx; no finding text contains text from a doc line; template matching on lines of 1 MiB stays linear; front matter and gitignore parsing never panic on arbitrary UTF-8; the gitignore matcher agrees with `git check-ignore --no-index` on a fixture corpus (differential test, test-only git).

### Tests that will prove it (proposed §13 entry, added with TASK-180.3)
"Docs rules: a hub fixture and a sibling fixture pass alz check docs; the sibling with a doc that names T-12, a docs/evidence folder, a PDF and a doc without front matter fails with DOC102, DOC105, DOC106, DOC107 at path:line, byte-identical across runs; the hub with a tracked or not-ignored file in sources fails DOC201." (TASK-180 AC #1)

### Version
User-facing manifest field and new command: minor release 0.7.0 (TASK-180.6), CHANGELOG lines per rule (TASK-180.5).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-21 @architect: worktree .claude/worktrees/docs-rules-spec, branch docs/docs-rules-spec from origin/chore/board-docs-rules (PR #121). Commits 9e572e4 (spec, coverage rows) and 01b34ab (decision-55 body).
Checks run: `cargo test -p alz-test-support --test spec_coverage` ok (9 passed, after updating the summary to 258 anchors, 52 planned); `cargo test -p alz --test diagnostic_codes` ok (2 passed; no row added inside the §10.1 tables, the `docs` code joins them with TASK-180.3); `cargo test -p alz --test init` ok (21 passed; it reads the spec).
Facts used: Backlog.md 1.55.3 `backlog init --help`: --backlog-dir backlog, .backlog or a custom path; --config-location folder or root; task prefix letters only, default task (HELP). SMOKE in a scratch folder: `backlog init probe --defaults --config-location root --no-git` makes backlog/ and backlog.config.yml in the root. Not Claude or Codex facts, so not in docs/target-facts.md.
UNVERIFIED (DOCS, gitignore(5) and git-check-ignore(1)): check-ignore reads the index unless --no-index and includes info/exclude and core.excludesFile; gitignore cannot re-include a path under an excluded folder. TASK-180.4 proves the matcher with a differential test against git.
AC #1 to #3 checked: the diff of 9e572e4 has §5.2 "The docs section", the §9.5 rule catalogue table and §10/§10.3/§10.4 text. AC #4 open: decision-55 is proposed and waits for the owner.
Scope notes for the owner: decision-55 point 1 (repo manifest only) makes TASK-180.2 AC #3 moot as written; point 7 runs the TASK-180.4 rules in both roles.

Correction to question 7: the distill-sources skill is PL-23 on the personal-layer board, not PL-22 (PL-22 is the documentation skill). The owner accepted decision-55 with all 13 recommendations on 2026-12-23.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

Owner questions to accept decision-55 (proposed). Each has a recommendation; blocked until answered: AC #4 here, and the start of TASK-180.2.
1. Where docs is set. Recommend: only the repository's own layer.yaml, so check docs, check and --lock-only read the repository alone. Option: layers add history_ids and front_matter keys by union, recorded in layer.lock (lock format change). With the recommendation, TASK-180.2 AC #3 needs rewording to "docs in a layer's layer.yaml is refused".
2. Rule ids. Recommend DOC1xx (repo-role final-state rules), DOC2xx (sources, both roles), DOC9xx (files the check cannot read); never reused.
3. Pointer versus narration. Recommend: a doc points with front matter ref (one id); any body line naming a history id fails; other id families (decision-12) pass. Option: allow one distinct history id per doc body.
4. Ignored and tracked. Recommend: alz evaluates the repository's committed .gitignore files itself (no git check-ignore: it reads info/exclude and global excludes and gives different answers per machine; it reads the index, which runs core.fsmonitor unless turned off); tracked comes from one git -c core.fsmonitor=false --literal-pathspecs ls-files -z, which --lock-only runs too, as its only git call.
5. Sources rules DOC201 and DOC202 in both roles when the sources folder exists. Recommend yes (repo role exempts raw sources in that folder only if it is ignored). Option: hub only, as TASK-180.4 is titled.
6. Front matter. Recommend created, last-reviewed (YYYY-MM-DD, real dates, last-reviewed not before created), owner (role or @handle, never a name or email) always required; optional ref; only docs in doc folders, not root files such as README.md.
7. Sources names. Recommend defaults sources/, MANIFEST.md, SHA256SUMS; the distill-sources skill (PL-22) must use the same names, or the owner names others.
8. Raw sources. Recommend extension or 16-byte signature; raster images in doc folders count (diagrams as SVG or Mermaid, or allow-listed with a reason); text chat exports (txt, CSV, JSON, HTML) not detected in this version.
9. CHANGELOG.md. Recommend: the root CHANGELOG.md is exempt from DOC104 only; a changelog that names tasks is allow-listed for DOC102 with a reason.
10. Opt-in. Recommend: alz check without docs is unchanged; alz check docs without docs is an error; once docs is set, a Stop hook or CI running alz check enforces it too.
11. Read limits. Recommend 1 MiB per doc or .gitignore file, 4096 bytes per .gitignore line, 16 bytes sniffed from other files, no line limit for docs; over a limit is a finding.
12. Allow-list. Recommend every entry names its rules and a non-empty reason (no whole-file allow), may name a folder, lives only in the repository manifest; an unused entry is a warning.
13. Evidence folder names. Recommend evidence, audit, audits, audit-trail, history, archive, archived, review-evidence, at the root and in doc folders; a code package named audit is allow-listed.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
docs/LAYERING-SPEC.md now states (planned) the docs section of the repository manifest (§5.2), the documentation rules DOC101 to DOC903 with what each blocks (§9.5), and alz check docs with its output, exit codes and --lock-only behaviour (§10, §10.3, §10.4); docs/spec-coverage.md has 18 planned rows. decision-55, accepted by the owner with all 13 recommendations, settles where docs may be set (the repository's own layer.yaml only), the rule ID scheme, ID pointers in front matter, parsing .gitignore instead of git check-ignore with one hardened git ls-files for tracked files, front matter keys, sources names, read limits and the allow-list. TASK-180.2 AC #3 reworded to match. Checks: the spec_coverage guard, the diagnostic-codes guard and the init tests passed in the architect's run. No code changed.
<!-- SECTION:FINAL_SUMMARY:END -->
