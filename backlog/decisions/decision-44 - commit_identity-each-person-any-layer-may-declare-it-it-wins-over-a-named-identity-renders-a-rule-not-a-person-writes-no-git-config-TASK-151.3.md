---
id: decision-44
title: >-
  commit_identity each-person: any layer may declare it, it wins over a named
  identity, renders a rule not a person, writes no git config (TASK-151.3)
date: '2026-11-30T09:46:00Z'
status: accepted
---

## Context

`commit_identity` (spec §7.12, §9.4; decision-11, decision-13, decision-14) was designed for one
owner. With a declaration, the generated `AGENTS.md` names that person as author and committer
and tells the agent "If `git var GIT_AUTHOR_IDENT` shows another identity, do not commit; report
it." `alz init` and `alz build --adopt` add the declared `user.name` and `user.email` to the
clone's `.git/config` when they are missing, which is the normal state of a fresh clone.

`AGENTS.md` is committed and identical for everyone who clones the repository, and builds are
deterministic, so its text cannot depend on who reads it. The team pilot (TASK-151: about eight
people, most new to Claude Code) and outside contributors to this public repository
(CONTRIBUTING.md already tells them to work around the section) read a rule that makes their
agents refuse to commit. `alz check --skip-identity` only silences the check; it does not change
the instructions or the setup write.

Options weighed (TASK-151.3):

1. **Stack convention only**: team repositories stack a team or client layer first, never the
   personal layer, and declare nothing. No code, but no Commits section at all (the trailer and
   "no CI or shared identity" rules go too), no guarantee (any stack with the personal layer
   first repeats the problem), and no answer for a public repository with contributors.
2. **Owner-only identity**: render the named identity but write and check it only on its
   owner's machine, known from a machine-local list of accepted identities or a terminal
   confirmation. alz cannot know who runs it without such a file or a prompt; it would fix the
   setup write (and the "Trust" weakness of §7.12) but not `AGENTS.md`, which cannot vary per
   machine without breaking byte-identical builds and `alz check` in CI.
3. **A rule instead of a person**: a second form of the same field, `commit_identity:
   each-person`, rendering a Commits section that tells each person's agent to commit under that
   person's own git identity, and writing nothing.
4. **A separate switch**: a new layer field or a repository manifest option (`options:`). Works,
   but a second field needs its own precedence against `commit_identity`, and a manifest option
   cannot be set once for all of a client's repositories.
5. **Soften the named text** ("anyone else commits as themselves"): the agent cannot tell another
   person from the owner with a wrong identity, so the named section would lose the one thing it
   is for.

## Decision

Proposed (the owner decides): option 3.

- `commit_identity` takes either the named mapping (`name`, `email`, unchanged) or the text
  `each-person`, exactly. Any other text, number, boolean or list is the schema error `layer`
  naming the field, never its value.
- Any layer may declare `each-person`: first, client, group or repo layer, public or private,
  inside the repository or outside. It writes nothing, names nobody and starts no git command,
  and the repository already chooses its stack, so it grants no power the repository lacks.
- `each-person` wins: if any layer declares it, no named identity applies in that build,
  whatever the order. The named rules of decision-13 still apply to named declarations, and
  their refusals and the two-client conflict stay build errors.
- The Commits section becomes the `each-person` text of §7.12 and names the most specific layer
  that declares it (the last in stack order); the header lists that layer's `layer.yaml`.
- With `each-person`, `init`, `build`, `build --adopt` and `check` run no git command for the
  identity, write nothing to `.git/config` and print nothing about it; `--skip-identity` is
  accepted and changes nothing.
- alz never tries to tell who runs it. A person who wants a particular identity in a shared
  repository sets it in their own git configuration.
- The value is spelled `each-person`. `shared` was rejected because the rule itself forbids a
  shared identity.

## Consequences

- A teammate's agent in a repository whose stack declares `each-person` commits under that
  person's own identity with the agent trailer, and no alz command writes another person's
  identity into that clone (TASK-151.3 AC #1, AC #2).
- Stacks that declare only named identities, or none, build byte-identical output; this
  repository and the golden trees do not change.
- The layer format and generated output change: the next minor release (0.3.0 at the time of
  writing) with a CHANGELOG entry, and the README "Commit identity" section and CONTRIBUTING.md
  change in the same pull request as the code.
- The owner loses alz's identity check in repositories that declare `each-person`; their own git
  configuration has to carry a client-issued email there.
- A layer that flips a stack to `each-person` changes `AGENTS.md`, which shows in the build diff
  and names the layer; alz prints no separate note.
- Open for the owner: whether this repository's own `.layer/` declares `each-person` for
  contributors (an agent-layer change), and whether a later machine-local acceptance list
  (option 2) is wanted for writes in one-person repositories. TASK-57's plan to stack the
  personal layer on a starter makes it a second layer, which §7.12 does not let declare a named
  identity; TASK-57.1 has to resolve that.
