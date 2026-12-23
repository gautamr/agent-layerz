#!/bin/sh
# Usage: PR_LABELS=<comma-separated labels> check-changelog.sh <base> <head>
# The pull request rule behind the `changelog` workflow (TASK-181, CONTRIBUTING.md "Changelog").
# Fails when the pull request, <head> compared with its merge base with <base>, changes a file that
# changes what a user of alz sees, and the `Unreleased` section of CHANGELOG.md is the same in
# both. Passes when PR_LABELS holds `no-changelog`.
#
# A file counts when it is, in a crate other than alz-test-support:
#   crates/<crate>/src/**   crates/<crate>/Cargo.toml   crates/<crate>/build.rs
# Everything else does not count: tests (crates/<crate>/tests, fixtures), the spec and other docs
# (a behaviour change touches the code too, which counts), the board, the agent layer, CI and the
# release scripts. Exit 0: nothing to do or a line is there. 1: a line is missing. 2: bad usage or
# git could not answer.
#
# Paths come from the pull request and are untrusted: they are only compared as text, git prints
# an unusual name in quotes (a leading quote is skipped), and the label list is compared as text.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
label=no-changelog
base=${1:?usage: PR_LABELS=<labels> check-changelog.sh <base> <head>}
head=${2:?usage: PR_LABELS=<labels> check-changelog.sh <base> <head>}
labels=${PR_LABELS:-}

if ! mergebase=$(git merge-base "$base" "$head"); then
  echo "check-changelog: no merge base for the two revisions" >&2
  exit 2
fi

# Is <path> one that needs a changelog line? Exit 0 if so.
needs_line() {
  path=${1#'"'}
  case $path in
    crates/*/*) ;;
    *) return 1 ;;
  esac
  rest=${path#crates/}
  crate=${rest%%/*}
  rest=${rest#*/}
  [ "$crate" != alz-test-support ] || return 1
  case $rest in
    src/* | Cargo.toml | build.rs) return 0 ;;
    *) return 1 ;;
  esac
}

# --no-renames: a moved file shows as a deletion and an addition, so both paths are checked.
if ! changed=$(git diff --name-only --no-renames "$mergebase" "$head"); then
  echo "check-changelog: git diff failed" >&2
  exit 2
fi
needing=''
while IFS= read -r path; do
  [ -n "$path" ] || continue
  if needs_line "$path"; then
    needing="$needing$path
"
  fi
done <<EOF
$changed
EOF

if [ -z "$needing" ]; then
  echo "check-changelog: no file that needs a changelog line changed"
  exit 0
fi

# The `Unreleased` section at both revisions, compared without blank lines. A missing
# CHANGELOG.md or section is an empty one.
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
unreleased() {
  if git cat-file -e "$1:CHANGELOG.md" 2>/dev/null; then
    git show "$1:CHANGELOG.md" >"$tmp/$2.md"
  else
    : >"$tmp/$2.md"
  fi
  "$here/changelog-section.sh" Unreleased "$tmp/$2.md" | grep -v '^[[:space:]]*$' >"$tmp/$2.section" || true
}
unreleased "$mergebase" before
unreleased "$head" after
if ! cmp -s "$tmp/before.section" "$tmp/after.section"; then
  echo "check-changelog: the Unreleased section of CHANGELOG.md changed"
  exit 0
fi

# Labels are separated by commas; a label is matched whole, never as a part of another.
old_ifs=$IFS
IFS=,
for item in $labels; do
  if [ "$item" = "$label" ]; then
    IFS=$old_ifs
    echo "check-changelog: the pull request has the $label label"
    exit 0
  fi
done
IFS=$old_ifs

echo "check-changelog: files that change what a user of alz sees changed, and the Unreleased section of CHANGELOG.md did not:" >&2
printf '%s' "$needing" | sed 's/^/  /' >&2
{
  echo "Add a line under \"## [Unreleased]\" in CHANGELOG.md that names its task or decision (see CONTRIBUTING.md, Changelog),"
  echo "or ask a maintainer to add the $label label when users see no difference."
} >&2
exit 1
