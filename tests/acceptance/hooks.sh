#!/usr/bin/env bash
# Acceptance tests for F4 (agent status hooks), run against the `quas` CLI.
# They use only bash, grep, sed and nc so they survive a rewrite in another
# language.
#
#   QUAS_BIN=path/to/quas tests/acceptance/hooks.sh
set -u

QUAS_BIN=${QUAS_BIN:-"$(cd "$(dirname "$0")/../.." && pwd)/target/debug/quas"}
[ -x "$QUAS_BIN" ] || { echo "quas binary not found at $QUAS_BIN (set QUAS_BIN)" >&2; exit 2; }

EVENTS="SessionStart UserPromptSubmit PostToolUse PermissionRequest Notification Stop StopFailure SessionEnd"

passed=0
failed=0

# Each test runs in a subshell, so failing exits only that test.
fail() { echo "    $*"; exit 1; }
assert_eq() { [ "$1" = "$2" ] || fail "expected [$2], got [$1]${3:+ ($3)}"; }
quas() { "$QUAS_BIN" "$@"; }

settings() { echo "$CLAUDE_CONFIG_DIR/settings.json"; }
count_ours() { grep -c 'quas-hook' "$(settings)" || true; }

# The hook command as installed, unescaped from JSON.
installed_command() {
  grep -m1 'quas-hook' "$(settings)" | sed -e 's/^ *"command": "//' -e 's/",\{0,1\} *$//' -e 's/\\"/"/g'
}

# Starts a listener on a Unix socket that writes what it receives to $1.out.
listen() {
  SOCK="$TMP/s.sock"
  nc -lU "$SOCK" > "$TMP/received" &
  LISTENER=$!
  for _ in $(seq 50); do [ -S "$SOCK" ] && return; sleep 0.05; done
  fail "listener did not start"
}
received() { sleep 0.3; kill "$LISTENER" 2>/dev/null; wait "$LISTENER" 2>/dev/null; cat "$TMP/received"; }

setup() {
  TMP=$(mktemp -d)
  export CLAUDE_CONFIG_DIR="$TMP/claude"
  unset QUAS_HOOK_SOCKET QUAS_TERMINAL_ID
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

# F4-1
test_install_adds_one_hook_per_event() {
  quas hook install >/dev/null || fail "install failed"
  for event in $EVENTS; do
    grep -q "\"$event\"" "$(settings)" || fail "no $event hook"
  done
  assert_eq "$(count_ours)" "8"
  grep -q '"async": true' "$(settings)" || fail "hooks are not async"
}

# F4-1
test_install_keeps_other_settings_and_hooks() {
  mkdir -p "$CLAUDE_CONFIG_DIR"
  printf '{\n  "model": "opus",\n  "hooks": {\n    "Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]\n  }\n}\n' > "$(settings)"
  quas hook install >/dev/null || fail "install failed"
  assert_eq "$(count_ours)" "8" "Quas hooks"
  grep -q '"model": "opus"' "$(settings)" || fail "lost the model setting"
  grep -q '"say done"' "$(settings)" || fail "lost the user's Stop hook"
}

# F4-1
test_install_twice_changes_nothing() {
  quas hook install >/dev/null || fail "install failed"
  cp "$(settings)" "$TMP/first"
  quas hook install >/dev/null || fail "second install failed"
  cmp -s "$TMP/first" "$(settings)" || fail "second install changed the file"
}

# F4-1
test_install_from_another_path_replaces_the_hooks() {
  quas hook install >/dev/null || fail "install failed"
  mkdir -p "$TMP/other" && cp "$QUAS_BIN" "$TMP/other/quas"
  "$TMP/other/quas" hook install >/dev/null || fail "second install failed"
  assert_eq "$(count_ours)" "8" || return 1
  installed_command | grep -q "'$TMP/other/quas'" || fail "the hooks do not run the second binary"
}

# F4-1
test_install_writes_through_a_symlink() {
  mkdir -p "$CLAUDE_CONFIG_DIR" "$TMP/dotfiles"
  echo '{}' > "$TMP/dotfiles/settings.json"
  ln -s "$TMP/dotfiles/settings.json" "$(settings)"
  quas hook install >/dev/null || fail "install failed"
  [ -L "$(settings)" ] || fail "the symlink was replaced"
  assert_eq "$(grep -c 'quas-hook' "$TMP/dotfiles/settings.json")" "8"
}

# F4-1
test_install_refuses_invalid_json() {
  mkdir -p "$CLAUDE_CONFIG_DIR"
  echo '{ not json' > "$(settings)"
  quas hook install 2>/dev/null && fail "installed into invalid JSON"
  assert_eq "$(cat "$(settings)")" "{ not json"
}

# F4-2
test_uninstall_removes_only_quas_hooks() {
  mkdir -p "$CLAUDE_CONFIG_DIR"
  printf '{"model": "opus", "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "say done"}]}]}}\n' > "$(settings)"
  quas hook install >/dev/null || fail "install failed"
  assert_eq "$(count_ours)" "8" "after install"
  quas hook uninstall >/dev/null || fail "uninstall failed"
  assert_eq "$(count_ours)" "0" "after uninstall"
  grep -q '"say done"' "$(settings)" || fail "removed the user's Stop hook"
  grep -q '"model": "opus"' "$(settings)" || fail "lost the model setting"
}

# F4-2
test_status_tells_whether_installed() {
  case "$(quas hook status)" in "not installed in"*) ;; *) fail "reported installed before install" ;; esac
  quas hook install >/dev/null || fail "install failed"
  case "$(quas hook status)" in "installed in"*) ;; *) fail "reported not installed after install" ;; esac
  quas hook uninstall >/dev/null || fail "uninstall failed"
  case "$(quas hook status)" in "not installed in"*) ;; *) fail "reported installed after uninstall" ;; esac
}

# F4-3
test_installed_command_does_nothing_outside_quas() {
  quas hook install >/dev/null || fail "install failed"
  local command output
  command=$(installed_command)
  [ -n "$command" ] || fail "could not read the installed command"
  output=$(echo '{"hook_event_name":"Stop"}' | sh -c "$command" 2>&1) || fail "command failed outside Quas"
  assert_eq "$output" ""
}

# F4-3, F4-4: the installed command reports from inside a Quas terminal
test_installed_command_reports_inside_quas() {
  quas hook install >/dev/null || fail "install failed"
  local command
  command=$(installed_command)
  listen
  echo '{"hook_event_name":"UserPromptSubmit","session_id":"s1"}' \
    | QUAS_HOOK_SOCKET="$SOCK" QUAS_TERMINAL_ID=7 sh -c "$command" || fail "command failed"
  assert_eq "$(received)" '{"terminal":"7","event":"UserPromptSubmit","session":"s1"}'
}

# F4-4
test_hook_forwards_one_message() {
  listen
  echo '{"hook_event_name":"Stop","session_id":"abc","cwd":"/x"}' \
    | QUAS_HOOK_SOCKET="$SOCK" QUAS_TERMINAL_ID=3 quas hook || fail "quas hook failed"
  assert_eq "$(received)" '{"terminal":"3","event":"Stop","session":"abc"}'
}

# F4-4
test_hook_ignores_input_that_is_not_an_event() {
  listen
  echo 'not json' | QUAS_HOOK_SOCKET="$SOCK" QUAS_TERMINAL_ID=3 quas hook || fail "failed on invalid input"
  assert_eq "$(received)" ""
}

# F4-4
test_hook_succeeds_when_the_app_is_gone() {
  echo '{"hook_event_name":"Stop"}' \
    | QUAS_HOOK_SOCKET="$TMP/missing.sock" QUAS_TERMINAL_ID=3 quas hook || fail "failed without a listener"
}

for test in $(declare -F | awk '{print $3}' | grep '^test_'); do
  run_test "$test"
done
echo "$passed passed, $failed failed"
[ "$failed" -eq 0 ]
