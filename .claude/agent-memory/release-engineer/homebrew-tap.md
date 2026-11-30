---
name: homebrew-tap
description: Facts for the self-updating Homebrew tap (TASK-55.8.3, decision-41): clone identity trap, lint quirks, brew limits, what was left unproven
metadata:
  type: project
---

- A fresh clone of the tap inherits the GLOBAL git identity, not the declared `gautamr <70894+...>`: set user.name and user.email in the clone's local config before committing (done 2026-11-30). Tap PR #1 merged; its workflow committed the 0.2.0 formula as github-actions[bot] the same day.
- zizmor --pedantic reports "1 suppressed" with `persist-credentials: true` on checkout; with `false` it is clean. Push with `GIT_CONFIG_COUNT/KEY_0/VALUE_0` env carrying an extraheader instead.
- In bash, `fail` inside `$(...)` ends only the substitution (no errexit inheritance): validate in the main shell before substituting.
- `brew style` is clean only for a path under a `Formula/` folder; `brew audit` needs Xcode CLT (missing locally) and a tap; `brew install ./file.rb` is not tried because it would touch the owner's Homebrew.
- GitHub's "latest release" API is 404 until a final release exists; ranking is by commit date (docs). Scheduled workflows in public repos are disabled after 60 days without repo activity.
- `gh attestation verify` online lookup returns HTTP 404 for an artifact with no attestation; that is how a tamper/unattested archive fails.
