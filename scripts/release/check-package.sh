#!/bin/sh
# Usage: check-package.sh <package.deb|package.rpm> <version>
# Install one release package with the system's own tool (apt for a .deb, dnf for an .rpm), prove
# that it is what decision-54 says, run the installed alz, and remove the package again
# (TASK-179). It changes the machine it runs on: run it on a throwaway runner or in a container,
# as root or as a user who may use sudo. The release workflow runs the .deb on the Ubuntu runner of
# the package's architecture and the .rpm in a Fedora container.
#
# What it checks:
#   - the package metadata: name alz, the version, no dependency, git recommended, and no install
#     script of any kind;
#   - the package holds exactly /usr/bin/alz, /usr/share/doc/alz/LICENSE and .../README.md;
#   - the installed `alz --version` prints "alz <version>", and alz is on PATH at /usr/bin/alz;
#   - after removal, the package, the binary and the documents are gone.
set -eu
package=${1:?usage: check-package.sh <package.deb|package.rpm> <version>}
version=${2:?missing version}

fail() { echo "check-package: $*" >&2; exit 1; }
as_root() { if [ "$(id -u)" -eq 0 ]; then "$@"; else sudo "$@"; fi; }

case "$version" in
  '' | *[!A-Za-z0-9.+-]*) fail "version may contain only letters, digits, '.', '+' and '-'" ;;
esac
[ -f "$package" ] || fail "$package is not a file"
# apt reads a local file only when the name has a path in it; an absolute one also lets dnf and
# the user _apt find it.
package=$(CDPATH='' cd -- "$(dirname -- "$package")" && pwd)/$(basename -- "$package")

# nfpm writes a pre-release 0.7.0-rc.1 as 0.7.0~rc.1, so it sorts before 0.7.0 (both formats).
package_version=$(printf '%s' "$version" | sed 's/-/~/')
expected_files='/usr/bin/alz
/usr/share/doc/alz/LICENSE
/usr/share/doc/alz/README.md'

expect_equal() { # <what> <expected> <actual>
  [ "$2" = "$3" ] || fail "$1: expected '$2', got '$3'"
}

# The installed binary: where it is, and that it is the version of the release.
check_installed() {
  on_path=$(command -v alz) || fail "alz is not on PATH after the install"
  expect_equal "alz on PATH" /usr/bin/alz "$on_path"
  output=$(alz --version)
  echo "$output"
  expect_equal "alz --version" "alz $version" "$output"
  [ -f /usr/share/doc/alz/LICENSE ] || fail "/usr/share/doc/alz/LICENSE is missing"
  [ -f /usr/share/doc/alz/README.md ] || fail "/usr/share/doc/alz/README.md is missing"
}

check_removed() {
  if command -v alz >/dev/null 2>&1; then fail "alz is still on PATH after the removal"; fi
  [ ! -e /usr/bin/alz ] || fail "/usr/bin/alz is still there after the removal"
  [ ! -e /usr/share/doc/alz/LICENSE ] || fail "/usr/share/doc/alz/LICENSE is still there after the removal"
  [ ! -e /usr/share/doc/alz/README.md ] || fail "/usr/share/doc/alz/README.md is still there after the removal"
  [ ! -e /usr/share/doc/alz ] || fail "/usr/share/doc/alz is still there after the removal"
}

check_deb() {
  command -v dpkg-deb >/dev/null 2>&1 || fail "dpkg-deb is missing: this is not a Debian or Ubuntu machine"
  field() { dpkg-deb --field "$package" "$1"; }
  expect_equal "Package" alz "$(field Package)"
  expect_equal "Version" "$package_version-1" "$(field Version)"
  expect_equal "Architecture" "$(dpkg --print-architecture)" "$(field Architecture)"
  expect_equal "Depends" "" "$(field Depends)"
  expect_equal "Pre-Depends" "" "$(field Pre-Depends)"
  expect_equal "Recommends" git "$(field Recommends)"
  # No maintainer script: the control archive holds `control` and `md5sums` and nothing else.
  control_files=$(dpkg-deb --ctrl-tarfile "$package" | tar -t | sed 's|^\./||' | sed '/^$/d' | LC_ALL=C sort)
  expect_equal "control archive" "control
md5sums" "$control_files"
  files=$(dpkg-deb --fsys-tarfile "$package" | tar -t | sed 's|^\./|/|' | grep -v '/$' | LC_ALL=C sort)
  expect_equal "package files" "$expected_files" "$files"

  echo "== apt-get install"
  as_root env DEBIAN_FRONTEND=noninteractive apt-get install -y "$package"
  check_installed
  installed=$(dpkg-query -W -f='${Version}' alz)
  expect_equal "installed version" "$package_version-1" "$installed"

  echo "== apt-get remove"
  as_root env DEBIAN_FRONTEND=noninteractive apt-get remove -y alz
  status=$(dpkg-query -W -f='${Status}' alz 2>/dev/null || true)
  case "$status" in
    *'install ok installed'*) fail "dpkg still lists alz as installed after the removal" ;;
  esac
  check_removed
}

check_rpm() {
  command -v rpm >/dev/null 2>&1 || fail "rpm is missing: this is not a Fedora or RHEL machine"
  query() { rpm -qp --queryformat "$1" "$package"; }
  expect_equal "name" alz "$(query '%{NAME}')"
  expect_equal "version" "$package_version" "$(query '%{VERSION}')"
  expect_equal "release" 1 "$(query '%{RELEASE}')"
  expect_equal "architecture" "$(uname -m)" "$(query '%{ARCH}')"
  # Requires: only rpm's own feature markers, no package and no file.
  requires=$(rpm -qpR "$package" | grep -v '^rpmlib(' || true)
  expect_equal "Requires" "" "$requires"
  expect_equal "Recommends" git "$(rpm -qp --recommends "$package")"
  # No scriptlet (%pre, %post, %preun, %postun, triggers, verify): rpm prints nothing.
  expect_equal "scriptlets" "" "$(rpm -qp --scripts "$package")"
  # rpm lists the documents folder the package owns beside the three files.
  listed=$(rpm -qpl "$package" | LC_ALL=C sort)
  expect_equal "package files" "$expected_files" "$(printf '%s\n' "$listed" | grep -v '^/usr/share/doc/alz$')"
  printf '%s\n' "$listed" | grep -qx '/usr/share/doc/alz' || fail "the package does not own /usr/share/doc/alz"

  echo "== dnf install"
  as_root dnf install -y "$package"
  check_installed
  expect_equal "installed version" "$package_version-1" "$(rpm -q --queryformat '%{VERSION}-%{RELEASE}' alz)"

  echo "== dnf remove"
  as_root dnf remove -y alz
  if rpm -q alz >/dev/null 2>&1; then fail "rpm still lists alz as installed after the removal"; fi
  check_removed
}

case "$package" in
  *.deb) check_deb ;;
  *.rpm) check_rpm ;;
  *) fail "$package is neither a .deb nor an .rpm" ;;
esac
echo "check-package: $(basename -- "$package") installs, runs as alz $version and removes cleanly"
