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

Refinements from the architecture and security reviews of the spec text (2027-01-01), which keep the owner's answers and add to them; the owner confirms them with the spec:

8. **Merge order (to 1 and 4).** Each file is edited in two passes: the MODIFIED and REMOVED edits on the file as read, then the ADDED blocks after the last non-blank line of the last `## Requirements` (or `## Elements`) section as the first pass leaves it. A block's section is the one that holds it when a `spec.md` has several. A delta's text is cut after its last non-blank line once its `Based on:` and `Was:` lines (outside fenced code) are gone, so a MODIFIED delta equal to the old content leaves the file byte-identical.
9. **Links into change folders (to 1).** A moved block's link into its own change folder is rewritten to the same path under `specs/archive/<yyyy-mm-dd>-<change-id>/`; a link into another open change's folder, or to `specs/changes/` itself, refuses the archive with the new rule SPEC307.
10. **Read-back (to 3).** SPEC305 also refuses when a block's content is not its planned text, or when a line outside the merged spans changes whether it is inside fenced code, or when a fenced code block that a merged block opens does not close inside it, so a fence left open at the end of an ADDED block cannot swallow later prose.
11. **After-merge findings (to 2).** A finding names a path and line that exist now (a merged block's line in `deltas.md` or `design.md`). Findings in other open changes print as notes: when one open change removes a block that another modifies or removes, the store is not lint-clean after the first is archived until the second is rebased; when the first only modifies it, the store stays clean and the second's archive gives SPEC301.
12. **Bounded history reads (to 6).** More than 64 distinct pairs of a living file and a `Based on` commit, counted in path and then line order, refuse before any git runs, under the new rule SPEC306 ("rebase the deltas onto fewer commits"). All history calls of a run share a budget of 300 seconds, past which the run is the error `git`. Each pair is read once and its text dropped after the comparison, and the runner ends git's process group once the output passes 1 MiB. A `git cat-file --batch` reader is a possible later optimisation, not part of this work.
13. **Hardened git read (to 6).** The read also sets an empty `GIT_ALLOW_PROTOCOL` and `-c core.fsmonitor=false`. git honours `GIT_NO_LAZY_FETCH` only from 2.45 (spec §6 said 2.44), and the empty `GIT_ALLOW_PROTOCOL` stops the lazy fetch on every git from 2.30 (target-facts §22), so the 2.30 floor stays. A `git rev-parse --git-dir` first tells a folder git does not take as a repository (or a `safe.directory` refusal) from a missing file, as the error `git`, not SPEC302. TASK-186 brings the empty `GIT_ALLOW_PROTOCOL` to the tree reads of §6.
14. **Safer writes (to 7).** A run that writes holds a non-blocking `flock` on the `specs/` folder from its first read until the folder moves (a failure other than contention is `cannot lock specs/: <cause>`), and opens every other `specs/` folder from that handle. A file to rewrite must have one link, belong to the user alz runs as and have a group that user is in, all from the same `fstat` as the bytes check, which also gives the kept mode and group: the temporary file gets the old group with `fchown` before its permission bits and the rename, because on Linux a new file takes the process's group (target-facts §22). ACLs and extended attributes are not kept; a default ACL of the folder applies. Each file is checked again, mode, group and bytes, just before its rename. A dry run makes the same read-only checks. A created file gets `0644` less the umask. On a failure after anything was written, the creation of `specs/archive/` included, archive restores each written file from the bytes it read while the file is still what it wrote, leaves a file edited since then alone as not restored, unlinks the files it created and reports each as restored or not. Archive on Windows exits 69 until the Windows build has folder handles.
15. **Merging the pull request (to 6).** The Based on check sees only the branch archive runs on, so the pull request that archives a change merges only while it is up to date with the default branch, with archive run again after each rebase (the branch protection rule that requires branches to be up to date before merging); the teammate guide (TASK-185.11) says so.

The work splits in two pull requests: TASK-185.3.1 builds the pure archive plan in alz-core (merge, conflicts, link rewrite, read-back, merged-store lint), and TASK-185.3.2 the git read, the clock, the write protocol, the command, the `.layer/` invariant, the docs and the security review. TASK-185.3 is their parent.

## Consequences

- `docs/LAYERING-SPEC.md` §9.6 "Archive" states all seven behaviours, the byte rules of the merge, the write protocol (check everything, write files in path order, move the folder last without replacing), a failure part way, the output lines and the exit codes, marked planned for TASK-185.3.1 and TASK-185.3.2. §4.3, §4.5, §9.6 "Links" and "Limits", the rule catalogue (SPEC302 widened, SPEC305 to SPEC307 added) and the §10 command row follow.
- `docs/target-facts.md` §22 records the git facts the read relies on (the `./` form, `--end-of-options`, the failures, shallow and partial clones with `GIT_NO_LAZY_FETCH` and an empty `GIT_ALLOW_PROTOCOL`, programs from the repository's config, the folder lock), checked with git 2.50.1 and against git's source at 2.30, 2.44 and 2.45.
- A CI job that runs `alz spec archive` needs `fetch-depth: 0` or an equivalent full clone; the command's docs in TASK-185.3.2 say so.
- TASK-185.3.2 changes the repository invariant in `.layer/instructions/50-repo.md` to name the exception, then runs `mise run alz:build` and `mise run alz:check`.
- The command is new and changes no layer format, generated file or lock, so it ships in a minor release through TASK-185.12, which now depends on TASK-185.3.2.
- Until TASK-185.16 lands, SPEC305 is the only guard against a fence left open in a merged requirement block, and it catches it only at archive time; TASK-185.12 therefore depends on TASK-185.16 as well.
- The rule catalogue gains SPEC306 and SPEC307; SPEC144 and SPEC150 can also come from archive, after the merge.
- Spec §6 now says git honours `GIT_NO_LAZY_FETCH` from 2.45, and §10.1 names `alz spec archive` on Windows among the commands that exit 69.
- The Based on check sees only the history of the branch archive runs on, so the teammate guide (TASK-185.11) asks for a branch that is up to date with the default branch; an agent can run archive, and the review of its diff is the guard (§9.6 "Limits").
