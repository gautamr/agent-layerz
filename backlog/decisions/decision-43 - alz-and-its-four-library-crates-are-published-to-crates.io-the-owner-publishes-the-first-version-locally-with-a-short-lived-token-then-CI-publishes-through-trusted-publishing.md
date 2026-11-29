---
id: decision-43
title: >-
  alz and its four library crates are published to crates.io; the owner
  publishes the first version locally with a short-lived token, then CI
  publishes through trusted publishing
date: '2026-11-29T16:04:00Z'
status: accepted
---
## Context

TASK-147 asked whether to publish alz to crates.io. The names alz, alz-core, alz-adapter,
alz-target-claude and alz-io were free on 2026-11-28. Publishing alz means publishing every
crate it depends on. decision-4 says releases are published only by CI. crates.io's trusted
publishing (OIDC from GitHub Actions, no stored token) can only be configured for a crate that
already exists, so a crate's first version needs an API token (crates.io docs and the Rust blog
update of 2025-07-11, read 2026-11-29).

## Decision

The owner chose on 2026-11-29 to publish alz, alz-adapter, alz-core, alz-target-claude and
alz-io; alz-test-support stays unpublished. As a one-time exception to decision-4, the owner
publishes the first version from their machine, from the clean checkout of the release tag, with
`cargo publish --workspace --locked`, an API token scoped to publish-new and publish-update and
kept only in the shell's environment. Right after, the owner configures trusted publishing for
each crate (repository gautamr/agent-layerz, workflow release.yml, environment release) and
revokes the token. From the next version on, only CI publishes.

## Consequences

- The four library crates say in their description that they are internal to alz and not a
  stable API; only the alz binary is the product.
- alz-test-support is named by path alone in the workspace, so cargo leaves it out of the
  published packages; deny.toml allows such test-only path dependencies (allow-wildcard-paths).
- A crates.io version can be yanked but never deleted or reused, so the first publish is of the
  final 0.2.0 tag, not a release candidate.
- A follow-up task adds the publish job to the release workflow with
  rust-lang/crates-io-auth-action.

