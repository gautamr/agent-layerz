---
id: decision-41
title: >-
  The Homebrew tap updates itself from the public release and verifies each
  archive's attestation, so no credential to the tap exists
date: '2026-11-28T17:17:00Z'
status: accepted
---
## Context

decision-39 makes Homebrew one of the two install paths, and TASK-55.8.3 planned for the release
workflow in agent-layerz to push the formula to the owner's tap through a credential scoped to
that repository (a GitHub App or a fine-grained token, TASK-55.8.1). Either way, a long-lived
secret able to write to the tap would sit in agent-layerz's release environment. The release
archives are public and each carries a GitHub artifact attestation (TASK-55.8.2), so the tap can
read and check them without any credential.

Options the owner weighed on 2026-11-28: the tap pulls the release (no secret); a GitHub App
token; a fine-grained personal token.

## Decision

The tap repository `gautamr/homebrew-tap` updates itself. A workflow in the tap, started by hand
or on a schedule, reads the latest agent-layerz release, downloads each archive, checks it with
`gh attestation verify` against agent-layerz's release workflow, checks its SHA-256 against the
release's sums, writes the formula and commits it with the tap's own workflow token. agent-layerz
holds no credential to the tap, and the release workflow never writes to another repository.

## Consequences

- TASK-55.8.1 AC #3 is met by having no credential: nothing to create, store or renew.
- TASK-55.8.3 moves to the tap repository: its workflow, formula and `brew test`.
- A new release reaches Homebrew at the next scheduled run, or at once when the owner starts the
  tap workflow. mise's github backend reads the release directly and is not affected.
- A formula only ever names archives whose attestation verified, so a release asset swapped
  after publishing is refused by the tap.

