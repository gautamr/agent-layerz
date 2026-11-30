---
name: homebrew-tap
description: Facts for the self-updating Homebrew tap (TASK-55.8.3, decision-41): clone identity trap, lint quirks, brew limits, what was left unproven
metadata:
  type: project
---

- The tap clone inherits the GLOBAL git identity (a different email than the declared `gautamr <70894+...>`), so by the task rule nothing could be committed there until the owner decides; work was left uncommitted in the scratchpad clone (2026-11-30).
- zizmor --pedantic reports "1 suppressed" with `persist-credentials: true` on checkout; with `false` it is clean. Push with `GIT_CONFIG_COUNT/KEY_0/VALUE_0` env carrying an extraheader instead.
- In bash, `fail` inside `$(...)` ends only the substitution (no errexit inheritance): validate in the main shell before substituting.
- `brew style` is clean only for a path under a `Formula/` folder; `brew audit` needs Xcode CLT (missing locally) and a tap; `brew install ./file.rb` is not tried because it would touch the owner's Homebrew.
- GitHub's "latest release" API is 404 until a final release exists; ranking is by commit date (docs). Scheduled workflows in public repos are disabled after 60 days without repo activity.
- `gh attestation verify` online lookup returns HTTP 404 for an artifact with no attestation; that is how a tamper/unattested archive fails.
