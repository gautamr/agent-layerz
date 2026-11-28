---
id: TASK-55.8.1
title: Create the release environment and the Homebrew tap repository
status: Done
assignee: []
created_date: '2026-11-24T17:44:00Z'
updated_date: '2026-11-28T17:17:00Z'
labels:
  - owner:human
  - area:release
milestone: m-7
dependencies: []
parent_task_id: TASK-55.8
priority: medium
ordinal: 194390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Only the owner can change repository settings and create repositories (delivery-protocol §4). R7 needs a GitHub environment named release with the owner as required reviewer and deployments limited to v* tags; a tag ruleset so only the owner creates v* tags; a public tap repository for Homebrew (name to choose, for example homebrew-tap); and the credential the release workflow uses to push the formula there, scoped to that repository only (a GitHub App or a fine-grained token), stored as a secret of the release environment. Needs the public repository and its settings (TASK-2, TASK-5).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The release environment exists with the owner as required reviewer and only v* tags allowed (owner comment)
- [x] #2 Only the owner can create v* tags (tag ruleset, owner comment)
- [x] #3 The tap repository exists, and the release environment holds a credential that can write only to it (owner comment)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
README (TASK-131) installs with brew install gautamr/tap/alz, which assumes the tap repository is named homebrew-tap. If another name is chosen, change the README in the same pull request.

2026-11-28, done with gh as the owner, at the owner's request in session:
- Environment release: required reviewer gautamr (prevent_self_review false, no wait timer); deployment policy custom, one tag policy v*. Checked: gh api repos/gautamr/agent-layerz/environments/release.
- Ruleset 'release tags: only the owner' (id 28299872, target tag, active): refs/tags/v* creation, update, deletion and non-fast-forward restricted; bypass only the repository admin role, and gautamr is the only collaborator (role admin).
- Tap repository https://github.com/gautamr/homebrew-tap, public, MIT, README only.
- Credential: none, by decision-41 (the tap pulls the public release and verifies attestations), so AC #3's credential part is met by its absence. README's brew install gautamr/tap/alz matches the tap name.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Release environment (owner as required reviewer, v* tags only), the owner-only v* tag ruleset and the public tap gautamr/homebrew-tap exist. No tap credential exists: decision-41.
<!-- SECTION:FINAL_SUMMARY:END -->
