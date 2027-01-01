---
id: decision-60
title: >-
  Archive rewrites moved links, lints the merged store, adds SPEC305, creates
  spec.md and reads git without lazy fetch (TASK-185.3)
date: '2027-01-01T05:55:00Z'
status: accepted
---
## Context

Decision-58 (item 7) made `alz spec archive` the one exception to never overwriting a file alz did not generate: it merges a change's deltas into the living `spec.md` files and moves the change folder, inside `specs/` only, refusing on any finding. Decision-59 (item 4) widened it to the living `architecture.md` of each context, with SPEC304 for an element conflict and the creation of an `architecture.md` for a context that has none.

Planning TASK-185.3 against the code found seven behaviours that the §9.6 "Archive" text left open:

1. A merged block moves from `specs/changes/<id>/` to `specs/<context>/`, a different folder depth, so its relative links name other paths after the move.
2. Some errors exist only after the merge: an intake file that maps an item to a requirement the change removes (SPEC144), a link into the change's folder (SPEC150), a merged file over 1 MiB (SPEC902).
3. `spec.md` and `deltas.md` have no rule that a fenced code block closes, so a fence left open in a merged block can hide the blocks after it.
4. The text created an `architecture.md` for a context's first element, but said nothing about a context's first requirement when it has no `spec.md`.
5. The conflict check compared "the block there" with "its block now" without saying which bytes, nor what a block missing at the `Based on` commit means.
6. `git cat-file` reads a path from the top of the work tree, not from the repository root alz uses when that is a subfolder; replace refs can swap the old file, a partial clone can fetch over the network, and a shallow clone lacks old commits.
7. Rewriting a file by temporary file and rename sets a new mode, where the build forces `0644` or `0755`.

The owner answered on 2027-01-01 and accepted every recommendation, together with splitting the task in two.

## Decision

1. **Links.** Archive rewrites each inline link target that lint checks, in the lines of a moved block outside fenced code, so it names the same repository path from `specs/<context>/`, keeping its fragment, a final `/` and the `<...>` form. The diff shows each rewritten line.
2. **Lint of the merged store.** Before it writes, archive lints the store as the merge leaves it, in memory (the merged files, the change folder at its archive path, no hidden scenarios), and refuses on each error with that error's own rule id and its message followed by " after the merge". Errors in the folders of other open changes are left to their own archive.
3. **SPEC305.** A new archive rule: a merged `spec.md` or `architecture.md` that does not read back with exactly the planned blocks in their order. A separate lint rule for a fence that opens in a requirement block of `spec.md` or `deltas.md` and does not close inside it is filed as TASK-185.16.
4. **Creating spec.md.** A context's first ADDED requirement creates `specs/<context>/spec.md` (`# <context> spec`, a blank line, `## Requirements`, the blocks), or appends the `## Requirements` heading to a file without it, as decision-59 does for `architecture.md`. The exception of §4.3 and §4.5 widens to creating either file, still only inside `specs/`.
5. **Conflict comparison.** A MODIFIED or REMOVED block conflicts (SPEC301, SPEC304) when its lines from heading to last non-blank line, each without its line end, differ between the `Based on` commit and now, or when the file at that commit holds no block with that id.
6. **The git read.** One `git cat-file blob --end-of-options <commit>:./specs/<context>/<file>` per file and commit, run in the repository root through the §6 git runner, with the §9.4 identity environment plus `GIT_NO_REPLACE_OBJECTS=1` and `GIT_NO_LAZY_FETCH=1`, at most 1 MiB of output read. A shallow or partial clone that lacks the commit or blob gets SPEC302, as do an unknown commit, a missing file, more than 1 MiB and text that is not UTF-8; CI that runs archive checks out the full history.
7. **File mode.** A rewritten file keeps the permission bits of the old one, less the set-user-id, set-group-id and sticky bits; a created file gets `0644`.

The work splits in two pull requests: TASK-185.3.1 builds the pure archive plan in alz-core (merge, conflicts, link rewrite, read-back, merged-store lint), and TASK-185.3.2 the git read, the clock, the write protocol, the command, the `.layer/` invariant, the docs and the security review. TASK-185.3 is their parent.

## Consequences

- `docs/LAYERING-SPEC.md` §9.6 "Archive" states all seven behaviours, the byte rules of the merge, the write protocol (check everything, write files in path order, move the folder last without replacing), a failure part way, the output lines and the exit codes, marked planned for TASK-185.3.1 and TASK-185.3.2. §4.3, §4.5, §9.6 "Links", the rule catalogue (SPEC302 widened, SPEC305 added) and the §10 command row follow.
- `docs/target-facts.md` §22 records the git facts the read relies on (the `./` form, `--end-of-options`, the failures, shallow and partial clones with `GIT_NO_LAZY_FETCH`), checked with git 2.50.1.
- A CI job that runs `alz spec archive` needs `fetch-depth: 0` or an equivalent full clone; the command's docs in TASK-185.3.2 say so.
- TASK-185.3.2 changes the repository invariant in `.layer/instructions/50-repo.md` to name the exception, then runs `mise run alz:build` and `mise run alz:check`.
- The command is new and changes no layer format, generated file or lock, so it ships in a minor release through TASK-185.12, which now depends on TASK-185.3.2.
- Until TASK-185.16 lands, SPEC305 is the only guard against a fence left open in a merged requirement block, and it catches it only at archive time.
