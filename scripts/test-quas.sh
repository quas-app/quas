#!/usr/bin/env bash
# Runs a second Quas from this checkout, beside the Quas in use, for testing
# it (D2 in docs/development.md): `npm run tauri dev` with Vite on its own
# port, its own identifier, so its own store and kept screens, and its own
# sandbox of workspaces, so its own sockets.
#
#   scripts/test-quas.sh start     in the background; log in target/test-quas.log
#   scripts/test-quas.sh status    the test Quas's process id, if it runs
#   scripts/test-quas.sh stop      its tauri dev and everything it started
#
# QUAS_TEST_PORT (1430) and QUAS_TEST_SANDBOX (~/quas-test) change the
# port and the sandbox.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
port=${QUAS_TEST_PORT:-1430}
sandbox=${QUAS_TEST_SANDBOX:-"$HOME/quas-test"}
log="$root/target/test-quas.log"
mkdir -p "$root/target"

# The process group this script started last, kept until it is gone: Vite
# takes a moment to listen on the port.
started="${TMPDIR:-/tmp}/quas-test-$port.group"

# The process group of the tauri dev serving the test port, if any: the one
# started last while it runs, or the one listening, as one Run This as Quas
# started.
group() {
  local group vite
  group=$(cat "$started" 2>/dev/null || true)
  # Its leader, which leads it from just after it starts.
  if [ -n "$group" ] && kill -0 "$group" 2>/dev/null; then
    echo "$group"
    return 0
  fi
  vite=$(lsof -nP -tiTCP:"$port" -sTCP:LISTEN 2>/dev/null | head -1 || true)
  [ -n "$vite" ] && ps -o pgid= -p "$vite" 2>/dev/null | tr -d ' '
  return 0
}

case "${1:-}" in
  start)
    if [ -n "$(group)" ]; then
      echo "a test Quas already runs on port $port" >&2
      exit 1
    fi
    mkdir -p "$sandbox"
    sandbox=$(cd "$sandbox" && pwd)
    repos="$sandbox/repos"
    export QUAS_WORKSPACES_DIR="$sandbox/workspaces"
    cd "$root"
    cargo build --quiet -p quas-cli
    if [ ! -d "$repos" ]; then
      for repo in api-server admin-web shared-schema docs-site; do
        git init --quiet -b main "$repos/$repo"
        git -C "$repos/$repo" -c user.name=sandbox -c user.email=sandbox@example.com \
          commit --quiet --allow-empty -m "init $repo"
      done
      "$root/target/debug/quas" new retry "$repos/api-server" >/dev/null
    fi
    # Kept for Run This as Quas (D2-4), which starts the next one alike.
    export QUAS_DEV_PORT="$port"
    export QUAS_TAURI_CONFIG="{\"identifier\":\"io.github.quas-app.quas.test\",\"productName\":\"Quas Test\",\"build\":{\"devUrl\":\"http://127.0.0.1:$port\",\"beforeDevCommand\":\"npm run dev -- --port $port --strictPort\"}}"
    echo "== $(date) test Quas from $root, sandbox $sandbox" >>"$log"
    # Started from an agent's shell, its agents would take themselves for
    # that agent's children, as no tab of the Quas in use does (D2-1).
    for variable in $(compgen -e | grep '^CLAUDE' || true); do unset "$variable"; done
    # A session of its own, so it outlives this shell and stops as a group.
    nohup python3 -c 'import os, sys; os.setsid(); os.execvp(sys.argv[1], sys.argv[1:])' \
      npm run tauri dev -- --config "$QUAS_TAURI_CONFIG" </dev/null >>"$log" 2>&1 &
    # It leads a session of its own, so its process id is its group's.
    echo $! >"$started"
    echo "starting the test Quas; log: $log"
    ;;
  status)
    group=$(group)
    [ -n "$group" ] && pgrep -g "$group" -f 'target/debug/quas-app$' || true
    ;;
  stop)
    group=$(group)
    if [ -n "$group" ]; then
      kill -TERM -- "-$group" 2>/dev/null || true
      for _ in $(seq 1 50); do
        [ -z "$(group)" ] && break
        sleep 0.2
      done
    fi
    ;;
  *)
    echo "usage: scripts/test-quas.sh start|status|stop" >&2
    exit 2
    ;;
esac
