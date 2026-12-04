# Windows spike: file-system and process facts (TASK-175.4)

A time-boxed spike for decision-46 phase 2. The probe in `spikes/windows-fs/` ran on a real
GitHub `windows-2025` runner through `.github/workflows/spike-windows-fs.yml` (draft pull request
#109, never merged). Each line of its output is `FACT <id> | <what> | <result>`.

- **Run 47360594632** (job 145136731633), commit c811106, 2026-12-04.
- Runner: Windows Server 2025, `Microsoft Windows [Version 10.0.26100.33828]`, user `runneradmin`,
  High mandatory level (elevated), Developer Mode on (`AllowDevelopmentWithoutDevLicense = 1`),
  `SeCreateSymbolicLinkPrivilege` present but disabled, 8.3 names enabled on `C:`.
- Git for Windows 2.56.1.windows.1; `credential.helper = manager` in the system gitconfig; Git
  Credential Manager 2.9.1.
- Rust 1.100.0 (the workspace pin), installed with rustup on the runner.
- The probe uses safe std for everything alz would do. Only its attacker (a separate process) calls
  `windows-sys` 0.61.2, once: `DeviceIoControl(FSCTL_SET_REPARSE_POINT)` to turn an existing
  directory into a junction, which safe std cannot do.

Levels: **VERIFIED** (seen on the runner, run id given), **SOURCE** (read in the source at the named
version), **UNVERIFIED** (not shown; do not build on it).

## Facts

| # | Fact | Result | Level |
| --- | --- | --- | --- |
| 1a | A directory held with `FILE_FLAG_BACKUP_SEMANTICS \| FILE_FLAG_OPEN_REPARSE_POINT` and no `FILE_SHARE_DELETE` cannot be renamed or removed by another process | `rename`, `remove_dir`, `remove_dir_all` fail with raw 32 (sharing violation, `ErrorKind::Uncategorized`), for share modes R\|W, R and none | VERIFIED 47360594632 |
| 1b | Its ancestors cannot be renamed either | renaming the parent or grandparent fails with raw 5 (`PermissionDenied`), even when only the leaf is held with every share flag, and even when only a file below is held | VERIFIED 47360594632 |
| 1c | `mklink /J` cannot reuse a held name | "Cannot create a file when that file already exists" | VERIFIED 47360594632 |
| 1d | **A held EMPTY directory can be turned into a junction in place** by another process that opens it with `FILE_WRITE_ATTRIBUTES` | succeeds under every share mode, none included; path-based writes below it then land in the junction's target | VERIFIED 47360594632 |
| 1e | The same with `FILE_WRITE_DATA` or `GENERIC_WRITE` | blocked (raw 32) when the holder's share mode lacks `FILE_SHARE_WRITE`; succeeds with R\|W | VERIFIED 47360594632 |
| 1f | A non-empty directory cannot get a junction | raw 145 (`DirectoryNotEmpty`) | VERIFIED 47360594632 (share none case only; see the notes) |
| 1g | The swap is visible on the held handle | `File::metadata` on the held handle afterwards shows `attrs=0x410` (reparse) | VERIFIED 47360594632 |
| 1h | What the holder can still do by path below a directory it holds with `FILE_SHARE_READ` only | write, rename, `create_new`, remove file, create and remove a subfolder, `read_dir`: all OK. With share none, rename and `read_dir` fail (raw 32) | VERIFIED 47360594632 |
| 1i | The holder cannot remove a directory it holds itself by path | raw 32; drop the handle first | VERIFIED 47360594632 |
| 1j | Another process can still create files inside a held directory, and `remove_dir_all` from another process empties a held directory before failing on the directory itself | OK; see the notes | VERIFIED 47360594632 |
| 2a | Opening a junction, a directory symlink, a file symlink (dangling ones too) with `OPEN_REPARSE_POINT` gives a handle whose `file_attributes()` has `FILE_ATTRIBUTE_REPARSE_POINT` (0x400) | junction and dir symlink `0x410`, file symlink `0x420`; `file_type().is_symlink()` is true for all, junctions included; without the flag the target is opened | VERIFIED 47360594632 |
| 2b | `OPEN_REPARSE_POINT` applies to the last component only | opening `J\t.txt` through junction `J` succeeds and returns the target's file: each component must be opened on its own | VERIFIED 47360594632 |
| 2c | Junctions need no privilege; symlinks | `mklink /J` works; `symlink_dir` and `symlink_file` work on the runner, which is elevated with Developer Mode on. A standard user without Developer Mode was not tested | VERIFIED 47360594632 / UNVERIFIED for standard users |
| 2d | `DirEntry::file_type()` from `read_dir` | `is_symlink() = true`, `is_dir() = false` for junctions and symlinks | VERIFIED 47360594632 |
| 3a | `std::fs::rename` over an existing file nobody holds | replaces it | VERIFIED 47360594632 |
| 3b | ... while another process holds the target without `FILE_SHARE_DELETE` (R\|W or R) | `PermissionDenied`, raw 5; target unchanged | VERIFIED 47360594632 |
| 3c | ... while another process holds the target with `FILE_SHARE_DELETE` | OK, the target is replaced even while held | VERIFIED 47360594632 |
| 3d | ... while another process holds the source without `FILE_SHARE_DELETE` | raw 32 (`Uncategorized`); with it, OK | VERIFIED 47360594632 |
| 3e | Over a read-only file; a file over an empty directory | both raw 5 | VERIFIED 47360594632 |
| 3f | A directory over an empty directory; over a non-empty one | OK; raw 145 | VERIFIED 47360594632 |
| 4 | `create_new` on an existing name | file: `AlreadyExists` raw 80; directory, junction, dangling junction: `PermissionDenied` raw 5; dangling file symlink: `AlreadyExists` raw 80. No link target is created | VERIFIED 47360594632 |
| 5a | `std::fs::canonicalize` returns `\\?\` paths, long names | `\\?\C:\Users\runneradmin\AppData\Local\Temp` for `TEMP = C:\Users\RUNNER~1\...` | VERIFIED 47360594632 |
| 5b | Trailing dot or space | plain path: dropped (`trail.` and `trail ` both write `trail`, `dots..` writes `dots`); `\\?\` path: kept literally, and that file cannot be opened through a plain path (NotFound) but can be removed through `\\?\` | VERIFIED 47360594632 |
| 5c | Device names | plain path inside a folder: `NUL` is still the device (no file made); `CON`, `PRN`, `AUX.json`, `COM1`, `COM1.txt`, `LPT1.log`, `COM¹.txt`, `CONIN$`, `CONOUT$.txt`, `con.txt`, `nul.txt` became regular files on build 26100. `\\?\`: all regular files | VERIFIED 47360594632 (build 26100 only) |
| 5d | `:` in a name | `a.txt:stream` writes an alternate data stream in both forms (`a.txt` stays 0 bytes); `c.txt::$DATA` writes `c.txt` itself. `Path::join("b:c")` replaces the whole base path (drive-relative `b:c`) | VERIFIED 47360594632 |
| 5e | 8.3 short names, case, long paths | `LONGFI~1.TXT` opens `LongFileName12345.txt` (plain and `\\?\`); `CASE.TXT` opens `Case.txt`; a 318-character plain path works | VERIFIED 47360594632 |
| 5f | `Path::is_absolute` | `C:\x`, `\\?\C:\x`, `\\server\share\x`: true; `/x`, `\x`: false with `has_root`; `C:x`: false | VERIFIED 47360594632 |
| 6a | `git ls-remote` of a missing private https repository with `CREATE_NO_WINDOW`, `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never`, stdin null | exits 128 after 1.8 s: GCM runs and says "Cannot prompt because user interactivity has been disabled", then git "terminal prompts disabled". The same with `env_clear` plus a short allow-list: 0.6 s | VERIFIED 47360594632 |
| 6b | The same without the two variables | **hangs**: killed by the probe after 45 s | VERIFIED 47360594632 |
| 6c | `Child::kill` ends only the direct child | the grandchild keeps running, and it holds the inherited stdout pipe, so reading the child's output to EOF blocks until the grandchild ends | VERIFIED 47360594632 |
| 6d | `taskkill /T /F /PID <child>` | ends child and grandchild; the pipe reaches EOF | VERIFIED 47360594632 |
| 7 | Environment seen by a Rust program | pwsh and cmd: `HOME` unset; Git Bash: `HOME=C:\Users\runneradmin` (Windows form). All shells: `USERPROFILE`, `LOCALAPPDATA`, `APPDATA` set; `XDG_CACHE_HOME`, `XDG_STATE_HOME` (and the other XDG variables) unset; `std::env::home_dir()` = `USERPROFILE`; `TEMP` uses the 8.3 short name | VERIFIED 47360594632 |
| 8 | A safe-Rust crate that reads a file's owner SID and DACL and the current user's SID | candidates below; none is a clear fit | SOURCE (crates.io data, crate source, cargo-deny 0.22.0) |
| S1 | Stable std has no file identity on Windows | `MetadataExt::volume_serial_number`, `file_index`, `number_of_links` are `#[unstable(feature = "windows_by_handle", issue = "63010")]` in 1.100.0 | SOURCE |
| S2 | What `std::fs::rename` does | `MoveFileExW(MOVEFILE_REPLACE_EXISTING)`; on `ERROR_ACCESS_DENIED` it retries with `FileRenameInfoEx` and `FILE_RENAME_FLAG_POSIX_SEMANTICS \| REPLACE_IF_EXISTS` (not `IGNORE_READONLY_ATTRIBUTE`) | SOURCE (library/std/src/sys/fs/windows.rs, 1.100.0) |
| S3 | `create_new` never follows a link | std adds `FILE_FLAG_OPEN_REPARSE_POINT` whenever `create_new` is set | SOURCE (same file) |
| U1 | Whether a relative open (`NtCreateFile` with `RootDirectory`, what cap-primitives does) below a held directory that was turned into a junction follows the junction | not run | UNVERIFIED |
| U2 | The default ACL of `%LOCALAPPDATA%` and of new folders under it on a standard install | not run | UNVERIFIED |
| U3 | Which of the two variables alone stops the hang in 6b, and which processes survive `Child::kill` of a hung git | not run | UNVERIFIED |
| U4 | OneDrive Files On-Demand placeholders, symlinks for a standard user, device names on Windows 10 | no such environment | UNVERIFIED |

### Notes on fact 1

- The probe held seven sibling directories with the share mode under test, then ran each attack
  in a separate process. Rename and delete fail with a sharing violation (32) on the held directory
  and with access denied (5) on any ancestor. Holding only the deepest handle already pins every
  ancestor's name; holding every handle of the chain still matters for the type and reparse checks.
- The in-place junction (1d) needs only `FILE_WRITE_ATTRIBUTES`, which share modes do not cover.
  Any process with that right on the directory can do it: the same user, an administrator, or a
  sandboxed process that may write in the repository. Setting the junction needs no right on the
  target. alz's own handle then reports the reparse attribute, so a re-check after each write
  detects the swap, but only after the write has landed in the target.
- 1f: in the R\|W and R runs, the "non-empty" directory had already been emptied by the earlier
  `remove_dir_all` attack (1j: it deletes the unheld files inside, then fails on the held
  directory), so the junction was set on an empty directory. Only the share-none run, where the
  attacker could not list the directory, tested a non-empty one. A rerun with separate directories
  was planned (see "Still open").
- `FILE_SHARE_READ` alone is the share mode to use: it blocks rename, delete and write-data opens
  by others and keeps every path operation of the holder working (1h).

### Fact 8: crates for the owner and DACL check

| Crate | Version (date) | Licence | What it offers | Unsafe | Graph (cargo-deny 0.22.0, alone) | Fit |
| --- | --- | --- | --- | --- | --- | --- |
| gix-sec | 0.16.1 (2026-10-24; 0.17.0 of 2026-11-22 is under two weeks old) | MIT OR Apache-2.0 | `identity::is_path_owned_by_current_user(&Path) -> io::Result<bool>`: owner only, by path (`GetNamedSecurityInfoW`, follows links). Treats the user's home folder as owned, and an Administrators-owned file as owned when the user is an administrator (linked token included). No DACL | 12 sites, `#[expect(unsafe_code)]`, windows-sys 0.61 | passes; adds gix-path, gix-error, gix-trace, gix-validate, winreg on Windows (bstr, memchr, libc, windows-sys 0.61.2 already in the workspace graph) | Partial: git's `safe.directory` rule, not alz's "owner and no group or world write"; path-based |
| windows-permissions | 0.2.4 (2021-06-29) | MIT | Safe wrappers: `wrappers::GetSecurityInfo<H: AsRawHandle>` (by handle), `SecurityDescriptor::owner()` and `dacl()`, `Acl::get_ace`, `Ace::sid`/`mask`/`ace_type`, `utilities::current_process_sid()`, `EqualSid` | 85 sites, confined to `wrappers` by its own rule | passes alone; brings winapi 0.3.9 and **bitflags 1.3.2, a duplicate of the workspace's bitflags 2.13.2**, which `multiple-versions = "deny"` refuses without a `skip` | Best API fit (handle-based, owner and DACL), but unmaintained for five years on winapi |
| windows-acl | 0.3.0 (2021-01-11) | MIT | `ACL::from_file_handle(handle: HANDLE, ..)`, `get(&self, sid: PSID, ..)`: raw pointers in safe functions, DWORD errors | 73 sites | passes alone; winapi, widestring 0.4, field-offset, libc | No: the safe API takes raw pointers |
| fs-mistrust | 0.16.1 | MIT OR Apache-2.0 | README: "On Windows, we accept all file permissions and owners" | | | No check on Windows |
| clack-private-fs | 1.0.0 (2026-09-17, one release) | MIT | Owner-only create and checks by handle for one application | 31 sites | not run | A reference design, not a dependency |

## Proposed decision (for the coordinator to file; status proposed)

**Title:** On Windows alz walks with safe std and held handles, trusts its folders under
%LOCALAPPDATA% by rule, ends git with taskkill /T, and refuses `alz account allow` (TASK-175.4)

**Context.** decision-46 phase 2 asked a spike to show whether an alz-owned walk on safe std can
stand in for the openat walk on Windows, and to choose, for the cache-root owner check, the git
process tree and the `alz account allow` prompt, a vetted crate or a spec rule. Run 47360594632 on
`windows-2025` (PR #109) showed, with safe std only:

- held handles pin names (1a to 1c);
- reparse points are refused per component (2a, 2b);
- `rename` and `create_new` behave as listed (3, 4);
- but an empty held directory can be turned into a junction by any process with
  `FILE_WRITE_ATTRIBUTES` on it, and path-based writes then follow it (1d). Share modes cannot stop
  this, and stable std has no file identity to check where a write landed (S1).

No maintained crate offers a handle-based owner and DACL check through a safe API (8).
`Child::kill` leaves git's children running and holding its pipes; `taskkill /T` ends them (6c, 6d).
Without `GCM_INTERACTIVE=never` and `GIT_TERMINAL_PROMPT=0`, git hangs (6b).

**Decision.**
1. **Walk.** alz-io's Windows seam stays on safe std. Every component is opened by its `\\?\` path
   with `FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT` and `share_mode(FILE_SHARE_READ)`.
   Each is checked on its handle (any reparse attribute is a link and is refused; the type must
   match). Every handle of the chain is held while alz works below it. After each write or rename
   below a held directory, alz re-checks the held handles and fails closed if one became a reparse
   point. A directory alz holds is removed only after its handle is dropped.
2. **Threat model, stated in the spec.** On Windows the walk refuses every link present in the tree
   and pins every name it holds. It does not stop a process that is running at the same time and
   has write access to a folder alz has just created from turning that empty folder into a
   junction. Such a process can already write wherever the user can, and alz detects the swap after
   the write. cap-primitives for Windows is not taken. Its directory operations are path based too,
   and whether its relative open closes the gap is unverified (U1). Reopen this only if the owner
   wants the guarantee against a concurrent same-user process, after U1 is probed.
3. **Names.** The phase-1 rule stands and is confirmed. Refuse `:` (streams; and `Path::join`
   treats `b:c` as a drive path), a trailing dot or space, and the device names with any extension.
   Refuse them on every platform, although build 26100 makes most device names ordinary files,
   because `NUL` is still the device and older builds differ. 8.3 aliases (`LONGFI~1.TXT`) cannot
   be caught by a name rule: alz compares only names it produced, and on Windows it never trusts a
   name for identity.
4. **Owner check: a spec rule, no crate.** On Windows the cache root and the state directory are
   `%LOCALAPPDATA%\agent-layerz\cache` and `%LOCALAPPDATA%\agent-layerz\state`. `LOCALAPPDATA` must
   be set, absolute and free of reparse points along the walk. `HOME` and the `XDG_*` variables are
   not read on Windows, because Git Bash sets `HOME` and pwsh does not (7). alz trusts these folders
   by location: the per-user profile ACL is the boundary, and the owner and mode checks are skipped
   on Windows only. `allowed.yaml` and `accounts.yaml` stay ignored on Windows ("the owner of the
   file cannot be checked on this platform"), as the spec already says. A later decision may adopt a
   crate if one appears that is maintained, handle based and safe (windows-permissions is the
   closest, but it was last released in 2021, is on winapi and brings a duplicate bitflags).
5. **Git process tree.** On Windows the git runner sets `CREATE_NO_WINDOW`, stdin null, and an
   explicit environment with `GIT_TERMINAL_PROMPT=0` and `GCM_INTERACTIVE=never`. On timeout it
   runs `%SystemRoot%\System32\taskkill.exe /T /F /PID <git>` by absolute path before `Child::kill`.
   It reads git's pipes in threads and stops waiting for EOF after a short grace, because an
   orphaned descendant can hold them. taskkill finds descendants through parent links only, so a
   descendant whose parent already exited can survive; the time limit and the grace period bound
   alz's wait, not the orphan's life.
6. **`alz account allow` refuses on Windows** with its own exit code and message, because the
   prompt's type-ahead discard and Ctrl-C handling need the console API, and the file it writes is
   ignored on Windows anyway.

**Consequences.**
- User-facing (spec and CHANGELOG, with the version bump phase 2 already carries):
  - the Windows locations;
  - the trust-by-location rule;
  - the stated threat model;
  - `alz account allow` refused on Windows.
- No new dependency and no unsafe code in alz.
- The implementer needs:
  - the re-check after each write (a cost per write);
  - separate tests for each held-handle law (rename blocked, ancestor blocked, reparse refused,
    swap detected);
  - a pipe-reading git runner.
- Risks:
  - the residual race in point 2;
  - a user whose `%LOCALAPPDATA%` ACL was widened by hand is trusted anyway;
  - a repository in OneDrive (U4) may be refused as a link.

## Still open

- **U1:** a relative `NtCreateFile` below a swapped directory. It is needed only if the owner wants
  cap-primitives reconsidered.
- **U2:** `icacls %LOCALAPPDATA%` and the inherited ACL of a new folder under it. This supports
  point 4.
- **U3:** each git variable alone, and the processes left after killing a hung git.
- A rerun of 1f with separate directories.
- **U4:** a standard user, OneDrive, Windows 10. A runner cannot show these.
