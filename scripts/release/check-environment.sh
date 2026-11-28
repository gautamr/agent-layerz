#!/bin/sh
# Usage: check-environment.sh <owner/repo> <environment>
# Succeeds only if the GitHub environment exists and has a protection rule that names at least one
# reviewer (the rule's own type name is not relied on: the documentation does not state it).
# Needs `gh` and GH_TOKEN; the workflow token is enough, because reading an environment needs only
# read access to the repository.
#
# Why: a job that names an environment that does not exist creates it, with no protection rules
# (GitHub documentation, "Managing environments for deployment"). Without this check, a release
# tag pushed before the owner has set up the `release` environment (TASK-55.8.1) would publish
# without anyone's approval. The release workflow runs this check first, before it builds anything.
set -eu
repo=${1:?usage: check-environment.sh <owner/repo> <environment>}
environment=${2:?missing environment name}

if ! reviewers=$(gh api "repos/$repo/environments/$environment" \
  --jq '[.protection_rules[]? | (.reviewers // []) | length] | add // 0' 2>&1); then
  echo "check-environment: cannot read the environment '$environment' of $repo: $reviewers" >&2
  echo "check-environment: create it with required reviewers before releasing (TASK-55.8.1)" >&2
  exit 1
fi
case "$reviewers" in
  '' | *[!0-9]*)
    echo "check-environment: unexpected answer from the GitHub API" >&2
    exit 1
    ;;
esac
if [ "$reviewers" -lt 1 ]; then
  echo "check-environment: the environment '$environment' has no required reviewers; add one (TASK-55.8.1)" >&2
  exit 1
fi
echo "check-environment: '$environment' has $reviewers required reviewer(s)"
