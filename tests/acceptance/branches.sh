#!/usr/bin/env bash
# Acceptance tests for F11 (workspaces start new branches), F12 (choosing
# where they start) and F13 (removing the branches workspaces leave), run against the `quas` CLI.
# They use only bash and git so they survive a rewrite in another language.
#
#   QUAS_BIN=path/to/quas tests/acceptance/branches.sh
set -u

QUAS_BIN=${QUAS_BIN:-"$(cd "$(dirname "$0")/../.." && pwd)/target/debug/quas"}
[ -x "$QUAS_BIN" ] || { echo "quas binary not found at $QUAS_BIN (set QUAS_BIN)" >&2; exit 2; }

# Isolate git from the user's configuration.
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

passed=0
failed=0

fail() { echo "    $*"; exit 1; }
assert_eq() { [ "$1" = "$2" ] || fail "expected [$2], got [$1]${3:+ ($3)}"; }

quas() { "$QUAS_BIN" "$@"; }

# Commits at a fixed time, so "most recent first" is deterministic.
commit_at() {
  GIT_AUTHOR_DATE="@$2 +0000" GIT_COMMITTER_DATE="@$2 +0000" git -C "$1" commit --quiet --allow-empty -m "at $2"
}

# A repository named $1 cloned from a bare "remote" with one commit on main.
make_repo() {
  local name=$1
  git init --quiet --bare -b main "$TMP/remotes/$name.git"
  git init --quiet -b main "$TMP/seed/$name"
  commit_at "$TMP/seed/$name" 1000
  git -C "$TMP/seed/$name" push --quiet "$TMP/remotes/$name.git" main
  git clone --quiet "$TMP/remotes/$name.git" "$TMP/repos/$name"
}

# Pushes branch $2 of repository $1, committed at time $3, to its remote.
push_branch() {
  git -C "$TMP/seed/$1" switch --quiet -c "$2" main
  commit_at "$TMP/seed/$1" "$3"
  git -C "$TMP/seed/$1" push --quiet "$TMP/remotes/$1.git" "$2"
  git -C "$TMP/seed/$1" rev-parse HEAD
}

setup() {
  TMP=$(mktemp -d)
  export QUAS_WORKSPACES_DIR="$TMP/workspaces"
  mkdir -p "$TMP/remotes" "$TMP/seed" "$TMP/repos"
  make_repo api
  make_repo web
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

# Whether repository $1 has local branch $2.
has_branch() { git -C "$1" show-ref --verify --quiet "refs/heads/$2"; }

# F11-1
test_new_starts_new_branches_from_the_default_branch() {
  local latest
  latest=$(git -C "$TMP/seed/api" rev-parse HEAD)
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  local api="$QUAS_WORKSPACES_DIR/retry/api"
  assert_eq "$(git -C "$api" rev-parse --abbrev-ref HEAD)" "retry" "branch" || return 1
  assert_eq "$(git -C "$api" rev-parse HEAD)" "$latest" "base" || return 1
  git -C "$api" rev-parse --abbrev-ref '@{upstream}' >/dev/null 2>&1 && fail "should not track anything"
  return 0
}

# F11-2
test_new_refuses_a_branch_that_exists_locally() {
  git -C "$TMP/repos/web" branch retry
  local message
  message=$(quas new retry "$TMP/repos/api" "$TMP/repos/web" 2>&1) && fail "accepted an existing branch"
  case "$message" in
    *"web already has a branch named retry"*) ;;
    *) fail "unexpected message: $message" ;;
  esac
  [ ! -e "$QUAS_WORKSPACES_DIR/retry" ] || fail "workspace directory left behind"
  has_branch "$TMP/repos/api" retry && fail "branch created in api"
  return 0
}

# F11-2: origin is fetched first, so a branch pushed since the last fetch counts.
test_new_refuses_a_branch_that_exists_on_origin() {
  push_branch web retry 3000 >/dev/null
  local message
  message=$(quas new retry "$TMP/repos/api" "$TMP/repos/web" 2>&1) && fail "accepted a branch on origin"
  case "$message" in
    *"origin of web already has a branch named retry"*) ;;
    *) fail "unexpected message: $message" ;;
  esac
  has_branch "$TMP/repos/api" retry && fail "branch created in api"
  return 0
}

# F11-2
test_add_refuses_a_branch_that_exists_in_the_new_repository() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  git -C "$TMP/repos/web" branch retry
  quas add retry "$TMP/repos/web" 2>/dev/null && fail "accepted an existing branch"
  [ ! -e "$QUAS_WORKSPACES_DIR/retry/web" ] || fail "worktree created"
  return 0
}

# F11-2: a branch made by another workspace counts as existing.
test_another_workspace_can_start_another_branch() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  quas new login "$TMP/repos/api" >/dev/null || fail "second workspace failed"
  quas new again --branch retry "$TMP/repos/api" 2>/dev/null && fail "reused retry"
  return 0
}

# F12-1
test_branches_lists_where_a_branch_can_start_most_recent_first() {
  push_branch api release 3000 >/dev/null
  git -C "$TMP/repos/api" fetch --quiet
  git -C "$TMP/repos/api" switch --quiet -c spike
  commit_at "$TMP/repos/api" 2000
  git -C "$TMP/repos/api" switch --quiet main
  assert_eq "$(quas branches "$TMP/repos/api")" "$(printf 'release\nspike\nmain\tdefault')"
}

# F12-2: origin is fetched first, so a branch pushed since the last fetch works.
test_new_starts_from_a_chosen_branch_on_origin() {
  local pushed
  pushed=$(push_branch api release 3000)
  quas new hotfix "$TMP/repos/api@release" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  local api="$QUAS_WORKSPACES_DIR/hotfix/api"
  assert_eq "$(git -C "$api" rev-parse --abbrev-ref HEAD)" "hotfix" "branch" || return 1
  assert_eq "$(git -C "$api" rev-parse HEAD)" "$pushed" "start" || return 1
  git -C "$api" rev-parse --abbrev-ref '@{upstream}' >/dev/null 2>&1 && fail "should not track anything"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/hotfix/web" rev-parse HEAD)" "$(git -C "$TMP/seed/web" rev-parse main)" "web start"
}

# F12-2
test_new_starts_from_a_local_branch() {
  git -C "$TMP/repos/api" switch --quiet -c spike
  commit_at "$TMP/repos/api" 2000
  local spike
  spike=$(git -C "$TMP/repos/api" rev-parse HEAD)
  git -C "$TMP/repos/api" switch --quiet main
  quas new retry "$TMP/repos/api@spike" >/dev/null || fail "quas new failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/api" rev-parse HEAD)" "$spike"
}

# F12-2
test_new_refuses_an_unknown_start_and_changes_nothing() {
  local message
  message=$(quas new retry "$TMP/repos/web" "$TMP/repos/api@missing" 2>&1) && fail "accepted an unknown start"
  case "$message" in
    *"no branch missing to start from in api"*) ;;
    *) fail "unexpected message: $message" ;;
  esac
  [ ! -e "$QUAS_WORKSPACES_DIR/retry" ] || fail "workspace directory left behind"
  has_branch "$TMP/repos/web" retry && fail "branch created in web"
  return 0
}

# F12-2
test_add_starts_from_a_chosen_branch() {
  local pushed
  pushed=$(push_branch web release 3000)
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  quas add retry "$TMP/repos/web@release" >/dev/null || fail "quas add failed"
  assert_eq "$(git -C "$QUAS_WORKSPACES_DIR/retry/web" rev-parse HEAD)" "$pushed"
}

# F12-2: a directory whose name has @ is still taken whole.
test_a_directory_with_at_in_its_name_is_a_path() {
  git clone --quiet "$TMP/remotes/api.git" "$TMP/repos/api@work"
  quas new retry "$TMP/repos/api@work" >/dev/null || fail "quas new failed"
  [ -d "$QUAS_WORKSPACES_DIR/retry/api@work" ] || fail "missing worktree api@work"
}

# F13-1
test_rm_deletes_a_branch_without_commits_of_its_own() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  assert_eq "$(quas rm retry)" "" "output" || return 1
  has_branch "$TMP/repos/api" retry && fail "branch retry was kept"
  quas new retry "$TMP/repos/api" >/dev/null || fail "the name cannot be used again"
}

# F13-1: commits that were pushed are not lost by deleting the local branch.
test_rm_deletes_a_branch_whose_commits_were_pushed() {
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  commit_at "$QUAS_WORKSPACES_DIR/retry/api" 4000
  git -C "$QUAS_WORKSPACES_DIR/retry/api" push --quiet origin retry
  quas rm retry >/dev/null || fail "quas rm failed"
  has_branch "$TMP/repos/api" retry && fail "branch retry was kept"
  return 0
}

# F13-2
test_rm_keeps_a_branch_with_commits_of_its_own() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  commit_at "$QUAS_WORKSPACES_DIR/retry/api" 4000
  assert_eq "$(quas rm retry)" "kept branch retry in api: it has commits found on no other branch" "output" || return 1
  has_branch "$TMP/repos/api" retry || fail "branch retry with work was deleted"
  has_branch "$TMP/repos/web" retry && fail "empty branch in web was kept"
  return 0
}

# F13-1: removing some repositories cleans up their branches the same way,
# so they can be added back.
test_rm_with_repositories_deletes_their_branches() {
  quas new retry "$TMP/repos/api" "$TMP/repos/web" >/dev/null || fail "quas new failed"
  quas rm retry web >/dev/null || fail "quas rm retry web failed"
  has_branch "$TMP/repos/web" retry && fail "branch retry was kept in web"
  quas add retry "$TMP/repos/web" >/dev/null || fail "web cannot be added back"
}

for test in $(declare -F | awk '{print $3}' | grep '^test_'); do
  run_test "$test"
done
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
