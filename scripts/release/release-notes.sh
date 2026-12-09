#!/bin/sh
# Usage: release-notes.sh <version>
# Print the notes of the GitHub release for <version>: its CHANGELOG.md section, then how to
# install and verify the release. CHANGELOG.md stays the one place where changes are written.
# A pre-release (a version with `-`) without a section of its own takes the `[Unreleased]`
# section, so release candidates show what the coming release holds and CHANGELOG.md gets the
# version's heading only at the final release. Print nothing if no section applies; the workflow
# then lets GitHub generate the notes. <version> was validated as semver by check-tag.sh.
set -eu
version=${1:?usage: release-notes.sh <version>}
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
section=$("$here/changelog-section.sh" "$version")
case $version in
  *-*) [ -n "$section" ] || section=$("$here/changelog-section.sh" Unreleased) ;;
esac
[ -n "$section" ] || exit 0
# A pre-release is installed by its exact version, and Homebrew follows final releases only.
mise_version=''
# shellcheck disable=SC2016 # the backticks are Markdown, not a command
homebrew='Homebrew (`brew install gautamr/tap/alz`) follows each release once the tap has picked it up.'
case $version in
  *-*) mise_version="@$version" homebrew='' ;;
esac
printf '%s\n' "$section"
cat <<EOF

## Install

With [mise](https://mise.jdx.dev):

\`\`\`sh
mise use -g github:gautamr/agent-layerz$mise_version
\`\`\`

Or download the archive for your platform below, unpack it and put \`alz\` on your \`PATH\`.
$homebrew

On Debian and Ubuntu, install the package for your architecture (\`sudo apt install ./alz_${version}_amd64.deb\`
or \`_arm64.deb\`); on Fedora and RHEL, the rpm (\`sudo dnf install ./alz-${version}-1.x86_64.rpm\` or
\`.aarch64.rpm\`). They do not update themselves: install the next release's package to upgrade.

## Verify

Each archive and package has a SHA-256 sum (\`SHA256SUMS\`) and a GitHub build attestation:

\`\`\`sh
shasum -a 256 --check --ignore-missing SHA256SUMS
gh attestation verify alz-$version-<target>.tar.gz --repo gautamr/agent-layerz
\`\`\`
EOF
