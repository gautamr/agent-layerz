#!/bin/sh
# Print the version of the alz crate: the `version` key of the [package] table of crates/alz/Cargo.toml.
# The release workflow compares a pushed tag with it (TASK-55.8.2).
set -eu
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
version=$(awk '
  /^\[package\]/ { in_package = 1; next }
  /^\[/ { in_package = 0 }
  in_package && /^version[ \t]*=/ {
    value = $0
    sub(/^version[ \t]*=[ \t]*"/, "", value)
    sub(/".*$/, "", value)
    print value
    exit
  }
' "$root/crates/alz/Cargo.toml")
if [ -z "$version" ]; then
  echo "crate-version: no version found in crates/alz/Cargo.toml" >&2
  exit 1
fi
printf '%s\n' "$version"
