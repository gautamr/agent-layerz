#!/bin/sh
# Usage: publish-crates.sh [--dry-run] <source-dir> <crate>...
# Publishes the named workspace crates of <source-dir> to crates.io with `cargo publish --locked`,
# which sends them in dependency order and waits until each is in the index (TASK-150,
# decision-43). With --dry-run it only packages and builds them (`cargo package --locked`), which
# needs no token. The names come from crates-to-publish.sh. cargo reads the short-lived token from
# CARGO_REGISTRY_TOKEN, which only the real publish step of the workflow sets.
set -eu

mode=publish
if [ "${1:-}" = --dry-run ]; then
  mode=package
  shift
fi
dir=${1:?usage: publish-crates.sh [--dry-run] <source-dir> <crate>...}
shift
if [ "$#" -eq 0 ]; then
  echo "publish-crates: no crate to publish"
  exit 0
fi

# Each name becomes `-p <name>`; only crate-name characters are allowed.
count=$#
while [ "$count" -gt 0 ]; do
  case "$1" in
    '' | *[!a-z0-9_-]*)
      echo "publish-crates: not a crate name" >&2
      exit 1
      ;;
  esac
  name=$1
  shift
  set -- "$@" -p "$name"
  count=$((count - 1))
done

cd "$dir"
exec cargo "$mode" --locked "$@"
