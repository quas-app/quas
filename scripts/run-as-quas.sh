#!/usr/bin/env bash
# Runs Quas from the checkout given, in place of the Quas running from
# source now: `npm run tauri dev`, which rebuilds and restarts Quas as its
# code changes, so Quas can be developed in Quas.
#
#   scripts/run-as-quas.sh <checkout> <previous checkout> <pid of Quas>
#
# Development builds of Quas run it from a workspace's context menu (Run
# This as Quas, D1 in docs/development.md) and quit. Once that Quas has
# quit, this stops the `tauri dev` serving port 1420, if any, builds
# <checkout> and starts `npm run tauri dev` in it, detached from this
# shell. If <checkout> fails to build, it starts the Quas of <previous
# checkout> again instead. Its output goes to
# <checkout>/target/run-as-quas.log.
set -euo pipefail

# Until the checkout's log is open, errors such as a bad path go here, as
# Quas has already quit and nothing else would show them.
exec >>"${TMPDIR:-/tmp}/quas-run-as-quas.log" 2>&1
checkout=$(cd "${1:?usage: run-as-quas.sh <checkout> <previous checkout> <pid of Quas>}" && pwd)
previous=${2:?}
quas=${3:?}
log="$checkout/target/run-as-quas.log"
mkdir -p "$checkout/target"
exec >>"$log" 2>&1
echo "== $(date) run as Quas from $checkout"
# Compiler lines without progress bars, which only clutter a log.
export CARGO_TERM_PROGRESS_WHEN=never

# Let Quas keep its tabs and quit first; stopping tauri dev ends it at once.
for _ in $(seq 1 150); do
  kill -0 "$quas" 2>/dev/null || break
  sleep 0.2
done

# The current `tauri dev`: the process group of whatever serves Vite's port.
# A test Quas (D2) serves another port, and starts the next one alike.
port=${QUAS_DEV_PORT:-1420}
vite=$(lsof -nP -tiTCP:"$port" -sTCP:LISTEN | head -1 || true)
if [ -n "$vite" ]; then
  # Vite may be ending by itself as Quas quits.
  group=$(ps -o pgid= -p "$vite" 2>/dev/null | tr -d ' ' || true)
  if [ -n "$group" ]; then
    echo "stopping tauri dev in process group $group"
    kill -TERM -- "-$group" 2>/dev/null || true
    for _ in $(seq 1 50); do
      lsof -nP -tiTCP:"$port" -sTCP:LISTEN >/dev/null 2>&1 || break
      sleep 0.2
    done
  fi
fi

start() {
  echo "starting tauri dev in $1"
  cd "$1"
  nohup npm run tauri dev ${QUAS_TAURI_CONFIG:+-- --config "$QUAS_TAURI_CONFIG"} </dev/null >>"$log" 2>&1 &
  disown
}

# Build before starting, to know whether it builds at all.
if (cd "$checkout" && { [ -d node_modules ] || npm install; } && cargo build -p quas-app); then
  start "$checkout"
else
  echo "$checkout did not build; running Quas from $previous again"
  start "$previous"
fi
