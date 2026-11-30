#!/bin/sh
# Usage: check-tag.sh <tag> [--format-only]
# Succeeds, and prints the version, only if the tag is v<semver> and its version equals the version
# of crates/alz. Anything else fails with a message, so that no build starts for a tag that cannot
# be released (TASK-55.8.2). With --format-only the version of crates/alz is not read: the crates.io
# job uses it for an existing tag, whose source is another checkout than this script's (TASK-150).
#
# The tag name is untrusted input: it is compared as data here and never run or expanded as code,
# and the messages do not repeat it. The release workflow passes it through an environment
# variable, never into the script text.
set -eu
tag=${1:?usage: check-tag.sh <tag> [--format-only]}
mode=${2:-}
case "$mode" in
  '' | --format-only) ;;
  *)
    echo "check-tag: unknown option" >&2
    exit 1
    ;;
esac
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)

# grep matches line by line, so a tag with a line break could pass on one good line.
if [ "$(printf '%s' "$tag" | wc -l | tr -d ' ')" != 0 ]; then
  echo "check-tag: the tag contains a line break" >&2
  exit 1
fi

# Semantic Versioning 2.0.0 without build metadata: numeric parts without leading zeros, and an
# optional pre-release of dot-separated identifiers (numeric ones without leading zeros). Build
# metadata (+...) is refused: a tag that differs from the crate's version only by it would name a
# second release of the same code.
num='(0|[1-9][0-9]*)'
ident='(0|[1-9][0-9]*|[0-9]*[A-Za-z-][0-9A-Za-z-]*)'
pattern="^v${num}\\.${num}\\.${num}(-${ident}(\\.${ident})*)?\$"

# LC_ALL=C: character classes and ranges mean ASCII only.
if ! printf '%s\n' "$tag" | LC_ALL=C grep -Eq "$pattern"; then
  echo "check-tag: the tag must be v<major>.<minor>.<patch> with an optional -<pre-release>, for example v0.2.0 or v0.2.0-rc.1" >&2
  exit 1
fi

version=${tag#v}
if [ "$mode" = --format-only ]; then
  printf '%s\n' "$version"
  exit 0
fi
crate=$("$here/crate-version.sh")
if [ "$version" != "$crate" ]; then
  printf 'check-tag: the tag names version %s but crates/alz/Cargo.toml has %s\n' "$version" "$crate" >&2
  exit 1
fi
printf '%s\n' "$version"
