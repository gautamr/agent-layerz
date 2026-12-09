#!/bin/sh
# Usage: collect-release-files.sh <version> <artifacts-dir> <dist-dir>
# Gather the files of a release from the downloaded build artifacts into <dist-dir> (TASK-179).
# <artifacts-dir> holds one folder per artifact, named after it (download-artifact without
# merge-multiple). Each artifact may contribute only the files it is for:
#   alz-<target>                 that target's archive and its .sha256
#   alz-packages-<target>        that Linux target's .deb and .rpm and their two .sha256
# Any other file or folder, a missing file, a file that is not a regular file, an artifact that is
# not one of the six, or a name that would land in <dist-dir> twice fails the script. So a job that
# uploads more than its own files cannot replace a file that another job made. <dist-dir> must not
# exist or must be empty. <version> was validated as semver by check-tag.sh.
set -eu
version=${1:?usage: collect-release-files.sh <version> <artifacts-dir> <dist-dir>}
artifacts=${2:?missing artifacts directory}
dist=${3:?missing dist directory}
fail() { echo "collect-release-files: $*" >&2; exit 1; }

case "$version" in
  '' | *[!A-Za-z0-9.+-]*) fail "bad version '$version'" ;;
esac
[ -d "$artifacts" ] && [ ! -L "$artifacts" ] || fail "$artifacts is not a folder"
mkdir -p "$dist"
[ -z "$(ls -A "$dist")" ] || fail "$dist is not empty"

# take <artifact> <file>...: every entry of the artifact's folder must be one of the files named,
# and each of them must be a regular file; they are copied to <dist-dir> unless the name is there.
take() {
  artifact=$1
  shift
  folder=$artifacts/$artifact
  [ -d "$folder" ] && [ ! -L "$folder" ] || fail "artifact $artifact is missing"
  for entry in "$folder"/* "$folder"/.[!.]* "$folder"/..?*; do
    { [ -e "$entry" ] || [ -L "$entry" ]; } || continue
    name=${entry##*/}
    allowed=false
    for want in "$@"; do
      [ "$name" = "$want" ] && allowed=true
    done
    [ "$allowed" = true ] || fail "artifact $artifact holds an unexpected entry: $name"
  done
  for name in "$@"; do
    file=$folder/$name
    { [ -f "$file" ] && [ ! -L "$file" ]; } || fail "artifact $artifact has no regular file $name"
    { [ ! -e "$dist/$name" ] && [ ! -L "$dist/$name" ]; } || fail "$name would be collected twice"
    cp "$file" "$dist/$name"
  done
}

for target in aarch64-apple-darwin x86_64-apple-darwin aarch64-unknown-linux-musl x86_64-unknown-linux-musl; do
  take "alz-$target" "alz-$version-$target.tar.gz" "alz-$version-$target.tar.gz.sha256"
done
take alz-packages-x86_64-unknown-linux-musl \
  "alz_${version}_amd64.deb" "alz_${version}_amd64.deb.sha256" \
  "alz-$version-1.x86_64.rpm" "alz-$version-1.x86_64.rpm.sha256"
take alz-packages-aarch64-unknown-linux-musl \
  "alz_${version}_arm64.deb" "alz_${version}_arm64.deb.sha256" \
  "alz-$version-1.aarch64.rpm" "alz-$version-1.aarch64.rpm.sha256"

# Nothing else was downloaded: the six artifacts are all there is.
for entry in "$artifacts"/* "$artifacts"/.[!.]* "$artifacts"/..?*; do
  { [ -e "$entry" ] || [ -L "$entry" ]; } || continue
  case "${entry##*/}" in
    alz-aarch64-apple-darwin | alz-x86_64-apple-darwin | alz-aarch64-unknown-linux-musl | alz-x86_64-unknown-linux-musl | alz-packages-x86_64-unknown-linux-musl | alz-packages-aarch64-unknown-linux-musl) ;;
    *) fail "unexpected artifact: ${entry##*/}" ;;
  esac
done
echo "collect-release-files: 16 files from 6 artifacts in $dist"
