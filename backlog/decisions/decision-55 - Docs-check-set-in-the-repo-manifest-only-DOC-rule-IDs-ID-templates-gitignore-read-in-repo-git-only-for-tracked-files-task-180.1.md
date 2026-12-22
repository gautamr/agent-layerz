---
id: decision-55
title: >-
  Docs check: set in the repo manifest only, DOC rule IDs, ID templates,
  gitignore read in-repo, git only for tracked files (task-180.1)
date: '2026-12-21T14:39:00Z'
status: accepted
---
## Context

A client hub session handed over a rule (TASK-180, owner-approved 2026-12-21): a hub repository
holds the board and the full audit trail of its docs; every other repository holds only
final-state docs, whose audit trail is their front matter (created, last-reviewed, owner). A doc
may point to a decision or story by one id but never narrates task history. The first users are
one client hub and five sibling repositories, and the personal layer's documentation,
distill-sources and trace-report skills will cite the rule ids. TASK-180.1 fixes the contract in
spec §5.2 "The docs section", §9.5 and §10.3 "`alz check docs`"; TASK-180.2 to 180.6 build it.

Everything the check reads is repository content and untrusted (AGENTS.md invariants, the
threat-model skill): file names, Markdown, `.gitignore` files and `.git/config`. The check must
read only inside the repository root, follow no link, write nothing and stay fast on hostile
text. `alz check --lock-only` exists so that CI needs no credential for a private layer, and the
sibling repositories stack a private client layer.

## Decision

Proposed; each point is a recommendation for the owner to accept or change.

1. **Where `docs` is set.** Only in the repository's own `layer.yaml` (§5.2). `docs` in a
   layer's `layer.yaml` is an unknown field, so nothing merges across the stack and no layer can
   lift a rule another set; `ignore` and `allow` live next to the paths they name. So the check
   reads the repository alone, and `alz check docs`, `alz check` and `--lock-only` agree.
   Rejected for now: layers that add `history_ids` and `front_matter` keys by union (stricter
   only). Then `alz check docs` would have to resolve the stack (cache, network, credentials), or
   `alz build` would record the merged settings in `layer.lock`, a lock format change. Each
   sibling repeating one `history_ids` line costs less. A later minor release can add it with the
   lock record.
2. **Rule ids.** `DOC` and three digits: DOC1xx final-state rules (repo role), DOC2xx sources
   rules (both roles), DOC9xx files the check cannot read. Ids are never reused or renumbered.
3. **History ids are templates, not regular expressions.** `<prefix><n>`: a prefix of 1 to 32
   ASCII letters, digits or `- _ . # /`, then `<n>` (one or more digits) at the end, matched
   ignoring ASCII case with a boundary on both sides. Matching is linear per line and template,
   and no regex is compiled from repository text. Backlog.md prefixes are letters only (`backlog
   init --help`, 1.55.3), so every board id fits. `task-<n>` is always on; at most 16 templates.
4. **Pointer or narration.** A doc points with its front matter `ref` (one id), which the line
   rules skip. In the body any id of a family that is no template is fine (`See decision-12`); a
   body line naming a history id fails whatever its words. Rejected: allowing one distinct
   history id per body, which lets one-id narration pass and makes findings move as a doc grows.
5. **Raw sources: extension or first bytes.** A list of document, image, audio and video,
   transcript, mail and archive extensions, or one of a fixed list of signatures in the first 16
   bytes. Both are cheap and need no parser. Text exports (txt, CSV, JSON, HTML) are not found;
   SVG is not a raw source; a raster diagram needs an `allow` entry.
6. **Ignored: alz evaluates the repository's own `.gitignore` files; tracked: one hardened
   `git ls-files`.** Threat model of the alternative, `git check-ignore`: it reads the index, so an
   untrusted `.git/config` can run a command through `core.fsmonitor` (closable with `-c
   core.fsmonitor=false`, as §9.4 does). It also reads `.git/info/exclude` and `core.excludesFile`,
   which the repository does not commit, so it passes for one person and fails in CI. Its `-v`
   output echoes patterns from whatever file `core.excludesFile` names. So alz decides "ignored"
   with a pure gitignore(5) matcher in alz-core over the `.gitignore` files on the path,
   case-sensitive as on Linux, with no backtracking (the `ignore` crate or our own, through
   dependency intake in TASK-180.4). "Tracked" (TASK-180.4 AC #1) cannot be read without the
   index, so it is one `git -c core.fsmonitor=false --literal-pathspecs ls-files -z -- <folder>`
   through the git runner. That is the same form as the memory-mode call (§7.14, §9.4), with no
   shell, no terminal and the 2 minute deadline. It is the one exception to `--lock-only`'s "never
   runs git": local, no network, no credential.
7. **Sources rules run in both roles** when the sources folder exists. The repo role exempts raw
   sources inside the sources folder, so that folder must be shown to be ignored there too.
8. **Front matter.** `created`, `last-reviewed` (both `YYYY-MM-DD`, real Gregorian days taken
   as written, `last-reviewed` not before `created`, no clock) and `owner` (a role
   `^[a-z][a-z0-9-]{0,63}$` or an `@` handle; never a name with a space or an email address)
   are always required; `docs.front_matter` adds keys. Only docs in doc folders need it; root
   files such as README.md do not.
9. **Read limits.** A doc or `.gitignore` file of at most 1 MiB (as for `layer.yaml`), opened
   without following a link; a `.gitignore` line of at most 4096 bytes, so one path against one
   pattern stays bounded; at most 16 bytes of any other file. No line limit for docs: every rule
   is linear and no finding prints a line. Over a limit is a finding (DOC902, DOC903), never a
   silent skip.
10. **CHANGELOG.md.** The root `CHANGELOG.md` is exempt from DOC104 (a changelog heading) only.
    DOC102 still reads it, so a changelog that names tasks is listed in `allow` with a reason.
11. **Output and exit codes.** Findings are §10.1 diagnostics with the one code `docs`:
    `error [docs] <path>:<line>: <rule> <message>`, sorted, never printing file text. Exit codes
    are §10.1's (0, 1, 2, 70); a finding is an error. `alz check docs` without `docs` is an
    error, so a CI step cannot pass unchecked; `alz check` without `docs` is unchanged.
12. **Windows.** `/` in findings, `\` accepted in manifest paths, every reparse point a link
    (DOC901), names compared ignoring ASCII case on every platform, `.gitignore` matched
    case-sensitively.

## Consequences

- A repository that sets `docs` needs alz 0.7.0 (a minor release); older versions refuse the
  manifest. Repositories without `docs`, the generated output and the lock format are unchanged.
- TASK-180.2 AC #3 ("a lower layer cannot lift a rule a higher layer set") becomes "`docs` in a
  layer's `layer.yaml` is refused" under point 1; the owner rewords it or picks the rejected
  option. TASK-180.4 runs DOC201 and DOC202 in both roles (point 7).
- Each sibling repository writes its own `docs` section (`role: repo` and the hub's task
  template). The skills cite the DOC ids, the front matter keys, `ref` and the sources names
  `MANIFEST.md` and `SHA256SUMS`, which they must match.
- A Stop hook or CI step that runs `alz check` also enforces the docs once `docs` is set.
- `--lock-only` now runs one local git call when `docs` is set (§10.4).
- Known gaps (§9.5 "Limits"): tasks named in words, a board in a custom folder, text chat
  exports, docs outside the listed folders, setext headings, sources in git history. The check
  is a guard against drift, not a security boundary.
