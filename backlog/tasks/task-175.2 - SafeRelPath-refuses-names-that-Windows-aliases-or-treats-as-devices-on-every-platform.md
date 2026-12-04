---
id: TASK-175.2
title: >-
  SafeRelPath refuses names that Windows aliases or treats as devices, on every
  platform
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:spec
  - area:windows
  - area:security
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 311390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 1 of decision-46 (owner answer Q3: on every platform). Windows drops a trailing dot or space, opens a device for CON, NUL, AUX, PRN, COM1-9 and LPT1-9 with any extension, and reads ':' as a stream or drive. A layer that holds such a name could alias another file or reach a device. Refusing them everywhere keeps a layer valid on macOS valid on Windows. This changes the layer format.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec section 5.3 File names states the rule
- [ ] #2 SafeRelPath refuses a name containing ':', a reserved device name in any case with or without an extension, and a component ending in a dot or space, with a stable error code
- [ ] #3 A property test shows no accepted component is a Windows alias or device name; a command test builds a layer holding CON.txt and is refused
- [ ] #4 CHANGELOG entry and a minor version bump
<!-- AC:END -->
