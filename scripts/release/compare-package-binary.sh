#!/bin/sh
# Usage: compare-package-binary.sh <package.deb|package.rpm> <alz-binary>
# Take /usr/bin/alz out of a package without installing it and fail unless it is byte-identical to
# <alz-binary>, the binary of the release archive (TASK-179): the package wraps the exact binary
# the build job produced. A .deb is read with dpkg-deb -x; an .rpm with rpm2cpio and cpio, or else
# with bsdtar (libarchive reads rpm). Nothing is installed. If an .rpm cannot be read with what
# the machine has, the script says so and exits with status 3, which a caller may treat as "not
# compared here"; every other failure is status 1.
set -eu
package=${1:?usage: compare-package-binary.sh <package.deb|package.rpm> <alz-binary>}
binary=${2:?missing path to the alz binary}
fail() { echo "compare-package-binary: $*" >&2; exit 1; }
[ -f "$package" ] || fail "$package is not a file"
[ -f "$binary" ] || fail "$binary is not a file"
package=$(CDPATH='' cd -- "$(dirname -- "$package")" && pwd)/$(basename -- "$package")
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
case "$package" in
  *.deb)
    command -v dpkg-deb >/dev/null 2>&1 || fail "dpkg-deb is missing"
    dpkg-deb -x "$package" "$dir"
    ;;
  *.rpm)
    if command -v rpm2cpio >/dev/null 2>&1 && command -v cpio >/dev/null 2>&1; then
      (cd "$dir" && rpm2cpio "$package" | cpio --quiet -idm)
    elif command -v bsdtar >/dev/null 2>&1; then
      bsdtar -xf "$package" -C "$dir"
    else
      echo "compare-package-binary: neither rpm2cpio with cpio nor bsdtar is here, so $(basename -- "$package") was not compared" >&2
      exit 3
    fi
    ;;
  *) fail "$package is neither a .deb nor an .rpm" ;;
esac
[ -f "$dir/usr/bin/alz" ] || fail "$(basename -- "$package") has no /usr/bin/alz"
cmp "$dir/usr/bin/alz" "$binary" || fail "/usr/bin/alz in $(basename -- "$package") differs from $binary"
echo "compare-package-binary: $(basename -- "$package") holds the archive's binary byte for byte"
