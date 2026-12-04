---
id: decision-53
title: >-
  Windows walk on safe std with held handles; folders trusted by location
  (TASK-175.4)
date: '2026-12-04T15:17:00Z'
status: accepted
---
## Context

decision-46 phase 2 asked a spike to settle two things. First, whether an alz-owned
walk on safe std can stand in for the openat walk on Windows. Second, for the cache-root owner
check, the git process tree and the `alz account allow` prompt, whether to use a vetted crate or a
spec rule. Runs 47360594632 and 47362128021 on `windows-2025` (PR #109) showed, with safe std only:

- held handles pin names (1a to 1c);
- reparse points are refused per component (2a, 2b);
- `rename` and `create_new` behave as listed (3, 4);
- an EMPTY held directory can be turned into a junction by any process with `FILE_WRITE_ATTRIBUTES`
  on it. Path-based writes then follow the junction (1d). Share modes cannot stop this, and stable
  std has no file identity to check where a write landed (S1).

The gap closes with a relative open (1k), which only FFI or a crate provides. No maintained crate
offers a handle-based owner and DACL check through a safe API (8). On the runner, an elevated
user's folders are owned by `BUILTIN\Administrators`, not by the user (7b). For git:

- without `GCM_INTERACTIVE=never`, git hangs in Git Credential Manager (6b, 6e);
- `Child::kill` leaves git's children running and holding its pipes (6c, 6f);
- `taskkill /T` ends them (6d).

The facts, the probe and the run logs are in docs/windows-spike.md and draft PR #109 (not merged).

## Decision

1. **Walk.** alz-io's Windows seam uses safe std:
   - Every component is opened by its `\\?\` path with
     `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT` and `share_mode(FILE_SHARE_READ)`.
   - Each is checked on its handle: any reparse attribute is a link and is refused, and the type
     must match.
   - Every handle of the chain is held while alz works below it.
   - After the first entry is created in a held directory, and after each write or rename below
     one, alz re-checks the held handles. It fails closed if one became a reparse point, and it
     stops before any rename that would follow.
   - A directory alz holds is removed only after its handle is dropped.
2. **Threat model, stated in the spec.**
   - On Windows the walk refuses every link present in the tree and pins every name it holds.
   - It does not fully stop a process that runs at the same time and has write access to a folder
     alz has just created. Such a process can turn that empty folder into a junction before alz
     creates the folder's first entry. alz detects a swap that is still in place, but not one that
     was set and removed again in between.
   - The process that can do this already has write access to the repository's folders, usually
     as the same user. The case that matters is a sandboxed agent whose writes are confined to the
     repository.
   - Closing the gap needs a relative open. That is FFI, so it needs a crate: cap-primitives for
     Windows only, as decision-46's fallback, or a smaller one. 1k shows the NT relative open
     refuses a swapped root.
   - That crate is the owner's choice (see the question below). Without it, the spec states the
     residual.
3. **Names.** The phase-1 rule stands and is confirmed. It refuses, on every platform:
   - `:` (streams, and `Path::join` treats `b:c` as a drive path);
   - a trailing dot or space;
   - the device names with any extension. Build 26100 makes most device names ordinary files, but
     `NUL` is still the device and older builds differ.

   8.3 aliases (`LONGFI~1.TXT`) cannot be caught by a name rule. alz compares only names it
   produced, and on Windows it never trusts a name for identity.
4. **Owner check: a spec rule, no crate.**
   - On Windows the cache root is `%LOCALAPPDATA%\agent-layerz\cache` and the state directory is
     `%LOCALAPPDATA%\agent-layerz\state`.
   - `LOCALAPPDATA` must be set, absolute and free of reparse points along the walk.
   - `HOME` and the `XDG_*` variables are not read on Windows, because Git Bash sets `HOME` and pwsh
     does not (7).
   - alz trusts these folders by location. Their ACL grants SYSTEM, Administrators and the user
     only, and new folders inherit it (7b). The owner and mode checks are skipped on Windows only.
     An owner-equals-user check would wrongly fail in elevated sessions anyway (7b).
   - `allowed.yaml` and `accounts.yaml` stay ignored on Windows ("the owner of the file cannot be
     checked on this platform"), as the spec already says.
   - A later decision may adopt a crate if one appears that is maintained, handle based and safe.
     windows-permissions is the closest, but it was last released in 2021, is built on winapi and
     brings a duplicate bitflags.
5. **Git process tree.** On Windows the git runner:
   - sets `CREATE_NO_WINDOW`, stdin null, and an explicit environment with `GCM_INTERACTIVE=never`
     (the one that stops the hang, 6e) and `GIT_TERMINAL_PROMPT=0`;
   - on timeout, runs `%SystemRoot%\System32\taskkill.exe /T /F /PID <git>` by absolute path, then
     `Child::kill`;
   - reads git's pipes in threads, and stops waiting for EOF after a short grace, because orphaned
     descendants hold them (6f).

   taskkill finds descendants through parent links only, so a descendant whose parent already
   exited can survive. The time limit and the grace period bound alz's wait, not the orphan's life.
   A Job Object would be complete, but it needs FFI.
6. **`alz account allow` refuses on Windows** with its own exit code and message. The prompt's
   type-ahead discard and its Ctrl-C handling need the console API, and the file it writes is
   ignored on Windows anyway.

**Owner answers, 2026-12-04.**
- The empty-folder junction gap (point 2): accepted for phase 2, as recommended. The spec states the residual. Closing it with a vetted relative-open crate (cap-primitives for Windows only, or a smaller one) is a follow-up task that needs its own dependency decision.
- The owner check: trust by location, as in point 4. `alz account allow` is refused on Windows (point 6).

## Consequences

- User-facing changes, in the spec and CHANGELOG, under the version bump phase 2 already carries:
  - the Windows locations;
  - the trust-by-location rule;
  - the stated threat model;
  - `alz account allow` refused on Windows.
- No new dependency and no unsafe code in alz, unless the owner takes the relative-open crate.
- The implementer needs:
  - the re-check after the first entry and after each write;
  - one test per held-handle law: rename blocked, ancestor blocked, reparse refused, swap detected;
  - a pipe-reading git runner;
  - portable tests.
- Risks:
  - the residual race in point 2;
  - a user whose `%LOCALAPPDATA%` ACL was widened by hand is trusted anyway;
  - a repository in OneDrive (U4) may be refused as a link.

