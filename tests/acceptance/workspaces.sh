#!/usr/bin/env bash
# Acceptance tests for F2 (workspaces), run against the `quas` CLI.
# They use only bash and git so they survive a rewrite in another language.
#
#   QUAS_BIN=path/to/quas tests/acceptance/workspaces.sh
set -u

QUAS_BIN=${QUAS_BIN:-"$(cd "$(dirname "$0")/../.." && pwd)/target/debug/quas"}
[ -x "$QUAS_BIN" ] || { echo "quas binary not found at $QUAS_BIN (set QUAS_BIN)" >&2; exit 2; }

# Isolate git from the user's configuration.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

passed=0
failed=0

# Each test runs in a subshell, so failing exits only that test.
fail() { echo "    $*"; exit 1; }
assert_eq() { [ "$1" = "$2" ] || fail "expected [$2], got [$1]${3:+ ($3)}"; }
assert_dir() { [ -d "$1" ] || fail "missing directory $1"; }
assert_missing() { [ ! -e "$1" ] || fail "should not exist: $1"; }

quas() { "$QUAS_BIN" "$@"; }

# A repository named $1 cloned from a bare "remote" with one commit on main.
make_repo() {
  local name=$1
  git init --quiet --bare -b main "$TMP/remotes/$name.git"
  git init --quiet -b main "$TMP/seed/$name"
  git -C "$TMP/seed/$name" commit --quiet --allow-empty -m "init $name"
  git -C "$TMP/seed/$name" push --quiet "$TMP/remotes/$name.git" main
  git clone --quiet "$TMP/remotes/$name.git" "$TMP/repos/$name"
}

# Pushes a new commit to the remote of $1 without updating the local clone.
advance_remote() {
  git -C "$TMP/seed/$1" commit --quiet --allow-empty -m "later"
  git -C "$TMP/seed/$1" push --quiet "$TMP/remotes/$1.git" main
  git -C "$TMP/seed/$1" rev-parse HEAD
}

setup() {
  TMP=$(mktemp -d)
  export QUAS_WORKSPACES_DIR="$TMP/workspaces"
  mkdir -p "$TMP/remotes" "$TMP/seed" "$TMP/repos"
  make_repo api
  make_repo web
  git init --quiet -b main "$TMP/repos/local"
  git -C "$TMP/repos/local" commit --quiet --allow-empty -m "local only"
}

run_test() {
  local name=$1
  setup
  if (cd "$TMP" && "$name") >"$TMP/test.log" 2>&1; then
    passed=$((passed + 1)); echo "ok   $name"
  else
    failed=$((failed + 1)); echo "FAIL $name"; sed 's/^/  /' "$TMP/test.log"
  fi
  rm -rf "$TMP"
}

# F2-1, F2-2
test_new_creates_a_worktree_per_repo_on_one_branch() {
  local latest
  latest=$(advance_remote api)
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  for repo in api web; do
    assert_dir "$QUAS_WORKSPACES_DIR/retry/$repo" || return 1
    assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/$repo" rev-parse --abbrev-ref HEAD)" "retry" "$repo branch" || return 1
  done
  # Starts from the remote's latest default branch, not the stale local clone.
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/api" rev-parse HEAD)" "$latest" "api base"
}

# F2-1
test_new_without_origin_starts_from_head() {
  quas new solo "$TMP/repos/local" >/dev/null || fail "quas new failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/solo/local" rev-parse HEAD)" "$(git -C "$TMP/repos/local" rev-parse HEAD)"
}

# F2-1
test_new_reuses_an_existing_branch() {
  git -C "$TMP/repos/api" branch retry
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/api" rev-parse --abbrev-ref HEAD)" "retry"
}

# F2-1: output is the workspace directory
test_new_prints_the_workspace_directory() {
  assert_eq "$(quas new retry "$TMP/repos/api")" "$QUAS_WORKSPACES_DIR/retry"
}

# F2-3
test_new_rejects_invalid_and_existing_names() {
  quas new "Bad Name" "$TMP/repos/api" 2>/dev/null && fail "accepted an invalid name"
  assert_missing "$QUAS_WORKSPACES_DIR/Bad Name" || return 1
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  quas new retry "$TMP/repos/web" 2>/dev/null && fail "accepted an existing name"
  assert_missing "$QUAS_WORKSPACES_DIR/retry/web"
}

# F2-4
test_new_rejects_bad_repositories_before_changing_anything() {
  mkdir -p "$TMP/other/api" "$TMP/plain"
  git init --quiet -b main "$TMP/other/api"
  git -C "$TMP/other/api" commit --quiet --allow-empty -m "other"
  quas new dup "$TMP/repos/api" "$TMP/other/api" 2>/dev/null && fail "accepted two repositories named api"
  quas new plain "$TMP/repos/api" "$TMP/plain" 2>/dev/null && fail "accepted a directory outside git"
  assert_missing "$QUAS_WORKSPACES_DIR/dup" || return 1
  assert_missing "$QUAS_WORKSPACES_DIR/plain" || return 1
  assert_eq "$(git -C "$TMP/repos/api" branch --list 'retry')" ""
}

# F2-5
test_new_rolls_back_when_a_worktree_fails() {
  # web's branch is already checked out elsewhere, so its worktree fails.
  git -C "$TMP/repos/web" worktree add --quiet -b retry "$TMP/elsewhere"
  quas new retry "$TMP/repos/api" "$TMP/repos/web" 2>/dev/null && fail "quas new should fail"
  assert_missing "$QUAS_WORKSPACES_DIR/retry" || return 1
  assert_eq "$(git -C "$TMP/repos/api" branch --list 'retry')" "" "api branch left behind" || return 1
  assert_eq "$(git -C "$TMP/repos/api" worktree list | wc -l | tr -d ' ')" "1" "api worktree left behind"
}

# F2-6
test_add_puts_more_repositories_in_a_workspace() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  quas add retry "$TMP/repos/web" >/dev/null || fail "quas add failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/web" rev-parse --abbrev-ref HEAD)" "retry" || return 1
  quas add retry "$TMP/repos/api" 2>/dev/null && fail "added api twice"
  quas add missing "$TMP/repos/local" 2>/dev/null && fail "added to a missing workspace"
  return 0
}

# F2-7
test_list_shows_workspaces_and_their_repositories() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  quas new solo "$TMP/repos/local" >/dev/null || fail "quas new failed"
  assert_eq "$(quas list)" "$(printf 'retry\tapi, web\nsolo\tlocal')" || return 1
  local json
  json=$(quas list --json) || fail "quas list --json failed"
  case "$json" in
    *'"name": "retry"'*'"branch": "retry"'*) ;;
    *) fail "unexpected JSON: $json" ;;
  esac
}

# F2-7
test_list_shows_workspaces_in_the_order_they_were_created() {
  quas new zeta "$TMP/repos/api" >/dev/null || fail "quas new zeta failed"
  quas new alpha "$TMP/repos/web" >/dev/null || fail "quas new alpha failed"
  quas new mid "$TMP/repos/local" >/dev/null || fail "quas new mid failed"
  assert_eq "$(quas list | cut -f1 | tr '\n' ' ')" "zeta alpha mid "
}

# F2-7
test_list_is_empty_without_workspaces() {
  assert_eq "$(quas list)" "" || return 1
  assert_eq "$(quas list --json)" "[]"
}

# F2-8
test_rm_refuses_uncommitted_changes_unless_forced() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  echo change > "$QUAS_WORKSPACES_DIR/retry/web/file.txt"
  quas rm retry 2>/dev/null && fail "removed a workspace with uncommitted changes"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api" || return 1
  assert_dir "$QUAS_WORKSPACES_DIR/retry/web" || return 1
  quas rm --force retry || fail "quas rm --force failed"
  assert_missing "$QUAS_WORKSPACES_DIR/retry" || return 1
  # Branches are kept.
  assert_eq "$(git -C "$TMP/repos/web" branch --list retry | tr -d ' *')" "retry"
}

# F2-8
test_rm_removes_a_clean_workspace() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api"
  quas rm retry || fail "quas rm failed"
  assert_missing "$QUAS_WORKSPACES_DIR/retry" || return 1
  assert_eq "$(git -C "$TMP/repos/api" worktree list | wc -l | tr -d ' ')" "1"
}

# F2-8
test_rm_refuses_other_entries_unless_forced() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  echo note > "$QUAS_WORKSPACES_DIR/retry/notes.txt"
  quas rm retry 2>/dev/null && fail "removed a workspace holding other entries"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api" || return 1
  quas rm --force retry || fail "quas rm --force failed"
  assert_missing "$QUAS_WORKSPACES_DIR/retry"
}

# F2-8
test_rm_removes_ds_store() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  touch "$QUAS_WORKSPACES_DIR/retry/.DS_Store"
  quas rm retry || fail "quas rm failed"
  assert_missing "$QUAS_WORKSPACES_DIR/retry"
}

# F2-2
test_relative_workspaces_dir_is_taken_from_the_current_directory() {
  QUAS_WORKSPACES_DIR=rel quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  assert_dir "$TMP/rel/retry/api" || return 1
  assert_missing "$TMP/repos/api/rel"
}

# F2-1
test_new_uses_the_branch_given_with_branch() {
  quas new login --branch fix/login "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  for repo in api web; do
    assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/login/$repo" rev-parse --abbrev-ref HEAD)" "fix/login" "$repo branch"
  done
}

# F2-4
test_new_rejects_an_invalid_branch_before_changing_anything() {
  quas new login --branch "bad..branch" "$TMP/repos/api" 2>/dev/null && fail "accepted an invalid branch"
  assert_missing "$QUAS_WORKSPACES_DIR/login"
}

# F2-6
test_add_uses_the_branch_the_workspace_shares() {
  quas new login --branch fix/login "$TMP/repos/api" >/dev/null || fail "quas new failed"
  quas add login "$TMP/repos/web" >/dev/null || fail "quas add failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/login/web" rev-parse --abbrev-ref HEAD)" "fix/login"
}

# F2-6
test_add_needs_branch_when_worktrees_differ() {
  quas new mixed "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  git -C "$QUAS_WORKSPACES_DIR/mixed/web" switch --quiet -c other
  quas add mixed "$TMP/repos/local" 2>/dev/null && fail "picked a branch when worktrees differ"
  assert_missing "$QUAS_WORKSPACES_DIR/mixed/local"
  quas add mixed --branch mixed "$TMP/repos/local" >/dev/null || fail "quas add --branch failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/mixed/local" rev-parse --abbrev-ref HEAD)" "mixed"
}

# F6-6
test_rm_with_repositories_removes_only_those() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" "$TMP/repos/local" >/dev/null || fail "quas new failed"
  quas rm retry web local || fail "quas rm retry web local failed"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api"
  assert_missing "$QUAS_WORKSPACES_DIR/retry/web"
  assert_missing "$QUAS_WORKSPACES_DIR/retry/local"
  assert_eq "$(quas list)" "$(printf 'retry\tapi')"
  # The branch stays in the repository, and its worktree is gone.
  assert_eq "$(git -C "$TMP/repos/web" branch --list retry | tr -d ' *')" "retry"
  assert_eq "$(git -C "$TMP/repos/web" worktree list | wc -l | tr -d ' ')" "1"
}

# F6-6
test_rm_with_repositories_refuses_uncommitted_changes_unless_forced() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  echo change > "$QUAS_WORKSPACES_DIR/retry/web/file.txt"
  quas rm retry web 2>/dev/null && fail "removed a repository with uncommitted changes"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/web"
  quas rm --force retry web || fail "quas rm --force retry web failed"
  assert_missing "$QUAS_WORKSPACES_DIR/retry/web"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api"
}

# F6-6
test_rm_with_repositories_refuses_unknown_names_and_emptying() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  quas rm retry web nope 2>/dev/null; assert_eq "$?" "1" "unknown repository"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/web"
  quas rm retry api web 2>/dev/null; assert_eq "$?" "1" "every repository"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/api"
  assert_dir "$QUAS_WORKSPACES_DIR/retry/web"
}

# F2-9
test_errors_exit_1_and_usage_errors_exit_2() {
  quas rm missing 2>/dev/null; assert_eq "$?" "1" "error" || return 1
  quas new 2>/dev/null; assert_eq "$?" "2" "usage" || return 1
  quas frobnicate 2>/dev/null; assert_eq "$?" "2" "unknown command"
}

for test in $(declare -F | awk '{print $3}' | grep '^test_'); do
  run_test "$test"
done
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
