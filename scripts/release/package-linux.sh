#!/bin/sh
# Usage: package-linux.sh <linux-target-triple> <version> <alz-binary> <output-dir>
# Make the .deb and the .rpm of one Linux architecture with nfpm (TASK-179, decision-54), and a
# .sha256 file for each, in the format `sha256sum -c` reads:
#   <output-dir>/alz_<version>_<amd64|arm64>.deb
#   <output-dir>/alz-<version>-1.<x86_64|aarch64>.rpm
#
# The packages wrap <alz-binary>, the exact file the native build job produced and put in the
# archive of the same architecture; nothing is rebuilt. nfpm comes from mise (mise.toml pins it,
# mise.lock holds its checksums), so run this under `mise exec --`.
#
# Reproducible: SOURCE_DATE_EPOCH, if not set, is the time of the commit that is checked out (the
# tagged commit in a release run). nfpm then uses it for every mtime in the package, and
# scripts/release/nfpm.yaml fixes owner, modes and the rpm build host. Two runs on the same commit
# give identical files.
set -eu
target=${1:?usage: package-linux.sh <linux-target-triple> <version> <alz-binary> <output-dir>}
version=${2:?missing version}
binary=${3:?missing path to the alz binary}
out=${4:?missing output directory}
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)

die() { echo "package-linux: $*" >&2; exit 1; }

# The values end up in file names and in nfpm's environment: only what semver contains.
case "$version" in
  '' | *[!A-Za-z0-9.+-]*) die "version may contain only letters, digits, '.', '+' and '-'" ;;
esac
case "$target" in
  x86_64-unknown-linux-musl) goarch=amd64 rpm_arch=x86_64 ;;
  aarch64-unknown-linux-musl) goarch=arm64 rpm_arch=aarch64 ;;
  *) die "unsupported target '$target' (x86_64-unknown-linux-musl or aarch64-unknown-linux-musl)" ;;
esac
[ -f "$binary" ] || die "$binary is not a file"
command -v nfpm >/dev/null 2>&1 || die "nfpm is not on PATH (run under: mise exec -- ...)"

sha256() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d ' ' -f 1
  else shasum -a 256 "$1" | cut -d ' ' -f 1
  fi
}

if [ -z "${SOURCE_DATE_EPOCH:-}" ]; then
  SOURCE_DATE_EPOCH=$(git -C "$root" log -1 --format=%ct HEAD) \
    || die "SOURCE_DATE_EPOCH is not set and git cannot give the commit time"
fi
case "$SOURCE_DATE_EPOCH" in
  '' | *[!0-9]*) die "SOURCE_DATE_EPOCH must be a Unix time in seconds (got '$SOURCE_DATE_EPOCH')" ;;
esac
export SOURCE_DATE_EPOCH

mkdir -p "$out"
# nfpm resolves LICENSE and README.md (nfpm.yaml) against the working directory. The binary is
# named by an absolute path, because the output directory and the binary may be anywhere.
binary_dir=$(CDPATH='' cd -- "$(dirname -- "$binary")" && pwd)
out_dir=$(CDPATH='' cd -- "$out" && pwd)
cd "$root"
ALZ_VERSION=$version ALZ_GOARCH=$goarch ALZ_BINARY="$binary_dir/$(basename -- "$binary")"
export ALZ_VERSION ALZ_GOARCH ALZ_BINARY

for kind in deb:"alz_${version}_${goarch}.deb" rpm:"alz-${version}-1.${rpm_arch}.rpm"; do
  packager=${kind%%:*}
  name=${kind#*:}
  nfpm package --config scripts/release/nfpm.yaml --packager "$packager" --target "$out_dir/$name" >&2
  printf '%s  %s\n' "$(sha256 "$out_dir/$name")" "$name" > "$out_dir/$name.sha256"
  echo "$out_dir/$name"
done
