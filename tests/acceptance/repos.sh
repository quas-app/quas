#!/usr/bin/env bash
# Acceptance tests for F5's repository discovery, run against the `quas` CLI.
# They use only bash and git so they survive a rewrite in another language.
#
#   QUAS_BIN=path/to/quas tests/acceptance/repos.sh
set -u

QUAS_BIN=${QUAS_BIN:-"$(cd "$(dirname "$0")/../.." && pwd)/target/debug/quas"}
[ -x "$QUAS_BIN" ] || { echo "quas binary not found at $QUAS_BIN (set QUAS_BIN)" >&2; exit 2; }

export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.com
export GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.com

passed=0
failed=0

# Each test runs in a subshell, so failing exits only that test.
fail() { echo "    $*"; exit 1; }
assert_eq() { [ "$1" = "$2" ] || fail "expected [$2], got [$1]${3:+ ($3)}"; }
quas() { "$QUAS_BIN" "$@"; }

repo() { mkdir -p "$1" && git init --quiet -b main "$1" && git -C "$1" commit --quiet --allow-empty -m init; }
names() { quas repos | cut -f1 | tr '\n' ' ' | sed 's/ $//'; }

setup() {
  TMP=$(mktemp -d)
  export QUAS_REPO_ROOTS="$TMP/repos" QUAS_WORKSPACES_DIR="$TMP/workspaces"
  mkdir -p "$TMP/repos"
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

# F5-1
test_finds_repositories_up_to_three_levels_down() {
  repo "$TMP/repos/top"
  repo "$TMP/repos/owner/two"
  repo "$TMP/repos/a/b/three"
  repo "$TMP/repos/a/b/c/four"
  assert_eq "$(names)" "three top two"
}

# F5-1
test_prints_name_and_path() {
  repo "$TMP/repos/owner/api"
  assert_eq "$(quas repos)" "$(printf 'api\t%s' "$TMP/repos/owner/api")"
}

# F5-1
test_sorts_by_name_ignoring_case() {
  repo "$TMP/repos/beta"
  repo "$TMP/repos/Alpha"
  repo "$TMP/repos/gamma"
  assert_eq "$(names)" "Alpha beta gamma"
}

# F5-1
test_skips_nested_hidden_and_dependency_directories() {
  repo "$TMP/repos/app"
  repo "$TMP/repos/app/packages/inner"
  repo "$TMP/repos/.hidden/secret"
  repo "$TMP/repos/web/node_modules/dep"
  assert_eq "$(names)" "app"
}

# F5-1
test_leaves_out_workspace_worktrees() {
  repo "$TMP/repos/api"
  export QUAS_REPO_ROOTS="$TMP/repos:$TMP/workspaces"
  quas new retry "$TMP/repos/api" >/dev/null || fail "quas new failed"
  git -C "$TMP/repos/api" worktree add --quiet -b other "$TMP/repos/api-other"
  repo "$TMP/workspaces/stray"
  assert_eq "$(names)" "api"
}

# F5-1
test_searches_every_root_and_ignores_missing_ones() {
  repo "$TMP/one/api"
  repo "$TMP/two/web"
  export QUAS_REPO_ROOTS="$TMP/one:$TMP/missing:$TMP/two"
  assert_eq "$(names)" "api web"
}

# F5-1
test_json_lists_name_and_path() {
  repo "$TMP/repos/api"
  case "$(quas repos --json)" in
    *'"name": "api"'*'"path": "'"$TMP/repos/api"'"'*) ;;
    *) fail "unexpected JSON: $(quas repos --json)" ;;
  esac
  rm -rf "$TMP/repos/api"
  assert_eq "$(quas repos --json)" "[]"
}

for test in $(declare -F | awk '{print $3}' | grep '^test_'); do
  run_test "$test"
done
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
