#!/usr/bin/env bash
# Runs the app against throwaway repositories, so your own workspaces and
# repositories stay untouched.
#
#   scripts/sandbox.sh          the sandbox in ~/quas-sandbox
#   scripts/sandbox.sh <dir>    the sandbox in <dir>
#
# The sandbox is created on first use and reused afterwards, so its
# workspaces and Claude Code's trust in them carry over between runs. Delete
# the directory to start over.
#
# The sandbox has four repositories and one workspace, "retry". Agent status
# hooks are not installed into your Claude Code settings; run
# `quas hook install` yourself if you want them.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
sandbox=${1:-"$HOME/quas-sandbox"}
mkdir -p "$sandbox"
sandbox=$(cd "$sandbox" && pwd)

repos="$sandbox/repos"
export QUAS_WORKSPACES_DIR="$sandbox/workspaces"

cd "$root"
cargo build --quiet -p quas-cli
quas="$root/target/debug/quas"

if [ ! -d "$repos" ]; then
  for repo in api-server admin-web shared-schema docs-site; do
    git init --quiet -b main "$repos/$repo"
    git -C "$repos/$repo" -c user.name=sandbox -c user.email=sandbox@example.com \
      commit --quiet --allow-empty -m "init $repo"
  done
  "$quas" new retry "$repos/api-server" >/dev/null
fi

cat <<EOF
Sandbox: $sandbox
  repositories  $repos
  workspaces    $QUAS_WORKSPACES_DIR

In another shell, use the CLI on the same sandbox with:
  export QUAS_WORKSPACES_DIR="$QUAS_WORKSPACES_DIR"
  $quas list

Starting the app. Stop it with Ctrl-C; the sandbox stays until you delete it.
EOF

exec npm run tauri dev
