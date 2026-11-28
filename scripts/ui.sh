#!/usr/bin/env bash
# Points, clicks, types and takes screenshots in one process's window, and
# nowhere else (D2-5 in docs/development.md), for checking a Quas by hand
# or by an agent. Needs Accessibility and Screen Recording for the terminal.
#
#   scripts/ui.sh check                          whether those permissions are there
#   scripts/ui.sh window <pid>                   id x y width height, in points
#   scripts/ui.sh click <pid> left|right <x> <y>   at a point of the window
#   scripts/ui.sh key <pid> <key code> [command] [shift] [option] [control]
#   scripts/ui.sh type <pid> <text>              \n in it presses Return
#   scripts/ui.sh shot <pid> <file>              a screenshot of the window
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
helper="$root/target/ui"
source="$root/scripts/ui/ui.swift"
if [ ! "$helper" -nt "$source" ]; then
  mkdir -p "$root/target"
  swiftc -O -o "$helper" "$source"
fi

case "${1:-}" in
  check | window | click | key | type) exec "$helper" "$@" ;;
  shot)
    [ $# -eq 3 ] || { echo "usage: shot <pid> <file>" >&2; exit 2; }
    read -r id _ <<<"$("$helper" window "$2")"
    screencapture -x -o -l "$id" "$3"
    ;;
  *) echo "usage: see the top of $0" >&2; exit 2 ;;
esac
