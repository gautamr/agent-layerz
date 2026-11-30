#!/bin/sh
# Usage: crates-to-publish.sh [--all] <source-dir> <version>
# Prints, one per line, the name of each workspace crate of <source-dir> that goes to crates.io
# and whose exact version is not on crates.io yet (TASK-150, decision-43). With --all it prints
# every such crate, published or not (the dry run packages all of them). The crates that stay
# out are those with `publish = false` (alz-test-support).
#
# Why a check of our own: cargo publish fails on a version that already exists, and a library
# that did not change keeps its version, so most releases skip some crates. A yanked version
# still exists for crates.io and can never be published again, so it counts as published.
# cargo publish itself orders the crates by their dependencies.
#
# <version> is the version of the alz crate, from the release tag; a source that disagrees is
# refused. Needs cargo, jq and curl. CRATES_IO_API (default https://crates.io/api/v1) is for tests.
# Progress goes to stderr, only names go to stdout.
set -eu

all=false
if [ "${1:-}" = --all ]; then
  all=true
  shift
fi
dir=${1:?usage: crates-to-publish.sh [--all] <source-dir> <version>}
version=${2:?missing version}
api=${CRATES_IO_API:-https://crates.io/api/v1}
# crates.io asks API clients to identify themselves.
agent="agent-layerz-release-check (+https://github.com/${GITHUB_REPOSITORY:-gautamr/agent-layerz})"

for tool in cargo jq curl; do
  command -v "$tool" > /dev/null || {
    echo "crates-to-publish: $tool is not installed" >&2
    exit 1
  }
done

metadata=$(cd "$dir" && cargo metadata --no-deps --locked --format-version 1)
# publish is null (any registry), [] (publish = false) or the list of allowed registries.
crates=$(printf '%s' "$metadata" | jq -r \
  '.packages[] | select((.publish // ["crates-io"]) | index("crates-io")) | "\(.name) \(.version)"')

# Names and versions go into a URL: allow only what crates and semver allow.
if printf '%s\n' "$crates" | LC_ALL=C grep -Evq '^[a-z0-9_-]+ [0-9A-Za-z.+-]+$'; then
  echo "crates-to-publish: an unexpected crate name or version in the metadata" >&2
  exit 1
fi

alz_version=$(printf '%s\n' "$crates" | awk '$1 == "alz" { print $2 }')
if [ "$alz_version" != "$version" ]; then
  echo "crates-to-publish: the tag names version $version but the alz crate has ${alz_version:-no version}" >&2
  exit 1
fi

# 0 if name@version is on crates.io, 1 if not. Anything but 200 and 404 is retried, then an error:
# a doubt must not become a skipped crate or a failed double publish.
exists() {
  attempt=1
  while :; do
    status=$(curl --silent --show-error --output /dev/null --write-out '%{http_code}' \
      --max-time 30 --user-agent "$agent" "$api/crates/$1/$2") || status=000
    case "$status" in
      200) return 0 ;;
      404) return 1 ;;
    esac
    if [ "$attempt" -ge 4 ]; then
      echo "crates-to-publish: crates.io answered $status for $1 $2" >&2
      exit 1
    fi
    echo "crates-to-publish: crates.io answered $status for $1 $2, trying again" >&2
    sleep $((attempt * 5))
    attempt=$((attempt + 1))
  done
}

printf '%s\n' "$crates" | while read -r name crate_version; do
  if [ "$all" = true ]; then
    echo "$name $crate_version: listed" >&2
    echo "$name"
  elif exists "$name" "$crate_version"; then
    echo "$name $crate_version: already on crates.io, skipped" >&2
  else
    echo "$name $crate_version: to publish" >&2
    echo "$name"
  fi
done
