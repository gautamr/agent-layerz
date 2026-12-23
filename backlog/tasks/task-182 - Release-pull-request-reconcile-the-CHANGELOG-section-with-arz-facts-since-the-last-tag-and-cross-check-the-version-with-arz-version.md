---
id: TASK-182
title: >-
  Release pull request: reconcile the CHANGELOG section with arz facts since the
  last tag, and cross-check the version with arz version
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-23T11:10:00Z'
labels:
  - area:release
  - area:docs
milestone: m-2
dependencies:
  - TASK-181
priority: high
type: feature
ordinal: 338390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
agent-releasez (arz) gathers the commits, tasks and decisions of a tag range into a deterministic facts file and proposes the next version. Using it in the release pull request catches a Done task with no changelog line, a line whose task or decision is not in the range, and a version that does not match the changes. arz check itself cannot read CHANGELOG.md: it wants a citation on every line, and changelog entries wrap over several lines. So a small reconcile script reads the section entry by entry against the facts, until arz has a changelog mode (filed on the ARZ board). arz is 0.0.0 with no release binaries yet (ARZ-10), so this runs locally in the release pull request, not in the tag workflow. Owner-reviewed plan, 2026-12-23. Its first real use is the TASK-180.6 release.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A committed .arz.toml describes alz (component alz, tags v*, board backlog, pushed origin/main), and git-cliff 2.14.2 and arz are pinned through mise (arz by commit until it has a verified release)
- [ ] #2 A mise task runs arz facts --since-release and the reconcile script, which reports, with the entry and the ID: an entry that cites no task or decision, a cited ID not in the facts, and a Done task in the range that no entry cites unless it is marked internal; it exits non-zero on any finding, with tests on fixture facts (test names)
- [ ] #3 The same task compares arz version for alz with the version in crates/alz/Cargo.toml and reports a mismatch
- [ ] #4 CONTRIBUTING Releases describes the step, and the release pull request description carries its output
- [ ] #5 Proven on a real release pull request (link)
<!-- AC:END -->
