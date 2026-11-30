---
id: TASK-151.2
title: >-
  Keep generated files and layer sources byte-identical on a Windows checkout
  (line endings)
status: In Progress
assignee:
  - '@architect'
created_date: '2026-11-30T09:37:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - area:spec
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: high
ordinal: 254390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Git for Windows sets core.autocrlf=true by default, so a checkout turns LF into CRLF. Reproduced on 2026-11-30 with alz 0.2.0 in a scratch repository cloned with -c core.autocrlf=true: alz check reports AGENTS.md and CLAUDE.md as differing from a fresh build and layer.lock as out of date, and exits 1. A .gitattributes with 'text eol=lf' for AGENTS.md, CLAUDE.md, layer.lock, .claude/**, .mcp.json, layer.yaml and .layer/** makes check pass. Hook scripts written with CRLF would also fail under bash. Decide whether alz generates such a .gitattributes, requires it, or reads and hashes text with normalized line endings, and whether layer cache clones need core.autocrlf=false. Update the spec in the same pull request.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The spec states how generated files, hook scripts and layer sources keep LF line endings on a checkout with core.autocrlf=true
- [x] #2 A command test clones a built repository with core.autocrlf=true, and alz check passes on that clone
- [x] #3 A remote layer fetched into the cache on a system with core.autocrlf=true produces the same layer.lock as on one without it
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Recommendation
Option 1 of decision-45 (proposed): alz keeps a managed `-text` block in `.gitattributes`, writes `git:`/`github:` layers from blobs into `git2-` entries, and warns on `#!` files with CR. Pinning `core.autocrlf=false` on the layer clone is necessary but not sufficient (target-facts §18), so the clone is not checked out at all. Options 2 (require + report) and 3 (normalise when reading/hashing) are rejected in the decision.

### Spec change (on the worktree branch, uncommitted; lands with TASK-151.2.1)
- §4.2, §4.3 file tree, "What the writer compares" (`.gitattributes` is reserved like `.gitignore`), `.gitignore` block (CR LF marker lines), new **Line ends** and **The `.gitattributes` block** paragraphs.
- §5.3 content hash: bytes hashed as they are.
- §6: `git2-` entries written from blobs; "A failed fetch" (tree reads replace checkout); "Git subprocesses" call list; "Changes in 0.x".
- §10.1: `check` row; new `line-ends` warning row. §10.3: `alz check` and `alz diff` lines for the block.
- docs/target-facts.md §18 (SMOKE rows); docs/spec-coverage.md: two `planned` rows (guard passes).
- User-facing: new block in every repository, check fails until rebuilt, cache refetch. Minor bump to 0.3.0 and a CHANGELOG entry (TASK-151.2.1 writes it).

### Split (one PR each, in this order)
1. TASK-151.2.1 block: `alz-core/src/render/gitattributes.rs` (pure: patterns, quoting, `synced`, modelled on `gitignore.rs`; share the block finder and make it accept CR LF marker lines), `write_plan/plan.rs` (`gitattributes_of`, reserved path, protected check), `alz/src/command/check.rs` and diff, writer order (before the lock), passthrough collision. Adds a `NOT_REACHED_HERE` entry for `line-ends` to `crates/alz/tests/diagnostic_codes.rs` until 151.2.3.
2. TASK-151.2.2 cache: `alz-core/src/cache` entry name `git2-`; `alz-io/src/resolve/clone.rs` clone `--no-checkout` into a temp folder, then reuse the blob writer and verifier of `pinned_tree.rs`; drop `GitCall::Checkout`; remove the temp clone.
3. TASK-151.2.3 warning: core check over copied layer files; diagnostic_codes case.

### Types and laws (gr-rust)
- `GitattributesBlock` from (stack, tree) -> text; `AttrPattern` built only from `SafeRelPath` (plain or C-quoted). Laws: synced is idempotent; text outside the block is unchanged byte for byte; every quoted pattern unquotes and unescapes to `/` + path; output is in the stated order and deterministic.
- `EntryName::Git` prints `git2-<hex>@<sha>`. Law: the entry's files equal the tree's blobs whatever git config says.
- Capabilities: block = repository-root write capability only; cache = cache-dir capability and `GitRunner` tree reads (no checkout).

### Untrusted inputs
Generated paths and `path:` entries from layer.yaml become `.gitattributes` patterns: quoting stops attribute injection (an unquoted space sets attributes, target-facts §18) and globs. Existing `.gitattributes` text: UTF-8 check, kept outside the block, links refused. Remote layer trees: same path checks as tree2@ entries.

### Command tests (crates/alz/tests/line_ends.rs; git config through a scratch HOME and GIT_CONFIG_NOSYSTEM=1, never the real HOME)
- AC 2: build a fixture repo with a git layer and a hook script, commit, `git clone -c core.autocrlf=true`, assert no CR in any file, `alz check --skip-identity` exit 0. Also: without the block the same clone fails (guards the test).
- AC 3: a local `git:` layer with LF files, a hook script and an in-tree `* text=auto`; fetch with a fresh cache under global `core.autocrlf=true`, again under `core.eol=crlf`, again with `core.attributesFile` `* text eol=crlf`, and once with none; assert identical entry bytes and identical layer.lock.
- check fails on a removed or edited block and not when `protected_paths` covers `.gitattributes`; quoted patterns checked with `git check-attr text`; diff shows the block; `line-ends` warning on a hook script, a skill file and a passthrough file.
- New §13 item (added by TASK-151.2.1): "Line ends: a `core.autocrlf=true` clone of a built repository passes `alz check`; a git layer fetched under `core.autocrlf=true` gives the same lock."

### Risks
`.git/info/attributes` or a subfolder `.gitattributes` can still override; old Windows clones need a fresh checkout; how Git Bash on Windows runs CR LF scripts is TASK-151.1's to verify.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Research batch 1 (architect, 2026-11-30). SMOKE, alz 0.2.0, git 2.50.1, macOS, fake HOME, scratch repo with a git: layer (fixture 08-locked-hook personal) and a repo layer:
- Clone with -c core.autocrlf=true: every text file is CRLF. alz check --skip-identity: AGENTS.md and CLAUDE.md 'differs from a fresh build'; .claude/settings.json and .claude/hooks/personal/scripts/block-secrets.sh are COLLISIONS ('exists and was not generated by agent-layerz'): they carry no generated mark and their bytes no longer hash to the lock, so alz build on such a checkout refuses to write; layer.lock 'out of date'. Exit 1.
- Global core.autocrlf=true, fresh cache, build in an LF clone: the git: cache entry (git-<hex>@<sha>) holds CRLF files, hook scripts included; check reports the copied hook script 'differs from a fresh build' and layer.lock 'out of date'. So AC #3 fails today, and a build there writes a CRLF hook script into the repo.
- .gitattributes with '-text' or 'text eol=lf' for /AGENTS.md /CLAUDE.md /layer.lock /layer.yaml /.mcp.json /.gitattributes /.layer/** /.claude/**: the autocrlf clone has no CR anywhere, check passes, git status clean. Without the /.gitattributes, /layer.yaml and /.layer/** lines the lock stays out of date (the repo layer's content hash covers CRLF bytes). git applies .gitattributes to itself on clone.
- Git level, layer clone: -c core.autocrlf=false undoes a global autocrlf=true, but not core.eol=crlf (the Windows default 'native') together with an in-tree 'text=auto'; -c core.autocrlf=false -c core.eol=lf still loses to a global core.attributesFile with '* text eol=crlf'. Pinning config is necessary but not sufficient; writing the entry from blobs (as tree2@ entries already are) is.

Research batch 2 (architect, 2026-11-30), SMOKE git 2.50.1, fake HOME:
- A later '/f.md -text' line wins over an earlier user line '* text eol=crlf', '* text=auto eol=crlf' or '* eol=crlf': f.md checks out LF under core.autocrlf=true, and a file committed with CRLF stays CRLF (no conversion either way).
- .gitattributes patterns: C-style quoted patterns work ("/a b.md", "/x\\\\*y.md" matches only the literal x*y.md, \" and octal escapes, raw UTF-8). An unquoted '/s p.md -text' gives pattern '/s' and SETS an attribute named 'p.md': a path with a space injects attributes, so generated paths must be quoted. A '#' after the attributes is not a comment: git rejects the whole line. A .gitattributes with CRLF lines parses.
- A '#!' script with CRLF: direct exec fails 'bad interpreter: /bin/sh^M' (exit 127); 'bash script' runs but 'exit 0\r' fails (exit 255).
- man gitattributes (git 2.50.1): info/attributes has the highest precedence, then .gitattributes nearer the path, then global and system files; unsetting text means no end-of-line conversion on checkin or checkout.

Spec, target-facts §18 and spec-coverage edits are on the worktree branch worktree-agent-a6f448f3dbe701c2f, uncommitted; they land with TASK-151.2.1. Guard: cargo test -p alz-test-support --test spec_coverage passes (9 tests). The diagnostic_codes guard needs a case or NOT_REACHED_HERE entry for the new code line-ends (TASK-151.2.1 adds the entry). Proposed decision decision-45. Subtasks TASK-151.2.1, TASK-151.2.2, TASK-151.2.3; discovered TASK-152 (.gitignore block escaping). AC 1 is met by the spec text once the owner accepts decision-45; AC 2 and AC 3 wait for the subtasks.

Implementation (implementer, 2026-11-30), worktree branch worktree-agent-a6f448f3dbe701c2f, commits 26fec14 (151.2.1), df6767f (151.2.2), 24a7227 (151.2.3); mise run rust:check and rust:ci exit 0. Deviations: spec 6 'Validating the stack' now says a git: tree with an unsafe path is the error layer of the pinned layers (not cannot store), since the entry is written from the tree; the line-ends winner layer is the last contribution to the hook, skill or passthrough item; a protected-dropped passthrough file still gets the warning; golden trees gained .gitattributes; Cargo versions not bumped (release is CI's).

2026-11-30: all three ACs are proven by tests merged in #70 (crates/alz/tests/line_ends.rs and the git_sources cache test). The parent stays open until 151.2.1's release AC and the follow-ups 151.2.4 to 151.2.6 are settled.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T09:53:00Z

---

Owner questions (decision-45, proposed). 1) Accept option 1 (managed -text block in .gitattributes) over 2 (require and report) and 3 (normalise when reading)? Default and recommendation: 1. 2) '-text' rather than 'text eol=lf'? Recommendation: -text, which keeps committed bytes, checkout bytes and hashed bytes equal. 3) Write git: layers from blobs (git2- entries) rather than only pinning core.autocrlf=false? Recommendation: blobs; config pins lose to core.eol and core.attributesFile. 4) Is protected_paths enough as the opt-out, or do you want an option? Default: protected_paths. 5) line-ends as a warning, or an error for hook scripts? Default: warning. Blocked until answered: TASK-151.2.1 to TASK-151.2.3.

---

author: @owner
created: 2026-11-30T10:22:00Z

---

Owner accepted the proposed decision on 2026-11-30 ("yes to all"), including every recommended default for the open questions.

---
<!-- COMMENTS:END -->
