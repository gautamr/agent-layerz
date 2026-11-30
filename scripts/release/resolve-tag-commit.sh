#!/bin/sh
# Usage: resolve-tag-commit.sh <owner/repo> <tag> <default-branch>
# Prints the commit the tag names, and succeeds only if that commit is the tip of the default
# branch or one of its ancestors (TASK-150): a tag on a side branch cannot be published to
# crates.io. The compare answers `identical` or `behind` in those cases (the same check the
# release workflow makes for a pushed tag). Needs `gh` and GH_TOKEN with read access.
# The tag is untrusted: run check-tag.sh on it first.
set -eu
repo=${1:?usage: resolve-tag-commit.sh <owner/repo> <tag> <default-branch>}
tag=${2:?missing tag}
branch=${3:?missing default branch}

commit=$(gh api "repos/$repo/commits/refs/tags/$tag" --jq .sha)
case "$commit" in
  '' | *[!0-9a-f]*)
    echo "resolve-tag-commit: the tag does not name a commit" >&2
    exit 1
    ;;
esac
status=$(gh api "repos/$repo/compare/$branch...$commit" --jq .status)
case "$status" in
  identical | behind) ;;
  *)
    echo "resolve-tag-commit: the tagged commit is not on $branch (compare status: $status)" >&2
    exit 1
    ;;
esac
printf '%s\n' "$commit"
