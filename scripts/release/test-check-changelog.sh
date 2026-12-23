#!/bin/sh
# Usage: test-check-changelog.sh
# Tests of check-changelog.sh and of the optional file argument of changelog-section.sh
# (TASK-181). Each test builds a small git repository in a scratch folder: a base commit, then a
# pull request commit, and runs the script on the two. Prints `ok - <name>` for each test that
# passes and exits 1 if any fails. Exit codes are asserted exactly. `mise run scripts:test` runs it.
set -eu
here=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
check=$here/check-changelog.sh
section=$here/changelog-section.sh
notes=$here/release-notes.sh
repo_changelog=$here/../../CHANGELOG.md
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# A repository that ignores the machine's git configuration.
GIT_CONFIG_GLOBAL=/dev/null
GIT_CONFIG_SYSTEM=/dev/null
GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.invalid
GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.invalid
export GIT_CONFIG_GLOBAL GIT_CONFIG_SYSTEM GIT_AUTHOR_NAME GIT_AUTHOR_EMAIL GIT_COMMITTER_NAME GIT_COMMITTER_EMAIL
unset NO_CHANGELOG

failures=0
count=0

pass() {
  echo "ok - $1"
}

fail() {
  echo "FAIL - $1${2:+: $2}"
  failures=$((failures + 1))
}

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

# add_unreleased_line: put a new line under Unreleased in CHANGELOG.md.
add_unreleased_line() {
  sed 's/^- An older line (TASK-1)\.$/&\
- '"$1"'/' CHANGELOG.md >CHANGELOG.new && mv CHANGELOG.new CHANGELOG.md
}

# check_exit <name> <want> <command...>: run the command and compare its exit code exactly.
check_exit() {
  name=$1
  want=$2
  shift 2
  count=$((count + 1))
  got=0
  "$@" >"$work/out" 2>&1 || got=$?
  if [ "$got" = "$want" ]; then
    pass "$name"
  else
    fail "$name" "exit $got, wanted $want"
    sed 's/^/    /' "$work/out"
  fi
}

# expect <name> <exit-code> [no-changelog-value]: run the script on main and pr.
expect() {
  check_exit "$1" "$2" env "NO_CHANGELOG=${3:-}" "$check" main pr
}

# expect_text <name> <text>: the output of the last check holds the text.
expect_text() {
  if ! grep -qF -- "$2" "$work/out"; then
    fail "$1" "the output lacks: $2"
    sed 's/^/    /' "$work/out"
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

new_repo release_candidate_bump
echo 'version = "0.7.0-rc.1"' >>crates/alz/Cargo.toml
commit_pr
expect release_candidate_bump_without_label_fails 1
expect release_candidate_bump_with_label_passes 0 true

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
add_unreleased_line 'A new line (TASK-2).'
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

# The label arrives as NO_CHANGELOG, which the workflow sets to true or false.
new_repo label
echo '// changed' >>crates/alz/src/main.rs
commit_pr
expect no_changelog_label_passes 0 true
expect no_changelog_false_fails 1 false
expect no_changelog_empty_fails 1 ''
expect no_changelog_other_text_fails 1 'yes'
expect no_changelog_wrong_case_fails 1 TRUE
expect no_changelog_with_a_glob_or_comma_fails 1 '*,true'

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

new_repo root_manifest_and_lock
echo 'dep = "2"' >>Cargo.toml
echo 'lock' >Cargo.lock
commit_pr
expect root_cargo_toml_and_lock_pass 0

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

# The base carries a line of its own (another pull request's). It is not this pull request's.
new_repo base_with_its_own_line
git checkout -q main
add_unreleased_line 'A line from another pull request (TASK-9).'
git commit -q -am 'another pull request adds a line'
git checkout -q pr
echo '// changed' >>crates/alz/src/main.rs
commit_pr
expect base_with_its_own_line_not_merged_still_fails 1
git merge -q -m 'merge the base' main
expect pull_request_that_merged_a_base_with_its_own_line_still_fails 1
# The commit GitHub checks out: the base is its first parent, the pull request its second.
git checkout -q -b merge main
git merge -q --no-ff -m 'merge ref' pr
check_exit merge_commit_parents_with_the_base_line_still_fail 1 env NO_CHANGELOG= "$check" 'HEAD^1' 'HEAD^2'
git checkout -q pr
add_unreleased_line 'The pull request line (TASK-10).'
git commit -q -am 'the pull request adds its line'
git checkout -q -b merge2 main
git merge -q --no-ff -m 'merge ref' pr
check_exit merge_commit_parents_with_a_line_of_its_own_pass 0 env NO_CHANGELOG= "$check" 'HEAD^1' 'HEAD^2'

# Usage and errors: exit 2, never taken for a change.
new_repo errors
echo '// changed' >>crates/alz/src/main.rs
commit_pr
check_exit no_arguments_exit_2 2 "$check"
check_exit one_argument_exit_2 2 "$check" main
check_exit three_arguments_exit_2 2 "$check" main pr extra
check_exit unknown_revision_exit_2 2 "$check" main nonexistent
check_exit not_a_merge_commit_second_parent_exit_2 2 "$check" 'pr^1' 'pr^2'
mkdir "$work/stub"
cp "$check" "$work/stub/check-changelog.sh"
printf '#!/bin/sh\nexit 1\n' >"$work/stub/changelog-section.sh"
chmod +x "$work/stub/check-changelog.sh" "$work/stub/changelog-section.sh"
check_exit failing_changelog_section_exit_2 2 "$work/stub/check-changelog.sh" main pr

# changelog-section.sh: the file argument, and the repository's own CHANGELOG.md without it.
count=$((count + 1))
printf '## [Unreleased]\n\n- one\n\n## [1.0.0] - 2026-01-01\n\n- two\n' >"$work/cl.md"
if [ "$("$section" Unreleased "$work/cl.md")" = '- one' ] && [ "$("$section" 1.0.0 "$work/cl.md")" = '- two' ]; then
  pass changelog_section_reads_the_file_argument
else
  fail changelog_section_reads_the_file_argument
fi

# 0.6.0 is a released section of the repository's CHANGELOG.md, so it never changes.
count=$((count + 1))
without_file=$("$section" 0.6.0)
with_file=$("$section" 0.6.0 "$repo_changelog")
if [ -n "$without_file" ] && [ "$without_file" = "$with_file" ]; then
  pass changelog_section_without_a_file_equals_the_repository_changelog_as_file
else
  fail changelog_section_without_a_file_equals_the_repository_changelog_as_file "empty or different"
fi
count=$((count + 1))
release_notes=$("$notes" 0.6.0)
case $release_notes in
  "$without_file"*) pass release_notes_start_with_the_changelog_section ;;
  *) fail release_notes_start_with_the_changelog_section ;;
esac

echo "$count tests, $failures failed"
[ "$failures" = 0 ]
