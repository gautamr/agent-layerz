#!/bin/sh
# Usage: release-files.sh <version>
# Print, one per line, the names of the files a release of <version> carries besides their .sha256
# files and SHA256SUMS: the four archives, and for each Linux architecture a .deb and an .rpm
# (TASK-179). The release job checks, attests and uploads exactly these names, so a missing or an
# extra file stops the release. <version> was validated as semver by check-tag.sh.
set -eu
version=${1:?usage: release-files.sh <version>}
case "$version" in
  '' | *[!A-Za-z0-9.+-]*) echo "release-files: bad version '$version'" >&2; exit 1 ;;
esac
for target in aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-musl x86_64-unknown-linux-musl; do
  echo "alz-$version-$target.tar.gz"
done
for arch in amd64 arm64; do echo "alz_${version}_$arch.deb"; done
for arch in x86_64 aarch64; do echo "alz-$version-1.$arch.rpm"; done
