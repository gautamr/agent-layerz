#!/bin/sh
# Usage: package.sh <target-triple> <version> <alz-binary> <output-dir>
# Make <output-dir>/alz-<version>-<target>.tar.gz and its .sha256 file (TASK-55.8.2).
#
# The archive holds one folder named like the archive without .tar.gz, and in it the alz binary,
# LICENSE and README.md. The name carries the version and the Rust target triple, which contains
# the operating system and the architecture, so mise's github backend (and a person) can choose
# the archive for a machine. The .sha256 file is `<sha-256>  <archive name>`, the format that
# sha256sum -c and shasum -a 256 -c read.
set -eu
target=${1:?usage: package.sh <target-triple> <version> <alz-binary> <output-dir>}
version=${2:?missing version}
binary=${3:?missing path to the alz binary}
out=${4:?missing output directory}
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)

# The values end up in file names: allow only what a target triple and a version contain.
case "$target$version" in
  *[!A-Za-z0-9._-]*)
    echo "package: target and version may contain only letters, digits, '.', '_' and '-'" >&2
    exit 1
    ;;
esac
[ -f "$binary" ] || { echo "package: $binary is not a file" >&2; exit 1; }

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d ' ' -f 1
  else shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

name=alz-$version-$target
mkdir -p "$out"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir "$stage/$name"
cp "$binary" "$stage/$name/alz"
chmod 755 "$stage/$name/alz"
cp "$root/LICENSE" "$root/README.md" "$stage/$name/"
chmod 644 "$stage/$name/LICENSE" "$stage/$name/README.md"
# One fixed modification time, so the archive does not carry the time of the build.
TZ=UTC touch -t 200001010000 "$stage/$name/alz" "$stage/$name/LICENSE" "$stage/$name/README.md" "$stage/$name"

# Owner and group are not those of the build machine. GNU tar also sorts the entries; bsdtar
# (macOS) cannot, so there the order is the order of the list below, which is fixed.
if tar --version 2>/dev/null | grep -q 'GNU tar'; then
  tar --sort=name --owner=0 --group=0 --numeric-owner \
    -C "$stage" -cf - "$name" | gzip -n -9 > "$out/$name.tar.gz"
else
  tar --uid 0 --gid 0 --uname root --gname root \
    -C "$stage" -cf - "$name/alz" "$name/LICENSE" "$name/README.md" | gzip -n -9 > "$out/$name.tar.gz"
fi
printf '%s  %s\n' "$(sha256 "$out/$name.tar.gz")" "$name.tar.gz" > "$out/$name.tar.gz.sha256"
echo "$out/$name.tar.gz"
