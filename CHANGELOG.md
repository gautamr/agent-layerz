# Changelog

All notable changes to agent-layerz are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.7.0] - 2027-01-02

A minor release that adds the spec-driven workflow's first commands and the documentation check:
`alz spec lint`, `alz spec archive`, `alz check docs`, the `workflow` and `docs` sections of
`layer.yaml`, and Debian and Fedora packages. `alz-core` and `alz-io` move to 0.6.0 with it;
`alz-adapter` and `alz-target-claude` are unchanged. It is an interim release: `alz spec trace`,
the contract delta check and the workflow hooks come in a later release, so the SPEC2xx and SPEC4xx
rules are not checked yet. A `layer.yaml` that sets `workflow` or `docs` needs this release.

### Added

- `alz check docs` checks a repository whose `layer.yaml` has `docs.role: repo` against the documentation rules DOC101 to DOC108 and DOC901 to DOC904, prints each finding as `error [docs] <path>:<line>: <rule> <message>` in a fixed order, honours `docs.allow` (an entry that keeps no finding back is a warning), never follows a link and writes nothing. It is a separate command for now: plain `alz check` does not run it yet, and the hub role's rules come later (decision-55, TASK-180.3).
- `alz spec archive <id> [--dry-run]` merges one open change of `specs/changes/` into the living `spec.md` and `architecture.md` files, rewrites the relative links of the blocks it moves, lints the store as the merge leaves it and prints the diff before it writes; on any finding, a conflict (SPEC301 to SPEC307) included, it changes nothing. It is the one command that rewrites files inside `specs/` that alz did not generate: under an exclusive lock on `specs/`, refusing a file with a second link or another owner or group, keeping each file's mode and group, and undoing a failed write. A change that modifies or removes a block reads the file at its `Based on` commit through git (at most 64 reads, 300 seconds), so a CI job needs the full history (`fetch-depth: 0`); a shallow or partial clone gives SPEC302. Not available on Windows (exit 69) (spec §9.6, TASK-185.3, decision-60).
- `alz spec lint [--change <id> [--gate <gate>]] [--scenarios]` checks the spec store of a repository (`specs/`: the contexts and their requirement ids, EARS sentences and scenarios, deltas, screen and source intake, links and hidden scenarios) and prints each finding as `<path>:<line>` with its rule id (SPEC1xx and SPEC9xx), the summary on standard output and exit 1 on any error. It reads only the repository, never follows a link, reads at most 1 MiB of a file and 10000 entries, and writes nothing. The error `spec` is new (spec §9.6, TASK-185.2, decision-57).
- A layer's `layer.yaml` accepts a `workflow` section: the eight gates of a change with their agents, checks, owner approval and coverage thresholds, who may read hidden scenarios, and what a code edit under an unapproved change does. `alz lint` validates it and reports the merge across the stack (a looser value needs an entry in `overrides`, a `locked` key can only be tightened); `alz build` writes a Workflow section into `AGENTS.md` and `alz doctor` shows the effective workflow and the layer of each value. A stack that sets it changes the generated `AGENTS.md`, so it needs this release; the `review` key and the hooks come later (decision-58, TASK-185.6).
- The workflow section has a design gate (`design`, "Design ready"), gate 3 of eight between `spec` and `contract`: a layer may configure `gates.design` and lock or override its key paths, its owner approval is required by default, the generated Workflow section lists eight gates and its edits line names the design gate, and `alz spec lint --gate` takes `design`. A stack that sets `workflow` changes the generated `AGENTS.md`, and a layer that sets `gates.design` needs this release (decision-59, TASK-185.14).
- `alz spec lint` also reads each change's `design.md` and each context's `specs/<context>/architecture.md` (element blocks with `ARC-<PREFIX>-<number>` ids and `Addresses:` lines), takes a `Board:` line in the `deltas.md` of a change without `proposal.md` (the fast lane), and reports SPEC136, SPEC170 to SPEC175 and SPEC180 to SPEC185; `--gate design` and later add the design gate's rules (decision-59, TASK-185.15).
- The repository's `layer.yaml` accepts a `docs` section, which `alz lint` validates; the checks it turns on come with `alz check docs`, so nothing is checked yet and a layer's `layer.yaml` still refuses `docs` (decision-55, TASK-180.2).
- Each release now also carries Debian/Ubuntu packages (`alz_<version>_amd64.deb`,
  `alz_<version>_arm64.deb`) and Fedora/RHEL packages (`alz-<version>-1.x86_64.rpm`,
  `alz-<version>-1.aarch64.rpm`). They hold the same static binary as the archives, are listed in
  `SHA256SUMS` and covered by the build attestation, and CI installs each with `apt` or `dnf`
  before publishing. Install with `sudo apt install ./alz_<version>_amd64.deb` or
  `sudo dnf install ./alz-<version>-1.x86_64.rpm`; there is no repository, so they do not update
  themselves (decision-54, TASK-179).

- The rules of `alz spec lint` that check the store itself, by id: SPEC101 and SPEC102 block a store whose `specs/README.md` context table is missing or malformed or that holds an entry outside the layout; SPEC110 to SPEC113 a requirement id that breaks the grammar, is defined twice, is already used by an ADDED block or belongs to another context; SPEC114 to SPEC117 a sentence in none of the EARS shapes, an unmeasurable word, a requirement without a scenario and a scenario that is not well formed; SPEC120 and SPEC121 a clarification marker that is malformed, or still open at the spec gate; SPEC130 to SPEC135 a `deltas.md` outside its grammar, a MODIFIED or REMOVED id the living spec lacks, a missing `Based on:`, `Was:` or `Reason:`, an id twice in one change and a change without its files; SPEC140 to SPEC147 intake files with broken front matter, tables, sources, mappings, statuses or state images, an id no spec defines, and `needs requirement` left at the spec gate; SPEC150 and SPEC151 a relative link that does not resolve or that points into the hidden scenarios; SPEC160 a hidden scenario without its parts (`--scenarios`) (spec §9.6, TASK-185.2, decision-57).
- The design rules of `alz spec lint`: SPEC136 blocks a change without `proposal.md` whose `deltas.md` is not one ADDED or MODIFIED requirement with a `Board:` line naming its parent task; SPEC170 a change not on that fast lane that has no `design.md` at the design gate; SPEC171 a `design.md` outside its grammar; SPEC172 to SPEC175 an `Addresses:` line that names a requirement the change does not touch or that no spec defines, a requirement the design does not address and a removed requirement an element still addresses; SPEC180 to SPEC185 an architecture element outside its grammar, an element id defined twice, already used, of the wrong context, missing from the living architecture or twice in one change (spec §9.6, TASK-185.15, decision-59).
- The rules of `alz spec archive`, which refuses and changes nothing on any of them: SPEC301 a MODIFIED or REMOVED requirement that changed after its `Based on` commit, and SPEC304 the same for an architecture element; SPEC302 a `Based on` commit at which git cannot give the file (a shallow clone included); SPEC303 an archive folder of the same name; SPEC305 a merged file that does not read back as planned; SPEC306 a change that needs more than 64 git reads; SPEC307 a link in a merged block into `specs/changes/` (spec §9.6, TASK-185.3, decision-60).
- The read limits of every spec command: SPEC901 blocks a link, which is never followed; SPEC902 a file larger than 1 MiB; SPEC903 a file that is not valid UTF-8; SPEC904 a store of more than 10000 entries (spec §9.6, TASK-185.2).
- The rules of `alz check docs` for `docs.role: repo`: DOC101 blocks a Backlog.md board in the repository; DOC102 a doc that names a task by a history id; DOC103 a line that narrates a move or a review; DOC104 a changelog or history heading; DOC105 an evidence or audit folder; DOC106 a raw source such as a PDF; DOC107 a doc without front matter; DOC108 front matter that is not closed, lacks a required key or holds an invalid value; DOC901 a link, DOC902 a file larger than 1 MiB, DOC903 a file that is not valid UTF-8 and DOC904 a file or folder that cannot be read. The hub role's rules come later (spec §9.5, TASK-180.3, decision-55).

## [0.6.0] - 2026-12-03

A minor release that lets each person choose where Claude keeps a repository's memory:
`alz memory use account|project`. 0.5.0 was prepared but never published, so this is the first
release to carry 0.5.0's changes too (`alz memory migrate` and the rest of the 0.5.0 section).

### Added

- `alz memory use account|project` prints the line to add to, or the key to remove from, your
  `.claude/settings.local.json` so that Claude's memory for a repository with `memory.id` is your
  account's own folder or the project store, and writes nothing. `alz doctor` and `alz ls` show
  `memory mode: <mode> (<source>)`; in account mode they warn that switching accounts starts from
  that account's notes, `alz build` and `alz doctor` no longer give `memory-migrate`, and doctor
  notes the store's notes the active account lacks. Doctor warns when git tracks a
  `.claude/settings.local.json` that sets a memory key. The error `memory-use` is new (spec §7.14
  "Memory mode", TASK-153.9.5.2, decision-52). `alz ls` now lists `memory (2)` with a `mode` row.

### Changed

- `alz memory migrate` recognises more notes as already in the store, so they are not copied twice: a note
  that differs only by alz's provenance keys, and two copies of one note made from different account
  folders (spec §7.14, decision-52). Notes are still never overwritten or lost.

## [0.5.0] - 2026-12-02

A minor release for repositories that turn on the project memory store: `alz memory migrate`
copies the notes that Claude already kept in each account folder into the store, and `alz build`
and `alz doctor` warn while notes are missing there. It also adds the teammate guide and publishing
to crates.io from CI. `alz-core` and `alz-io` move to 0.4.0 with it; `alz-adapter` and
`alz-target-claude` are unchanged. The layer format and the generated output do not change.

### Added

- `alz memory migrate [--apply <plan>]` copies a developer's existing Claude memory notes from the
  account folders into the project store (spec §7.14 "Migrating existing memory", TASK-153.9.3,
  decision-51), for a person at a terminal outside an agent session (there is no `--yes`). The dry
  run prints the key, each folder it reads and every note it would copy, keep under a suffixed name
  or skip with the reason; `--apply <plan>` applies exactly that plan, and only if it is still the
  plan that was printed. It never overwrites a store file, merges `MEMORY.md`, adds provenance
  (`alz_migrated_from`, `alz_source_sha256`) to each copied note, skips a note with a secret
  finding (exit 1) and backs up the store's `MEMORY.md` and a ledger first. It never changes an
  account folder. Needs `memory.id`; the stack is read from the layer cache. It is the one command
  that reads the contents of an account folder and writes the store outside the repository; the
  spec's invariant and threat model name that exception (§9.1).
- `warning [memory-migrate]` in `alz build` and `alz doctor` (spec §7.14 "Detecting unmigrated
  memory", TASK-153.9.2) when `memory.id` is set and an account folder holds notes for this
  repository that the project store lacks. It compares file names only and opens no file, so it
  runs in an agent session too, and it says to run `alz memory migrate`. `alz check` never looks.
  The key comes from the main worktree's root, or from `CLAUDE_CODE_PROJECT_DIR_NAME` when that is
  set. The new diagnostic code `memory-migrate` is also the error code of `alz memory migrate`.
- A README section, "Already have Claude memory for this repository? Migrate it first" (TASK-153.9.4):
  why a repository that sets `memory.id` starts cold for a developer with earlier notes, the
  command, and the steps by hand, for macOS and Linux and for Windows PowerShell (the Windows steps
  are unverified, TASK-151.8), for teammates who never run `alz`.
- `docs/teammate-guide.md`, linked from the README: how a teammate who never runs `alz` works in a
  repository it built, for people new to Claude Code, Windows first (TASK-151.4). It covers Git for
  Windows, the first session, the generated files, how to ask for a change and troubleshooting.
- The release workflow publishes the crates to crates.io (decision-43, TASK-150). After the GitHub
  release, a `crates` job in the `release` environment gets a short-lived token through crates.io
  trusted publishing, with no stored token, and runs `cargo publish --locked` from the tagged commit
  for each crate whose exact version is not on crates.io yet. A pre-release tag is not published
  there. Running the workflow by hand with a `tag` publishes an existing tag that never reached
  crates.io. The owner's one-time setup is in CONTRIBUTING.md.

### Changed

- The release workflow's pull request run starts only for a change to `release.yml`,
  `scripts/release/` or `crates/alz/Cargo.toml` (every release changes it), and adds a dry run of
  the crates job. A dependency bump no longer builds the four release binaries.
- The supply-chain CI job installs its tools up to three times, clearing mise's download folder
  between attempts, when a download arrives damaged and fails its checksum in `mise.lock`; every
  attempt still verifies the checksum (TASK-163).
- Three timing tests failed now and then on a loaded CI runner: the deadline tests of the process
  runners and one scratch-folder test. They now wait for the process to be gone instead of
  asserting a tight wall-clock bound (TASK-158). Nothing in the released binary changes.

## [0.4.0] - 2026-11-30

A minor release for teams: `alz check --lock-only` for CI without access to private layers, and
a deny of Claude Code's PowerShell tool wherever the stack denies shell commands. `alz-core`,
`alz-io` and `alz-target-claude` move to 0.3.0 with it; `alz-adapter` is unchanged.

### Added

- `alz check --lock-only` (spec §10.4, decision-48, TASK-151.10) compares the repository with
  `layer.lock` alone: the listed files, the files in the managed folders, the `.gitattributes`
  block, the lock's text, its stack and the hash of each in-repository `path:` layer. It reads no
  layer outside the repository, no cache, no git and no network, so CI needs no credential for a
  private layer, and it writes nothing. It is a drift check, not a security check: the lock is
  repository content, so an edited lock with edited files passes. Run the full `alz check` where
  the layers can be read. `commit_generated: false` is an error with it. The lock format and the
  generated output do not change.

### Changed

- The generated `.claude/settings.json` denies Claude Code's PowerShell tool when the stack holds
  a `bash:` deny rule (spec §7.6 **Shell-command rules.**, §8.1 **Shell commands on Windows.**,
  decision-50, TASK-151.7). `permissions.deny` gets one bare `PowerShell` entry after the stack's
  rules, which blocks every PowerShell command; a stack with no `bash:` deny rule is unchanged, and
  no `bash:` rule or hook matcher is written for PowerShell. On native Windows, `Bash` rules do not
  reach the PowerShell tool, so a deny rule such as `bash:git push*` used to leave it open. Where
  Git for Windows is installed, Claude keeps using Bash and the rules apply as before. Without Git
  for Windows, Claude has no shell. Install Git for Windows. A repository with a `bash:` deny rule
  gets a different `settings.json` and `layer.lock` on its next `alz build`; the layer format does
  not change.

## [0.3.0] - 2026-11-30

A minor release: it adds a value and a field to the layer format and a section to the
generated `AGENTS.md`, writes a new key into `.claude/settings.json` for a repository that opts
in, writes a new block into `.gitattributes`, and adds a check that fails until the repository
is built again. The four library crates move to 0.2.0 with it.

### Added

- A project memory store, opt-in with `memory: {id: <id>}` in the repository's `layer.yaml` (spec
  §7.14, decision-47, TASK-153.3). The build writes `autoMemoryDirectory`, written from `~/`, into
  the committed `.claude/settings.json`: `~/.local/share/agent-layerz/memory/<client>/<id>/`, where
  `<client>` is the stack's private `kind: client` layer outside the repository, or `_` when there
  is none, so every Claude account on a machine reaches the same memory. The id follows the account
  name rule and an error never prints it. `AGENTS.md` gains a `Project memory` section of one line
  that names the store and its `handoff/latest.md`; `alz ls` lists the store and `alz doctor` says
  whether its folder exists. A stack with several such client layers fails with the error `memory`;
  a layer that sets `block_reads_outside` together with `memory` gets the warning `claude-memory`.
  A repository without `memory` builds the same bytes as before. A layer that declares `memory`
  fails on 0.2.0 with a schema error.

- `commit_identity: each-person`, the second form of the field, for a repository or a client's
  layer that several people commit in (spec §7.12, decision-44, TASK-151.3). Any layer may declare
  it; it wins over every named identity; and the generated `AGENTS.md` ends with a `Commits`
  section that states a rule (each person commits under their own git identity, an agent's commit
  ends with a `Co-Authored-By:` trailer, nobody commits under a CI or shared identity) instead of
  naming a person and telling every other person's agent not to commit. With it `alz init`,
  `alz build`, `alz build --adopt` and `alz check` start no git command and write no `user.name` or
  `user.email`, so a teammate's clone keeps its own identity. A layer that declares it fails on
  0.2.0 with a schema error on `commit_identity`. A stack that declares only named identities, or
  none, builds the same bytes as before.

### Changed

- `autoMemoryDirectory` is now a generated key: a layer that sets it in `settings.yaml` fails the
  build with `'claude.autoMemoryDirectory' is set through memory.id in the repo manifest`, with or
  without `memory`. Set the folder through `memory.id`, or in your own user settings.
- A checkout on Windows (Git for Windows sets `core.autocrlf=true`) turned every line feed of the
  generated files into CR LF, so `alz check` failed and `alz build` refused to overwrite them.
  `alz build` now keeps a block of `-text` lines at the end of `.gitattributes` for
  `.gitattributes`, `layer.lock`, `layer.yaml`, the folder of each repository layer and every
  generated file, and git converts none of their line ends. The block is in every repository,
  whatever `commit_generated` says. `alz check` fails with `.gitattributes: the agent-layerz block
  is missing or out of date` until you run `alz build` and commit the result, and `alz diff`
  shows the change. To opt out, list `.gitattributes` in `protected_paths`. A layer file that
  would be written to `.gitattributes` is the error `passthrough` (TASK-151.2.1).
- A `git:` or `github:` layer is now written into the layer cache from git's stored files
  instead of a checkout, so `core.autocrlf`, `core.eol`, an attributes file of the machine or
  the layer's own `.gitattributes` can no longer change a byte of it, and the same commit gives
  the same `layer.lock` on every machine. The cache entry is named `git2-<hash>@<commit>`:
  every such layer is fetched once again, and the old `git-` entries are left in place and
  can be deleted. A path in the layer's tree that is not safe is now the error `layer`
  (`the git tree of layer '<source>' lists a path with a backslash, …`), found before
  anything is written (TASK-151.2.2).
- With the `.gitattributes` block git no longer repairs a script that was saved with CR LF line
  ends on Windows, so the build now warns (`line-ends`) about a hook script, a skill file or a
  passthrough file that starts with `#!` and holds a carriage return. The file is still copied
  as it is (TASK-151.2.3).

## [0.2.0] - 2026-11-30

The first release of the Rust `alz`: one static binary for macOS and Linux, with no runtime,
installed from GitHub releases. Every requirement of `docs/LAYERING-SPEC.md` is proven by Rust
tests. Layer checks are stricter than in 0.1.0, so a layer that 0.1.0 accepted can now fail with
an error that names the file; the Changed section lists each difference. The JavaScript package
of 0.1.0 is deprecated.

### Security

Each of these is fixed in this release. Some were present in 0.1.0 and some only in code that
was never released. Everyone on 0.1.0 should move to this release. In each case the untrusted
input is the content of the repository being built, as the spec's threat model says.

- A top-level key of `settings.yaml` that was not a target skipped every settings check, so a
  repository's layer could switch off locked hooks or approve all of the project's MCP servers.
  The top level now takes only target ids (TASK-67).
- Codex keys below the top level of `settings.yaml` could switch off hooks or loosen approval
  and sandbox settings. They are refused at any depth (TASK-75). This release writes no Codex
  configuration.
- One wrongly typed Claude settings value made Claude Code ignore the whole generated
  `.claude/settings.json`, its locked hooks and deny rules included. Every value must now have
  the type recorded for its key (TASK-78, TASK-79).
- A `layer.lock` committed in the repository could make `alz build` overwrite or delete a file
  that alz did not generate. A build now changes only a file that carries alz's mark or whose
  content matches the hash alz recorded (TASK-81).
- A link swapped in at `.git` or `.git/config` could redirect the commit-identity write outside
  the repository. Neither is written through a link (TASK-90).
- The confirmation of `alz account allow` could be answered by input typed before it appeared,
  and needed only standard input to be a terminal. It now needs standard input and standard
  error on the same terminal and discards input typed before the question (TASK-95, TASK-143).
- A `layer.lock` could list a `.env` file, which `alz build` then opened to hash it. A lock that
  lists an env file is now an error, and no env file is opened (TASK-142, TASK-144).

### Changed

- `alz` is one Rust binary with no runtime, installed as the README's Install section says. The
  JavaScript package of 0.1.0 is deprecated.
- The Rust `alz` checks layer files more strictly than 0.1.0, as
  `docs/LAYERING-SPEC.md` §5.2, §7.2, §7.7, §7.8, §7.9, §9.2 and §10.1 say (TASK-55.5). A layer
  that 0.1.0 accepts can fail when the repository moves to the Rust `alz`:
  - The top level of `settings.yaml` takes only `claude` and `codex`. Any other key is an error
    and the file's settings are not merged.
  - Keys of `mcp.yaml` and entries of `mcp.enable` must be server ids: an ASCII letter or digit,
    then up to 63 letters, digits, `_` or `-`. Each alias in `models.yaml` maps only `claude`
    and `codex`.
  - An agent overlay narrows a tool only when the base covers it segment by segment
    (`docs/**` covers `docs/adr/**`, while `docs*` covers only `docs*`), and a narrowed `bash` scope
    may not add a shell operator such as `;`, `&&`, `|` or `$(`.
  - `forbid_patterns` use the `regex-lite` syntax. `\d`, `\w` and `\b` are ASCII only, and
    look-around, backreferences and `\p{…}` are refused. Each layer has at most 64 entries of
    at most 512 characters each.
  - Array items in `settings.yaml` are de-duplicated by value, so two mappings that differ only
    in key order become one.
  - Markdown frontmatter closes only at a line that is exactly `---`, and a Markdown file
    without frontmatter must be valid UTF-8.
  - A folder in `targets/` must be named after a known target (`claude`, `codex`).
  - Codex keys that duplicate a first-class item are refused at any depth. That covers `hooks`
    and `codex_hooks` in any `features` table. `profile` (removed by Codex 0.169.0) and
    `profiles` as a whole are refused too, because a project's Codex config ignores them.
  - An agent overlay may only make an agent stricter. Its `permission_mode` may not be looser
    than that of the agent it refines or than the permissions floor, and it may not take an
    entry out of `claude.disallowedTools`.
  - A tool path scope that starts with `~` or `/`, holds a backslash or starts with a drive
    letter is covered only by an equal scope.
  - Security-relevant native settings (`docs/LAYERING-SPEC.md` §7.9) may only get stricter down
    the stack: sandbox switches, allow lists that may gain no entries, and deny lists that only
    grow. Reserved keys are refused in `settings.yaml`: plugin and marketplace sources, keys that
    run a command (such as `awsAuthRefresh` and `otelHeadersHelper`) or route traffic, keys meant
    for user or managed settings (including Codex `windows`), and `mcpServers`, which Claude Code
    does not document as a settings key. Codex `tools.web_search` is a boolean or a table, so it
    is no longer an ordered mode; its `allowed_domains` may not gain entries.
  - An agent's native fields may not hold `claude.mcpServers`, `codex.mcp_servers` or `hooks`.
  - Under `claude:`, `settings.yaml` accepts only the keys that `docs/target-facts.md` §14 records
    with a type, and each value must have that type. An unknown key at any depth, a key meant for
    a user or managed scope, and a value of the wrong type are errors that name the file and the
    key path and print no value (TASK-79). An agent's `claude:` fields get the same check for the
    subagent frontmatter keys: `disallowedTools`, `maxTurns`, `autoCompactWindow`, `background`,
    `omitClaudeMd`, `effort`, `color`, `initialPrompt` and `experimental.cacheTtl`.
  - `permissions.yaml` has the floor fields `disable_bypass_mode`, `block_reads_outside` and
    `block_writes_outside`. Once a layer sets one to `true`, a more specific layer cannot set it
    back to `false`.
  - The leak guard decodes UTF-16 files (with a byte order mark) and removes NULs before it
    checks. `^` and `$` in `forbid_patterns` match at every line, and the secret scan reads the
    whole `layer.yaml`.

  These are breaking changes for some layers. The cutover to the Rust `alz` is a minor version
  bump (0.x).

- The Rust `alz` resolves layer sources more strictly than 0.1.0, as
  `docs/LAYERING-SPEC.md` §6 ("The layer cache", "Layers in or around an account folder", "Git
  subprocesses") and §9.1 say (TASK-52, TASK-53, TASK-63, TASK-70). What changes when a
  repository moves to the Rust `alz`:
  - Git runs without a terminal, so `ssh` cannot ask for a key's passphrase or confirm a new
    host key. Add the key to an `ssh` agent and the host to `known_hosts` first. A graphical
    askpass program still works.
  - Git 2.30 or later is required.
  - A clone that runs longer than 10 minutes fails, and so does any other git call that runs
    longer than 2 minutes.
  - For its cache and clone calls, alz run from a git hook ignores `GIT_DIR`, `GIT_INDEX_FILE`
    and the other variables that point git at a repository, and the `-c` options of the git
    that started the hook.
  - An empty or relative `XDG_CACHE_HOME` is ignored, and an absolute one that puts the cache
    inside the repository is refused. Missing cache folders are created with mode `0700`.
  - A layer folder or cache folder that is the home folder or above it, lies inside an account
    folder or holds one is refused.

  The layer format, the lock format and the generated files do not change.
- The Rust `alz` writes generated files and adopts native files more carefully than
  0.1.0, as `docs/LAYERING-SPEC.md` §4.3, §4.5, §5.3, §7.11, §8 and §10.3 say
  (TASK-55.6). What changes when a repository moves to the Rust `alz`:
  - A file counts as generated only when it carries the generated mark, or when `layer.lock` lists
    it and its bytes still match the hash recorded there. alz never overwrites or deletes anything
    else. A generated file without a header that was edited by hand, such as
    `.claude/settings.json`, is a collision at the next build; `alz build --adopt` takes it into
    the repo layer.
  - alz never writes through a link. A generated path that is a link, or lies under one, is a
    collision.
  - Paths are compared ignoring ASCII case, accents included (`É` and `é` match), as on macOS
    and Windows. A passthrough file such as
    `targets/claude/.claude/Settings.json` collides with the generated `.claude/settings.json`,
    and `protected_paths` match in any case.
  - A layer file or folder name with a control or format character is refused, and so is a
    source of a generated header (a layer version, ref or path) that holds such a character or
    `-->`. In `protected_paths`, `?` matches one character, also one above U+FFFF.
  - `alz build --adopt` refuses text the layer reader would refuse before it writes anything. It
    reads JSON numbers exactly, and it changes `layer.yaml` only where it adds entries, keeping
    every other byte.
  - `alz diff` prints its own unified diff.
  - The messages of `build`, `check`, `ls`, `explain`, `doctor` and `init` follow §10.3.

  Generated files stay byte-identical to 0.1.0's for the same layers, except for
  the changes listed in this section. These are breaking changes for some repositories, part of the
  minor version bump at the cutover.
- The Rust `alz` sets and checks the commit identity and has `alz account which`, `alz account
  allow` and `alz account allow --remove`, as `docs/LAYERING-SPEC.md` §7.13, §9.4, §10.1 and
  §10.3 say (TASK-55.7). No generated file changes. Where it differs from 0.1.0:
  - `allowed.yaml` is written so that it reads back for every repository root, also one whose
    path holds a C1 control character, U+2028 or U+2029.
  - The git calls of the identity step ignore every variable that points git at another
    repository (`GIT_OBJECT_DIRECTORY`, `GIT_NAMESPACE`, `GIT_CEILING_DIRECTORIES` and the
    others §9.4 lists), not only five of them. alz checks `.git` and `.git/config` right before
    and right after git writes the identity there, and fails with an error when it finds a link
    there afterwards.
  - Account resolution never reads a name inside an account folder through a link planted in
    the repository. With `HOME` unset it uses the home folder of the real user id, and when the
    user database has none it fails closed instead of crashing.
  - Ctrl-C at the `alz account allow` prompt answers no: `not confirmed; nothing changed`, exit 1.
  - `alz doctor` does not list the blocked folders as accounts and warns when one exists. It no
    longer reads `ALZ_ACCOUNT_DIRS`.

  These are part of the minor version bump at the cutover.
- The Rust `alz` sorts names, paths and keys by Unicode code point everywhere, as
  `docs/LAYERING-SPEC.md` (§6, name order) says (TASK-64). 0.1.0 sorts by UTF-16
  unit, which puts a character above U+FFFF, such as most emoji, before one in U+E000–U+FFFF:
  private use, compatibility ideographs, presentation forms, variation selectors, half-width and
  full-width forms, and U+FFFD. Its JSON output also writes array-index keys (whole numbers
  without leading zeros below 2^32 − 1, such as `9` and `10`) before all other keys and in
  numeric order. What changes when a repository moves to the Rust `alz`:
  - A layer with two file paths whose first difference is such a pair gets a new content hash.
    If alz then reports that a cached layer changed, delete the cache directory it names and run
    `alz build`. For a `path:` layer, run `alz build`.
  - Generated files can change order: `AGENTS.md` blocks from instruction files with such
    names, and keys in `.claude/settings.json`, `.mcp.json` and `layer.lock` that contain such
    characters or are array-index keys (`10` now sorts before `9`). `alz check` reports this
    until you run `alz build`.
  - `alz account allow` writes entries of `allowed.yaml` whose roots differ this way in the new
    order the next time it runs.
  - A name or key that holds a lone surrogate is an error.

  The lock format does not change.
- More differences from 0.1.0, as `docs/LAYERING-SPEC.md` states them (TASK-55.9.4):
  - In layer YAML, tags such as `!foo` and `!!binary` are the error `yaml-tag`, and a second
    document in one file is an error.
  - A field that expects text and holds a number is an error that suggests quoting it:
    `version: 1.10` and `ref: 1.10` are the number 1.1, so write `version: "1.10"` and
    `ref: "1.10"`. A `ref` that is a list or a mapping is an error too, and a wrong `account`
    field is a schema error of `layer.yaml`.
  - A number in a typed Claude settings key or agent field must be finite and inside the range
    Claude Code documents.
  - A passthrough file's nested `env` mappings are checked down to 128 levels, so a file nested
    deeper than 32 levels is no longer refused for its depth.
  - `alz ls` lists skills and commands in name order. `alz explain` with a name the merged result
    does not have prints `error [explain] …`.
  - `alz build --adopt` does not adopt an agent whose frontmatter holds `hooks`, and it moves the
    scripts of `.claude/hooks/` to `.layer/hooks/scripts/`; the adopted hooks run them with
    `run: scripts/<path>`.
  - A refused `layer.lock`, cache entry or pinned tree gets the messages of §5.3 and §6.
  - Generated YAML quotes text that alz reads back as an integer, such as `0b1`, `-0x1` and
    `+0o7`, and text that starts with U+FEFF or is made only of spaces and line feeds and holds
    both. It writes U+007F to U+009F, U+2028 and U+2029 as escapes, and a space between two line
    feeds of long double-quoted text as one escaped space. Generated agents, rules and skills and
    adopted layer files change only where such text occurs.
  - When `alz init`, `alz build` or `alz check` may not write the git identity, the steps to run by
    hand are on the warning's line, separated by `;`, and a `.git/config` that is a link gets the
    reason `.git/config is not a regular file`.

  The lock format does not change. These are part of the minor version bump at the cutover.

[Unreleased]: https://github.com/gautamr/agent-layerz/compare/v0.7.0...HEAD
[0.7.0]: https://github.com/gautamr/agent-layerz/releases/tag/v0.7.0
[0.6.0]: https://github.com/gautamr/agent-layerz/releases/tag/v0.6.0
[0.5.0]: https://github.com/gautamr/agent-layerz/tree/17b653689d898cc9b01c668f61f11b790ed460e1
[0.4.0]: https://github.com/gautamr/agent-layerz/releases/tag/v0.4.0
[0.3.0]: https://github.com/gautamr/agent-layerz/releases/tag/v0.3.0
[0.2.0]: https://github.com/gautamr/agent-layerz/releases/tag/v0.2.0
