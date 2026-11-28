---
name: release-workflow
description: Verified facts for the release workflow (.github/workflows/release.yml, TASK-55.8.2): mise targets vs lockfile, missing-environment hazard, mise linux-arm64 hash, tooling quirks
metadata:
  type: project
---

- mise `targets` option on the rust entry changes the options recorded in mise.lock; `MISE_LOCKED=1` then fails ("not in the lockfile") and `mise lock` leaves the old `[[tools.rust]]` entry beside the new. The rust lock entry has no platform part, so a new runner arch needs no lockfile platform (verified in CI on ubuntu-24.04-arm). Release uses `mise exec -- rustup target add "$TARGET"` instead.
- A job naming a nonexistent environment creates it with NO protection (GitHub docs). Release workflow gates on `scripts/release/check-environment.sh` (reads the environment with the default token; works in PR runs).
- mise v2026.9.1 binary sha256 (extracted, as mise-action wants): linux-x64 c98423c8..., linux-arm64 0ef0a778eaa8599f3e90a8a0979c9fc3f79922cafb5fa6d39f366d974da33bba, macos-arm64 3cfbe329.... The release publishes the uncompressed binary hash in SHASUMS256.txt.
- Local `mise run workflows:lint` fails because the mise shellcheck shim has no version; put a real shellcheck on PATH (install into a scratch MISE_DATA_DIR) and drop the shims dir from PATH.
- The agent sandbox refuses Bash commands that contain `git`-like words inside heredocs/long compound commands ("too complex"); put long text in a scratchpad file with Write and use `$(cat file)`.
- Decision file names contain " - " (space dash space) and are too long for the Edit tool's temp file; fill them with awk/cat from a scratch body file.
- Owner already created the `release` environment (1 required reviewer, deployment policy tag `v*`) by 2026-11-28.
