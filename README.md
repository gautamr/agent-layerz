# agent-layerz

[![CI](https://github.com/gautamr/agent-layerz/actions/workflows/rust.yml/badge.svg)](https://github.com/gautamr/agent-layerz/actions/workflows/rust.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Rust 1.100](https://img.shields.io/badge/rust-1.100-orange.svg)](Cargo.toml)

**Your `AGENTS.md`, `CLAUDE.md`, `.claude/` and `.mcp.json` are copied into every repository, and
every copy drifts: a fix in one repo never reaches the other nine, and a client's rule ends up
where it does not belong.** `alz` lets you write that configuration once, in layers (personal,
client or team, repository), and compiles it deterministically into the native files each coding
agent reads.

```text
personal (public)  →  client or team (private)  →  repo (.layer/)  ──alz build──▶  AGENTS.md, CLAUDE.md, .claude/, .mcp.json
```

The output is ordinary committed files. Teammates, CI and every Claude Code account on your
machine see the same setup. Teammates never need `alz` installed: only whoever maintains the
layers does, and CI if it runs `alz check`.

**On a team and new to Claude Code?** Read the [teammate guide](docs/teammate-guide.md): working in
a repository built by `alz`, Windows first.

## Why this exists

I work for several clients at once. Each has its own repositories, its own rules, often its own
commit email, and its own Claude Code account (`CLAUDE_CONFIG_DIR`). How I want agents to work
(my standards, my skills, my reviewer and architect agents, my safety rules) is the same
everywhere.

Before `alz` I kept that setup as a harness of files and copied it into each project. Every copy
drifted. A better rule had to be pasted into every repository by hand. A client's private rules
had nowhere to live except next to my public ones. And because Claude keeps its memory per
account, switching accounts meant starting cold.

So the setup became layers. My public personal layer is pinned by tag in every repository. Each
client gets a private hub repository whose `layer/` holds that client's rules, identity and MCP
servers. Each repository keeps only its own commands in `.layer/`. When I change a rule, I change
it once, tag it, and run `alz build`; `alz check` in CI tells me when a repository falls behind.
This repository builds its own agent configuration with `alz` the same way.

## Quick start

Install (macOS and Linux; see [Install](#install) for every option):

```sh
mise use -g github:gautamr/agent-layerz    # or: cargo install alz --locked
```

In an existing repository:

```sh
alz init --stack github:<owner>/<layer-repo>@<tag>   # optional: --hub ../client-hub
alz build --adopt     # moves hand-written agent config into .layer/, then builds
alz ls                # every agent, skill, rule, hook and MCP server, and the layer it comes from
alz check             # in CI: fails when the generated files or the lock are out of date
alz check --lock-only # in CI without the private layers: drift against layer.lock only
```

`github:<owner>/<layer-repo>@<tag>` is your personal layer: a git repository pinned to one of its
tags. `alz init --kind layer` in an empty folder scaffolds one. Without a personal layer yet,
`alz init` alone gives a repo layer in `.layer/`; add more general layers to `layer.yaml` later.
Use only layers you trust: their hooks run as commands, and when the repository has no git
identity of its own, `alz init` and `alz build --adopt` set it from the layer's `commit_identity`.

## Recipes by workflow

Each recipe below was built and checked with `alz` before it was written here, with local clones
standing in for the `github:` sources.

### 1. The solo developer: one personal layer, every side project

Your coding style, favourite skills, MCP servers and safety rules live in one public git
repository. Every project stacks it by tag.

```yaml
# my-agent-layer/layer.yaml
name: personal
kind: personal
visibility: public
version: 1.0.0
commit_identity:
  name: Your Name
  email: you@users.noreply.github.com   # prefer a no-reply address in a public layer
```

```markdown
<!-- my-agent-layer/instructions/10-style.md -->
# How I work
- Small commits, tests first, no dead code.
```

```markdown
<!-- my-agent-layer/skills/tdd/SKILL.md -->
---
name: tdd
description: Write the failing test first, then the smallest change that passes it.
---
Red, green, refactor.
```

```yaml
# my-agent-layer/mcp.yaml: defined here, switched on per repository
context7:
  transport: http
  url: https://mcp.context7.com/mcp
```

```yaml
# my-agent-layer/permissions.yaml
deny:
  - "read:.env*"
  - "bash:git push --force*"
```

```sh
cd my-agent-layer && alz lint --layer . && git tag v1.0.0 && git push origin main v1.0.0
```

Then, in each project:

```yaml
# side-project/layer.yaml
stack:
  - source: github:you/my-agent-layer@v1.0.0
  - source: path:./.layer          # this project's own commands, always last
targets: [claude]
mcp:
  enable: [context7]
```

```sh
alz build      # writes AGENTS.md, CLAUDE.md, .claude/ and .mcp.json, pinned in layer.lock
alz ls         # lists the skill tdd and the MCP server context7, each from layer personal
alz check      # also checks that git commits as the identity your layer declares
```

When the project's git identity differs from the one your layer declares, `alz check` fails and
prints the exact `git config --local` command that fixes it.

### 2. The freelancer or agency developer: client A never sees client B

Each client gets a private hub repository. Its `layer/` folder is that client's layer: rules,
private MCP servers, and the commit email the client issued you.

```yaml
# client-a-hub/layer/layer.yaml
name: client-a
kind: client
visibility: private
version: 0.1.0
commit_identity:          # replaces your personal identity in client A's repositories
  name: Your Name
  email: you@client-a.example
```

```yaml
# client-a-hub/layer/mcp.yaml
client-a-tracker:
  transport: stdio
  command: npx
  args: ["@client-a/tracker-mcp"]
  env_from: [CLIENT_A_TRACKER_TOKEN]   # names of variables only; values are never stored
```

```yaml
# client-a-hub/layer/permissions.yaml
deny:
  - "read:**/*.pem"
ask:
  - "bash:git push*"
```

```sh
cd client-a-hub && alz lint --layer layer && git tag layer-v0.1.0
cd ../billing-api && alz init --stack github:you/my-agent-layer@v1.0.0 --hub ../client-a-hub
```

```yaml
# billing-api/layer.yaml
stack:
  - source: github:you/my-agent-layer@v1.0.0
  - source: path:../client-a-hub/layer
    ref: layer-v0.1.0            # read from this git tag, not the working tree
  - source: path:./.layer
targets: [claude]
workspace:
  hub: ../client-a-hub           # the hub's docs, granted to agents as an additional directory
mcp:
  enable: [client-a-tracker]
memory:
  id: billing-api                # project memory, kept per client (0.3.0)
```

What the build gives you:

- `AGENTS.md` ends with a `Commits` section naming `you@client-a.example`, declared by layer
  `client-a`; in client B's repositories it names client B's email.
- `.mcp.json` passes `CLIENT_A_TRACKER_TOKEN` through by name. No token is ever written.
- Claude's memory for this repository lives in
  `~/.local/share/agent-layerz/memory/client-a/billing-api/`, for every account on the machine,
  and never mixes with another client's.
- A public layer is scanned for secrets and for the `forbid_patterns` it declares, so private
  names do not leak into it. Remember that those patterns are part of the public layer.

### 3. The engineering team: guardrails nobody can loosen

The team layer holds the floor: deny rules, a locked hook, the permission mode, and a commit rule
that lets each person commit as themselves.

```yaml
# team-agent-layer/layer.yaml
name: acme-team
kind: team
visibility: private
version: 1.2.0
commit_identity: each-person    # no named person: everyone commits as themselves (0.3.0)
```

```yaml
# team-agent-layer/permissions.yaml
deny:
  - "read:.env*"
  - "read:**/*.pem"
  - "bash:git push*"
ask:
  - "bash:git commit*"
default_mode: default
floor: true                     # no repository may choose a looser mode
disable_bypass_mode: true
```

```yaml
# team-agent-layer/hooks/hooks.yaml
- id: no-secrets-in-edits
  event: pre_tool
  match: { tools: [write, edit], paths: [".env*", "**/*.pem"] }
  run: scripts/no-secrets.sh    # the layer's hooks/scripts/no-secrets.sh, copied into the repo
  on_fail: deny
  locked: true                  # no later layer can disable it
```

```yaml
# orders-service/layer.yaml
stack:
  - source: github:acme/team-agent-layer@v1.2.0
  - source: path:./.layer
targets: [claude]
```

A repository that tries to loosen the floor does not build:

```text
error [permission-floor] orders-service:permissions.yaml: deny rule 'bash:git push*' is set by layer acme-team and cannot be removed by layer orders-service
error [hook-locked] orders-service:hooks/hooks.yaml: hook 'no-secrets-in-edits' is locked by layer acme-team and cannot be disabled by layer orders-service
error [permission-floor] orders-service:permissions.yaml: default_mode 'bypass_permissions' is looser than the floor 'default' set by layer acme-team and cannot be set by layer orders-service
```

In CI, fail the pull request when someone edits a generated file by hand or forgets to rebuild:

```sh
mise use -g github:gautamr/agent-layerz    # or: cargo install alz --locked
alz check                                  # with each-person there is no identity to skip
```

Teammates only clone and run `claude`. `alz explain hook no-secrets-in-edits` shows which layer
set a guardrail and what it compiled to.

In CI, run `alz check --lock-only` on every change: it needs no credential for the private team
layer and fails on a hand-edited or missing generated file. It is a drift check, not a security
check, so also run the full `alz check` where the layers can be read, such as on the protected
branch or on a schedule.

## How merging works

- **Specific layers override general ones.** The repository beats the team, the team beats
  your personal layer, for any named item.
- **Collections combine.** Instructions, allow, ask and deny lists and hooks from every layer
  are kept, in stack order.
- **Security only gets stricter.** Removing a deny rule, disabling a locked hook or choosing a
  looser permission mode further down the stack is a build error that names the layer.
- **Same inputs, byte-identical outputs.** `layer.lock` pins every layer, so `alz check` is an
  exact comparison, and CI can trust it.

<details>
<summary>The algebra behind it</summary>

Most merges in `alz` are algebraic structures with written laws, and a property test checks each
law on generated inputs. A stack of layers is a fold:

```text
v = e ⊕ v₁ ⊕ v₂ ⊕ … ⊕ vₙ        layers from most general to most specific; e: "says nothing"
```

| Structure | Merge `a ⊕ b` | Laws | Used for |
| --- | --- | --- | --- |
| Last-writer-wins | `b` when set, else `a`; per key for named items | monoid: associative, with identity | an agent's scalar fields; skills, commands, MCP servers and model aliases by name |
| Ordered union | `a ∪ b`, first occurrence kept | idempotent monoid; commutative as a set | `allow`, `ask` and `deny` lists, a rule's paths |
| List edit | `+[…]`, `-[…]`, `[…]` composed | monoid acting on lists: `apply(a ⊕ b) = apply(b) ∘ apply(a)` | an agent's tools and skills, permission list edits |
| Rule chain | a defining file resets, an extending file adds | monoid | path-scoped rules |
| Deep merge | maps per key, lists by union, else `b` | semigroup on trees of one shape | settings, an agent's native fields |
| Floor | `max(a, b)` on a strictness order | join-semilattice; monotone: `a ⊕ b ≥ a` | the `default_mode` floor |
| Narrowing | `a ≽ b`: `a` grants all `b` does | preorder: reflexive, transitive | overlays may only narrow tools |

Where a law alone cannot keep the stack safe, the merge refuses instead. What the laws give you:
associativity (each structure folds the same in any grouping), identity (a layer that says
nothing about an item leaves it alone), idempotence (a repeated rule changes nothing) and
determinism (same inputs give byte-identical files).

[docs/algebra.md](docs/algebra.md) states each law at the level its test checks it, gives the
exceptions (deep merge when a path changes kind, and the items that are not one structure, such
as instructions and hooks) and a reading list, from property-based testing to lattices, CRDTs and
reproducible builds.

</details>

## Command cheat sheet

### Setup and build

| Command | Does |
|---|---|
| `alz init [--stack <source>]… [--hub <dir>]` | Scaffold `layer.yaml` and `.layer/`. `--hub` adds the hub's client layer at its newest `layer-v*` tag. `--kind layer` scaffolds a new layer. With a named commit identity it also sets the repo-local git identity. |
| `alz build [--adopt]` | Resolve, merge and write the generated files and `layer.lock`. `--adopt` first turns hand-written native config into repo-layer sources; if any part cannot be adopted safely, nothing changes. `--adopt` also sets the repo-local git identity; plain `build` warns when it differs from the named one. |
| `alz diff` | Show what the next build would change. |

### Inspect and debug

| Command | Does |
|---|---|
| `alz ls [--live]` | List built items and the layer that decides each; with `memory` set, the project memory store too. `--live` asks Claude Code what it loaded (one short model call) and fails on anything missing. |
| `alz explain <type> <name>` | Every layer that contributed to an item, in order, and the merged result. |
| `alz doctor` | Agents and skills in account folders that collide with the built ones, the installed Claude Code version against the verified range, files Claude Code also loads from folders around the repository, and the build's own diagnostics; with `memory` set, the project memory store and whether its folder exists. |
| `alz account which` | The account each target (Claude Code, Codex) would use in this directory, where it comes from and why each other source was skipped; read-only. Exits 1 when a named account cannot apply. |

### CI and security

| Command | Does |
|---|---|
| `alz check [--skip-identity] [--lock-only]` | With `--lock-only`: compare the repository with `layer.lock` alone, reading no layer, cache or network; a drift check, not a security check (an edited lock with edited files passes). Otherwise rebuild in memory; fail if the repo, the `.gitattributes` block or the lock differs, or the effective git identity differs from the named commit identity. `--skip-identity` skips that last check; with `each-person` there is none. |
| `alz check docs` | Check this repository's docs against the rules of its `docs.role` (see [Documentation rules](#documentation-rules)) and print each finding as `path:line` with a rule id such as `DOC104`. Reads only the repository, follows no link and writes nothing. Exits 0 when nothing is found, 1 on any finding or error, 2 for a usage error. Plain `alz check` does not run it yet. |
| `alz lint [--layer <path>]` | Validate a layer (`--layer`), or this repository's stack and lock: schema, leak guard for public layers, slots. |
| `alz account allow [--remove]` | Accept (or withdraw) the account this repository's layers name: shows what it would record and asks you to type each account name. Only a person at a terminal outside an agent session can run it; there is no `--yes`. Writes `${XDG_STATE_HOME:-~/.local/state}/agent-layerz/allowed.yaml`. Until it runs, a layer-named account does not apply; `alz build` and `alz check` print the command on a terminal. |

### Spec store

| Command | Does |
|---|---|
| `alz spec lint [--change <id> [--gate <gate>]] [--scenarios]` | Check the spec store in `specs/` and print each finding as `<path>:<line>` with its rule id; reads only the repository and writes nothing. |
| `alz spec archive <id> [--dry-run]` | Merge one open change into the living specs and architectures, rewriting the relative links of the blocks it moves, and move the change folder to `specs/archive/<date>-<id>/`. It prints the diff first, and on any finding, a conflict with a later edit included, changes nothing. `--dry-run` prints the diff and writes nothing. Checking a change that modifies or removes a block reads git history at each `Based on` commit, so a CI job needs the full history (`fetch-depth: 0`). Not available on Windows (exit 69). |

## Layers in detail

A layer is a directory, usually its own git repo. Every part is optional:

```text
<layer>/
├── layer.yaml            name, kind, visibility (public | private | confidential), version, commit_identity
├── instructions/*.md     concatenated into AGENTS.md, in stack order then file order
├── agents/<name>.md      subagents; <name>.overlay.md extends an agent from a general layer
├── skills/<name>/        Agent Skills (SKILL.md plus files); the most specific layer wins
├── commands/<name>.md    user-invoked skills
├── rules/<name>.md       path-scoped rules (frontmatter `paths:`)
├── hooks/hooks.yaml      hooks; `locked: true` stops later layers from disabling one
├── permissions.yaml      allow / ask / deny; deny rules can never be removed downstream
├── mcp.yaml              MCP server definitions; repos enable the ones they need
├── models.yaml           model aliases and role routing
├── settings.yaml         other native settings, by target
└── targets/claude/…      raw files copied as-is (escape hatch)
```

The repository lists its stack, most general first, in its own `layer.yaml` (the manifest). Besides
`stack`, it may set `targets`, `workspace.hub`, `mcp.enable`, `memory.id` and `protected_paths`.

Agents are written in a neutral schema. Fields only one tool understands go under its name:

```markdown
---
name: architect
description: Plans slices and owns the API contract.
tools: [read, grep, glob, write, edit, bash]
model: strong                  # an alias from models.yaml
memory: project
claude:
  effort: xhigh
  maxTurns: 60
---
You are the architect…
```

Hooks either ship a script inside the layer (`run: scripts/guard.sh`) or run a command as
written (`command: '"${PROJECT_DIR}"/scripts/check.sh'`). Events are neutral (`pre_tool`,
`post_tool`, `stop`, …) or a tool's own (`claude:Notification`).

### Project memory

Claude keeps its auto memory in a folder inside the account folder, so switching accounts loses
it. A repository opts in to one store per project by naming it in `layer.yaml`:

```yaml
memory:
  id: billing-api        # lower-case letters, digits and '-', like an account name
```

`alz build` then writes `autoMemoryDirectory` into the committed `.claude/settings.json`, pointing
at `~/.local/share/agent-layerz/memory/<client>/billing-api/` on every machine, and adds one line to
`AGENTS.md` that names the store and its `handoff/latest.md`. `<client>` is the name of the stack's
private `kind: client` layer outside the repository, or `_` when there is none, so two clients never
share a store. Every account on a machine reaches the same store; the build only names the folder
and never creates or reads it. `alz ls` and `alz doctor` show it. `settings.yaml` can no longer set
`autoMemoryDirectory`, and a layer that sets `block_reads_outside` together with `memory` gets a
warning, because Claude then neither loads nor saves memory in a folder that repository settings
choose. Needs agent-layerz 0.3.0.

#### Already have Claude memory for this repository? Migrate it first

Once a repository sets `memory.id`, Claude loads memory only from the project store. The notes you
built up before sit in each account folder, in `projects/<key>/memory/`. They are not lost, but
Claude no longer loads them. Copy them into the store before the first build or pull that sets
`memory.id`, or before you next start Claude in the repository. If you run `alz`, use the command
below. The by-hand steps after it are for teammates who never run `alz`. Neither deletes or edits
the originals.

`alz build` and `alz doctor` warn once for each account folder that holds notes the store lacks
(`warning [memory-migrate]`), and `alz memory migrate` moves them. Run it yourself in a terminal
window, outside an agent session: it reads your notes, so it refuses to run for an agent, and it has
no `--yes`. It needs `memory.id` in `layer.yaml` and the layer cache, so run `alz build` once first
if it says to. It plans first and writes nothing:

```sh
alz memory migrate
```

The plan names the key, each folder it reads and every note: `copy`, `same` (the store already has
it), `keep both` (the name is taken by other content, so the note goes in as
`<name>.alz-<hash>.md` with a line in `MEMORY.md`) or `skip` with the reason. A note that holds a
credential is skipped, named by the kind of finding and never its text, and the run then exits 1
after it has done the rest. The plan ends with the line to run next, with a 12-digit plan:

```sh
alz memory migrate --apply 0123456789ab
```

`--apply` plans again and applies only if the plan is still the one you saw; otherwise it prints the
new plan and changes nothing. It never overwrites a file in the store. It adds provenance to each
copied note (`alz_migrated_from`, `alz_source_sha256`), adds the index lines the store lacks to
`MEMORY.md`, and first saves the store's `MEMORY.md` and a ledger of what it adds in
`<store>/.alz/backup/<time>/`; to undo a run, restore that `MEMORY.md` and remove the files the
ledger lists. A second run finds nothing to do. The originals are never changed. Folders that
`projects/` links share are read once. It refuses a key it cannot name (a key over 200
characters) and says to follow the steps below.

1. **Find the key.** Take the root path of the repository's main worktree. Write every character
   that is not an ASCII letter or digit as `-`, and keep the case. `/Users/me/src/my.repo` gives
   `-Users-me-src-my-repo`. Two paths can share a key (`/x/my.repo` and `/x/my-repo`), and Claude
   already shares their memory. Two cases need a look instead of a rule: a path with characters
   outside ASCII, and a key over 200 characters, which Claude cuts and ends with a hash that `alz`
   cannot work out. In both, open `projects/` and pick the folder that matches. If
   `CLAUDE_CODE_PROJECT_DIR_NAME` is set, its value is the key. On Windows the key is UNVERIFIED
   (target-facts §20): it has not been checked there, so look in `projects/` and do not trust the
   rule.

   ```sh
   root=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
   printf '%s\n' "$root" | sed 's/[^A-Za-z0-9]/-/g'
   ```

2. **Look in every account folder.** Check `~/.claude`, each `~/.claude-*`, and the folder in
   `CLAUDE_CONFIG_DIR` if it is set. Each can hold its own `projects/<key>/memory/` for the same
   repository. Do step 4 for each one that exists.

3. **Find the store.** It is the path `alz ls` shows under `memory`, or the one in the Project
   memory line of `AGENTS.md`. Both name it from `~/`. `alz build` never creates it, so create it
   yourself. Here `memory.id` is `my-repo` and the repository has no client layer, so the client
   part is `_`; yours may differ:

   ```sh
   mkdir -p -m 700 ~/.local/share/agent-layerz/memory/_/my-repo
   ```

4. **Copy without overwriting.** On macOS and Linux, `cp -n` skips a file that is already there.
   It may exit with status 1 when it skips one. Ignore that. Then check what it skipped:

   ```sh
   src=~/.claude/projects/-Users-me-src-my-repo/memory
   store=~/.local/share/agent-layerz/memory/_/my-repo
   cp -n "$src"/*.md "$store"/
   for f in "$src"/*.md; do
     cmp -s "$f" "$store/$(basename "$f")" || echo "differs: $f"
   done
   ```

   - A `differs:` line for a note other than `MEMORY.md` is a name clash with different content.
     Copy it under a new name, for example `cp "$src/style.md" "$store/style.from-claude.md"`, and
     add a line for it to the store's `MEMORY.md`.
   - `MEMORY.md` is the index Claude loads. Do not replace the store's. Add the lines it lacks:
     `grep -vxFf "$store/MEMORY.md" "$src/MEMORY.md"` prints them. Append what you want to keep.
   - Keep the originals. Repeat for each account folder, with its own `src`.

   On Windows PowerShell, `Copy-Item` overwrites by default, so never run it alone. For each file,
   run `Test-Path` on the target and call `Copy-Item` only when that is `False`. Handle clashes and
   `MEMORY.md` as above. These Windows steps are UNVERIFIED: how Windows expands `~` in the store
   path has not been checked either (TASK-151.8).

Those are the steps `alz memory migrate` does for you, with a dry run first. The command and the
`memory-migrate` warning need agent-layerz 0.5.0.

### Documentation rules

A repository that sets `docs` in its own `layer.yaml` (a layer's `layer.yaml` cannot) gets its docs
checked by `alz check docs`. `docs.role: repo` keeps only final-state docs: no task board, no lines
that name a task by an id such as `task-12`, no "moved by" or "reviewed by" narration, no changelog
or history sections, no evidence folders, no raw sources (chat exports, PDFs, images, recordings),
and front matter with `created`, `last-reviewed` and `owner` on every doc in a doc folder. A link,
a file over 1 MiB, a file that is not UTF-8 and a path alz cannot read are findings too. A doc may
point to one decision or story by one id (`See decision-12`).

```yaml
docs:
  role: repo                         # required: hub | repo
  folders: [docs]                    # the doc folders; [docs] when absent
  ignore: ["docs/api/generated/**"]  # globs the content rules leave out
  allow:
    - path: docs/domain/order-history.md
      rules: [DOC104]
      reason: the domain has an order history; the heading names it, not the doc's past
```

An `allow` entry keeps the listed rules back for a file or for everything under a folder, and is a
warning when it keeps nothing back. The `hub` role's own rules (the sources folder) are not built
yet, so `alz check docs` passes a hub without reading anything. The rule ids and what each blocks
are in [§9.5 of the spec](docs/LAYERING-SPEC.md). The check arrives with the release after 0.6.0.

### Commit identity

A person who owns the stack can declare who every commit is made as, in the `layer.yaml` of the
first layer (normally the personal one):

```yaml
commit_identity:
  name: Your Name
  email: you@example.com   # prefer a no-reply address in a public layer
```

- A private layer with `kind: client`, outside the repository (normally the hub's `layer/`), may
  declare its own identity, for example a client-issued email. It replaces the first layer's
  identity as a whole. The repo layer, group layers, public layers and a second client layer
  cannot declare one; the build fails and names the layer.
- With a declaration, `AGENTS.md` ends with a `Commits` section: author and committer are that
  identity, agent-made commits end with a `Co-Authored-By:` trailer, and nobody commits under a
  CI or shared identity. Bots that commit on the hosting service are exempt.
- `alz init` and `alz build --adopt` add `user.name` and `user.email` to the repository's own
  `.git/config` when they are missing. They never replace a value that is already there and
  never write `~/.gitconfig`. Plain `alz build` only warns when git would use another identity.
- Reports name where the wrong value comes from (layer, scope, file or variable), never the
  value itself, and print the command that fixes it.
- `alz check` fails on a mismatch. CI runners and people other than the owner run
  `alz check --skip-identity`.

**A repository that several people commit in** declares `commit_identity: each-person` instead
(0.3.0). A named identity belongs to one person: in a teammate's clone it would make their agent
refuse to commit, and `alz init` would write it into their `.git/config`.

- Any layer may declare it, public or private, inside the repository or outside it. It names
  nobody and writes nothing. When any layer declares it, it wins over every named identity, and
  the most specific declaring layer is the one the `Commits` section names. A named identity that
  a layer may not declare is still a build error next to it.
- `AGENTS.md` ends with a `Commits` section that states a rule instead of naming a person: each
  person commits under their own git identity, as that person's git config sets it; agent-made
  commits end with a `Co-Authored-By:` trailer; nobody commits under a CI or shared identity.
- `alz init`, `alz build` (with or without `--adopt`) and `alz check` start no git command for it
  and write no `user.name` or `user.email`. `alz check` passes without `--skip-identity`, which
  stays accepted and changes nothing. To commit under a particular identity there, such as a
  client-issued email, set it in your own git configuration.
- Earlier versions refuse the layer with a schema error. A stack that declares only named
  identities, or none, builds the same bytes as before.

## Status

✅ works today · 🔜 planned · 🙋 help wanted

The latest release is 0.6.0. The version is 0.x: formats can still change between minor
versions. The full design, merge rules and acceptance tests are in
[docs/LAYERING-SPEC.md](docs/LAYERING-SPEC.md).

### Coding agents

| Coding agent | Instructions | Subagents | Skills and commands | Hooks | Permissions | MCP servers | Models | Settings |
| --- | :-: | :-: | :-: | :-: | :-: | :-: | :-: | :-: |
| Claude Code | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| OpenAI Codex CLI | 🔜 | 🔜 | 🔜 | 🔜 | 🔜 | 🔜 | 🔜 | 🔜 |
| Gemini CLI, GitHub Copilot, Cursor, OpenCode, Windsurf, others | 🙋 | 🙋 | 🙋 | 🙋 | 🙋 | 🙋 | 🙋 | 🙋 |

Each coding agent is an adapter: a pure function from the merged layers to that agent's native
files. [CONTRIBUTING.md](CONTRIBUTING.md#write-an-adapter-for-another-coding-agent) explains how
to write one.

### Features

| Area | Feature | Status |
| --- | --- | :-: |
| Layers | Personal, client and repo layers from `github:`, `git:` and `path:` sources, pinned in `layer.lock` | ✅ |
| Merging | Fixed merge rules for every item, most of them algebraic structures whose laws are checked by property tests ([the algebra](docs/algebra.md)) | ✅ |
| Merging | Agent overlays that narrow tools and never widen them | ✅ |
| Safety | Permission floor: a deny rule, a floor mode or a locked hook cannot be loosened down the stack | ✅ |
| Safety | Leak guard and secret scan for public layers | ✅ |
| Build | Deterministic, byte-identical builds; `alz check` for CI; `alz diff` | ✅ |
| Build | Adoption of hand-written `.claude/`, `CLAUDE.md`, `AGENTS.md` and `.mcp.json` (`build --adopt`) | ✅ |
| Build | A `-text` block in `.gitattributes`, so a Windows checkout keeps the generated bytes | ✅ |
| Insight | `alz ls`, `alz explain`, `alz doctor`, `alz lint`; `alz ls --live` asks Claude Code what it loaded | ✅ |
| Identity | Commit identity declared by a layer and checked by `alz check` | ✅ |
| Identity | `commit_identity: each-person` for repositories that several people commit in | ✅ |
| Memory | Project memory that follows the repository, not the Claude account (`memory.id`) | ✅ |
| Memory | `alz memory migrate` copies existing Claude memory into the project store, after a dry run (0.5.0); `alz memory use account` or `project` chooses, per person, whether Claude uses the project store or the account's own memory (0.6.0) | ✅ |
| Memory | Handoff written and restored automatically between sessions | 🔜 |
| Accounts | `alz account which` and `alz account allow` | ✅ |
| Accounts | Starting a tool with the account a repository's layers name | 🔜 |
| Autonomy | Autonomy levels mapped onto each agent's permission modes | 🔜 |
| Install | Release binaries, mise, crates.io and from source | ✅ |
| Install | Homebrew tap | 🔜 |
| Install | `.deb` and `.rpm` packages for Debian, Ubuntu, Fedora and RHEL, x86_64 and arm64, attached to each release (with the next release) | 🔜 |
| Install | Native Windows through Scoop and mise (meanwhile, the Linux binary in WSL2; TASK-175) | 🔜 |

### Limits today

Honest gaps, each tracked on the board:

- **Claude Code only.** The Codex adapter is next; others need an adapter.
- **`alz` runs on macOS and Linux.** Native Windows is not supported yet: the layer that does
  every file and git operation safely (no links followed, writes only inside the repository,
  owner checks on the cache) is built on Unix-only calls, and a Windows version of it is planned
  (decision-46, TASK-175). Until then, run the Linux release binary in WSL2, with the clone inside
  the WSL file system rather than under `/mnt/c`. Teammates on native Windows need
  no `alz` at all, since the output is committed, but they need Git for Windows. Without it
  Claude Code on native Windows runs shell commands through PowerShell, which `bash:` rules do not
  reach, so a stack with a `bash:` deny rule also denies the PowerShell tool. Git for Windows is
  required: without it Claude has no shell, because the PowerShell tool is denied. This is
  documented, not yet tested on Windows. An agent's own `bash` tool is unchanged (TASK-151.11).
- **A private layer must be reachable wherever the full `alz check` runs.** CI needs read access
  to every private layer in the stack. `alz check --lock-only` needs none, but it only compares
  the repository with the lock: whoever can edit a generated file can edit the lock too.
- **A remote source names a whole repository.** A layer in a hub's `layer/` subfolder is stacked
  as `path:` with a `ref:` tag, from a local clone of the hub.
- **Updating pins is manual.** Bump the tag in `layer.yaml` and run `alz build`.
- **Skills are replaced, not extended.** A more specific layer replaces a whole skill; tailoring
  someone else's skill means copying it. Skill overlays are planned.
- **`forbid_patterns` live in the layer they protect,** so in a public layer the patterns are
  public too.

## Install

`alz` is one Rust binary with no runtime, for macOS and Linux.

### mise

[mise](https://mise.jdx.dev) installs the binary from the GitHub release:

```sh
mise use -g github:gautamr/agent-layerz
```

### Homebrew

🔜 The tap already carries a formula; it is marked ready once a release has been installed from it:

```sh
brew install gautamr/tap/alz
```

### Debian, Ubuntu, Fedora and RHEL

🔜 With the next release. Each GitHub release will carry a package for each architecture,
`x86_64` (`amd64`) and `arm64` (`aarch64`), built from the same static binary as the archives. The
package needs no other package and has no install script; it recommends `git`, which `alz` uses to
fetch layers. Download the file for your machine from the
[release](https://github.com/gautamr/agent-layerz/releases), together with `SHA256SUMS`. Verify
it before you install it, because the installer runs as root. Replace `<version>`, for example
`0.7.0`, and use the file you downloaded:

```sh
sha256sum --check --ignore-missing SHA256SUMS
gh attestation verify alz_<version>_amd64.deb --repo gautamr/agent-layerz \
  --signer-workflow gautamr/agent-layerz/.github/workflows/release.yml \
  --source-ref refs/tags/v<version>
```

Then install it from where you saved it:

```sh
sudo apt install ./alz_<version>_amd64.deb            # Debian, Ubuntu; arm64 machines: _arm64.deb
sudo dnf install ./alz-<version>-1.x86_64.rpm         # Fedora, RHEL; arm64 machines: .aarch64.rpm
```

The package puts `alz` at `/usr/bin/alz` and the licence and this README in
`/usr/share/doc/alz/`. To remove it:

```sh
sudo apt remove alz       # Debian, Ubuntu
sudo dnf remove alz       # Fedora, RHEL
```

There is no APT or dnf repository, so `apt upgrade` and `dnf upgrade` never see a new version:
download, verify and install the next package, or use [mise](#mise), which updates with
`mise upgrade`. If you also install `alz` with mise or `mise run install:local`, the copy that comes
first on your `PATH` runs; `command -v alz` shows which one.

### crates.io

Needs Rust 1.100 or newer. Each release is published to crates.io from CI, through trusted
publishing, after its GitHub release:

```sh
cargo install alz --locked
```

### From source

You need [mise](https://mise.jdx.dev), which installs the Rust toolchain this repository pins,
git 2.30 or newer and a POSIX shell.

```sh
git clone https://github.com/gautamr/agent-layerz.git
cd agent-layerz
mise trust                  # the first time: allow mise to use this repository's mise.toml
mise run install:local
alz --version
```

`mise run install:local` builds `alz` from the locked dependencies and installs it as one
regular file at `~/.local/bin/alz`, never a symlink. It prints the version, the git revision and
the SHA-256 of the installed file, and warns when the folder is not on your `PATH`. To install
somewhere else, set `PREFIX` (installs to `$PREFIX/bin`), `BIN_DIR` or `ALZ_NAME`:

```sh
BIN_DIR=~/bin mise run install:local        # installs ~/bin/alz
ALZ_NAME=alz-next mise run install:local    # installs ~/.local/bin/alz-next
```

To update, run `git pull` in the clone and `mise run install:local` again. It replaces the
installed file in place and prints the version it replaced.

### Uninstall

```sh
rm ~/.local/bin/alz                                          # or wherever you installed it
rm -rf "${XDG_CACHE_HOME:-$HOME/.cache}/agent-layerz"        # the layer cache
rm -rf "${XDG_STATE_HOME:-$HOME/.local/state}/agent-layerz"  # accounts accepted with `alz account allow`
```

The files `alz` generated in your repositories are ordinary committed files and stay where they
are.

## Safety

- `alz` writes only inside the repository and its layer cache,
  `${XDG_CACHE_HOME:-~/.cache}/agent-layerz`. The one exception is `alz account allow`, which
  writes `allowed.yaml` in `${XDG_STATE_HOME:-~/.local/state}/agent-layerz`. That file may never
  lie inside a repository, an account folder or a git work tree, and neither may its real path
  when it is a link. Missing parent folders are created with mode 0700.
- It never overwrites a file it did not generate: that is a collision, unless you pass `--adopt`.
- It keeps one block of `-text` lines at the end of `.gitattributes`, for the files it reads and
  writes, so git never converts their line ends: a Windows checkout with `core.autocrlf=true`
  then gives the same bytes, and `alz check` passes. `alz check` fails when the block is missing
  or out of date; list `.gitattributes` in `protected_paths` to opt out.
- A `git:` or `github:` layer is never checked out by git into the cache: `alz` writes it from
  git's stored files, so no git setting of the machine (such as `core.autocrlf`) changes a byte
  of it, and the same commit gives the same `layer.lock` everywhere. A copied script that starts
  with `#!` and holds a carriage return gets the warning `line-ends`.
- The only git config it writes is the missing `user.name` and `user.email` in the repository's
  own `.git/config`, by `init` and `build --adopt`; never a global or system file.
- It never reads credentials or `.env` files, and never stores secret values: MCP servers name
  environment variables, not values.
- Public layers are scanned for secrets and for the `forbid_patterns` they declare, so private
  names do not leak into a public layer.
- Remote layers (`github:` and remote `git:` URLs) are cloned with the local and `file`
  transports blocked, so a repository cannot make them read a folder inside itself. If your
  `url.<base>.insteadOf` rewrites such a URL to a local mirror path, the clone fails; name
  the mirror as a local `git:` path instead.
- No layer may set `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `HOME`, `XDG_CONFIG_HOME`,
  `XDG_STATE_HOME` or `XDG_CACHE_HOME` through any of:
  - its settings;
  - an MCP server's `env_from`;
  - an agent's native MCP servers;
  - a passthrough settings, `.mcp.json`, agent or `.toml` file, under any target.

  The build fails and names the layer, never the value. This covers declarative configuration
  only; hooks and MCP commands run code and are not checked. Passthrough paths must be ASCII.
- Layers can ship hooks, which your agent runs as commands. Use layers you trust, and pin remote
  ones to a tag or commit.

## Contributing

Contributions are welcome, especially adapters for more coding agents.
[CONTRIBUTING.md](CONTRIBUTING.md) covers building from source, the checks, the algebra with a
worked example, how to write an adapter, and how changes are proposed. Use the issue forms for
bugs, feature requests and adapter proposals.

## License

[MIT](LICENSE)
