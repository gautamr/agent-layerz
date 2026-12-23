#!/bin/sh
# Usage: test-check-changelog.sh
# Tests of check-changelog.sh and of the optional file argument of changelog-section.sh
# (TASK-181). Each test builds a small git repository in a scratch folder: a base commit, then a
# pull request commit, and runs the script on the two. Prints `ok - <name>` for each test that
# passes and exits 1 if any fails. `mise run scripts:test` runs it.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
check=$here/check-changelog.sh
section=$here/changelog-section.sh
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A repository that ignores the machine's git configuration.
GIT_CONFIG_GLOBAL=/dev/null
GIT_CONFIG_SYSTEM=/dev/null
GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
export GIT_CONFIG_GLOBAL GIT_CONFIG_SYSTEM GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL

failures=0
count=0

# new_repo <name>: a repository on the base commit, which has the source files below, a
# CHANGELOG.md with one released section, and an Unreleased section with one line. It is entered.
new_repo() {
  mkdir "$work/$1"
  cd "$work/$1"
  git init -q -b main
  mkdir -p crates/alz/src crates/alz/tests crates/alz-core/src crates/alz-test-support/src docs fixtures backlog
  echo 'fn main() {}' >crates/alz/src/main.rs
  echo 'pub fn f() {}' >crates/alz-core/src/lib.rs
  echo '[package]' >crates/alz/Cargo.toml
  echo 'pub fn t() {}' >crates/alz-test-support/src/lib.rs
  echo '# spec' >docs/LAYERING-SPEC.md
  echo 'a' >fixtures/a.txt
  echo 'a' >backlog/task.md
  cat >CHANGELOG.md <<'CL'
# Changelog

## [Unreleased]

### Added

- An older line (TASK-1).

## [0.1.0] - 2026-01-01

### Added

- The first release.
CL
  git add -A
  git commit -q -m base
  git branch pr
  git checkout -q pr
}

# commit_pr: commit what the test changed, as the pull request.
commit_pr() {
  git add -A
  git commit -q -m pr
}

# expect <name> <exit-code> [labels]: run the script on main..pr and compare its exit code.
expect() {
  count=$((count + 1))
  got=0
  PR_LABELS=${3:-} "$check" main pr >"$work/out" 2>&1 || got=$?
  if [ "$got" = "$2" ]; then
    echo "ok - $1"
  else
    echo "FAIL - $1: exit $got, wanted $2"
    sed 's/^/    /' "$work/out"
    failures=$((failures + 1))
  fi
}

# expect_text <name> <text>: the output of the last expect holds the text.
expect_text() {
  if ! grep -qF -- "$2" "$work/out"; then
    echo "FAIL - $1: the output lacks: $2"
    sed 's/^/    /' "$work/out"
    failures=$((failures + 1))
  fi
}

new_repo src_change_without_line
echo '// changed' >>crates/alz/src/main.rs
commit_pr
expect src_change_without_changelog_line_fails 1
expect_text src_change_without_changelog_line_fails 'crates/alz/src/main.rs'

new_repo cargo_toml
echo 'version = "9"' >>crates/alz-core/Cargo.toml
commit_pr
expect crate_cargo_toml_change_without_line_fails 1

new_repo new_src_file
mkdir crates/alz/src/sub
echo 'x' >crates/alz/src/sub/new.rs
commit_pr
expect new_nested_src_file_without_line_fails 1

new_repo src_tests_dir
mkdir crates/alz/src/tests
echo 'x' >crates/alz/src/tests/case.rs
commit_pr
expect src_tests_directory_is_still_source_and_fails 1

new_repo deleted_src
git rm -q crates/alz-core/src/lib.rs
commit_pr
expect deleted_src_file_without_line_fails 1

new_repo moved_src
mkdir crates/alz-io
git mv crates/alz-core/src/lib.rs crates/alz-io/lib.rs
commit_pr
expect file_moved_out_of_src_fails_on_its_old_path 1

new_repo odd_name
echo 'x' >"crates/alz/src/é.rs"
commit_pr
expect non_ascii_src_name_without_line_fails 1

new_repo src_with_line
echo '// changed' >>crates/alz/src/main.rs
sed 's/^- An older line (TASK-1)\.$/&\
- A new line (TASK-2)./' CHANGELOG.md >CHANGELOG.new && mv CHANGELOG.new CHANGELOG.md
commit_pr
expect src_change_with_unreleased_line_passes 0

new_repo line_in_released_section
echo '// changed' >>crates/alz/src/main.rs
echo '- A fix someone put in the wrong section.' >>CHANGELOG.md
commit_pr
expect line_in_a_released_section_does_not_count_and_fails 1

new_repo blank_line_only
echo '// changed' >>crates/alz/src/main.rs
sed 's/^### Added$/&\
/' CHANGELOG.md >CHANGELOG.new && mv CHANGELOG.new CHANGELOG.md
commit_pr
expect blank_line_in_unreleased_does_not_count_and_fails 1

new_repo release_commit
echo 'version = "0.2.0"' >>crates/alz/Cargo.toml
sed 's/^## \[Unreleased\]$/## [Unreleased]\
\
## [0.2.0] - 2026-02-01/' CHANGELOG.md >CHANGELOG.new && mv CHANGELOG.new CHANGELOG.md
commit_pr
expect release_commit_that_moves_the_unreleased_section_passes 0

new_repo no_changelog_file
git rm -q CHANGELOG.md
git commit -q -m 'drop the changelog on the base' --amend
git branch -f main
echo '// changed' >>crates/alz/src/main.rs
commit_pr
expect missing_changelog_counts_as_empty_and_fails 1

new_repo label
echo '// changed' >>crates/alz/src/main.rs
commit_pr
expect no_changelog_label_passes 0 no-changelog
expect no_changelog_label_among_others_passes 0 'bug,no-changelog,area:ci'
expect another_label_does_not_pass 1 'bug,area:ci'
expect label_that_only_contains_the_name_does_not_pass 1 'not-no-changelog,no-changelog-yet'
expect empty_labels_fail 1 ''

new_repo spec_only
echo 'more' >>docs/LAYERING-SPEC.md
commit_pr
expect spec_only_change_passes 0

new_repo board_only
echo 'more' >>backlog/task.md
commit_pr
expect board_only_change_passes 0

new_repo tests_only
echo '// t' >crates/alz/tests/new.rs
echo 'b' >>fixtures/a.txt
commit_pr
expect crate_tests_and_fixtures_only_pass 0

new_repo test_support
echo '// t' >>crates/alz-test-support/src/lib.rs
echo 'x' >>crates/alz-test-support/Cargo.toml
commit_pr
expect test_support_crate_passes 0

new_repo workflow_only
mkdir -p .github/workflows
echo 'name: x' >.github/workflows/x.yml
commit_pr
expect workflow_only_change_passes 0

new_repo changelog_only
echo '- A line (TASK-3).' >>CHANGELOG.md
commit_pr
expect changelog_only_change_passes 0

new_repo base_moved
git checkout -q main
echo 'more' >>docs/LAYERING-SPEC.md
echo '// base moved' >>crates/alz/src/main.rs
git commit -q -am 'base moves on'
git checkout -q pr
echo 'more' >>backlog/task.md
commit_pr
expect changes_made_only_on_the_base_after_the_branch_are_not_the_pull_requests 0

# Usage errors.
new_repo usage
count=$((count + 1))
got=0
"$check" >/dev/null 2>&1 || got=$?
if [ "$got" != 0 ]; then echo "ok - missing_arguments_fail"; else echo "FAIL - missing_arguments_fail"; failures=$((failures + 1)); fi
count=$((count + 1))
got=0
"$check" main nonexistent >/dev/null 2>&1 || got=$?
if [ "$got" = 2 ]; then echo "ok - unknown_revision_exits_2"; else echo "FAIL - unknown_revision_exits_2: exit $got"; failures=$((failures + 1)); fi

# changelog-section.sh: the file argument, and the repository's own CHANGELOG.md without it.
count=$((count + 1))
printf '## [Unreleased]\n\n- one\n\n## [1.0.0] - 2026-01-01\n\n- two\n' >"$work/cl.md"
if [ "$("$section" Unreleased "$work/cl.md")" = '- one' ] && [ "$("$section" 1.0.0 "$work/cl.md")" = '- two' ]; then
  echo "ok - changelog_section_reads_the_file_argument"
else
  echo "FAIL - changelog_section_reads_the_file_argument"
  failures=$((failures + 1))
fi
count=$((count + 1))
if [ -n "$("$section" Unreleased)" ] || [ -n "$(sed -n '/^## \[/p' "$here/../../CHANGELOG.md")" ]; then
  echo "ok - changelog_section_without_a_file_reads_the_repository_changelog"
else
  echo "FAIL - changelog_section_without_a_file_reads_the_repository_changelog"
  failures=$((failures + 1))
fi

echo "$count tests, $failures failed"
[ "$failures" = 0 ]
