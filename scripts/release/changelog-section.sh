#!/bin/sh
# Usage: changelog-section.sh <version> [<changelog-file>]
# Print the body of the CHANGELOG.md section `## [<version>]` (without its heading), up to the next
# `## ` heading, with leading and trailing blank lines removed. Print nothing if there is no such
# section. The release workflow uses it for the notes of a GitHub release (TASK-55.8.2). With a
# file, that file is read instead of the repository's CHANGELOG.md (check-changelog.sh compares the
# `Unreleased` section of two revisions this way, TASK-181).
set -eu
version=${1:?usage: changelog-section.sh <version>}
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
changelog=${2:-$root/CHANGELOG.md}
awk -v version="$version" '
  # A section heading is `## [<version>]`, optionally followed by a date. Compare as text, not as a pattern.
  /^## / {
    if (in_section) exit
    prefix = "## [" version "]"
    in_section = (substr($0, 1, length(prefix)) == prefix)
    next
  }
  in_section { lines[++count] = $0 }
  END {
    first = 1
    while (first <= count && lines[first] ~ /^[ \t]*$/) first++
    last = count
    while (last >= first && lines[last] ~ /^[ \t]*$/) last--
    for (i = first; i <= last; i++) print lines[i]
  }
' "$changelog"
