# Manual checks: F38 changes in each repository

Steps to verify the acceptance criteria of [F38](../../docs/requirements.md#f38-changes-in-each-repository).

## Setup

Run a fresh sandbox (`scripts/sandbox.sh "$(mktemp -d)"`) and select `retry`, which starts with `api-server`. Add `admin-web` to it with `⇧⌘A`. Open the terminal in `api-server` from `⌘T`.

## F38-1, F38-2 From a terminal

1. Look at the header.
2. Run `echo a > new.txt`, then `echo b >> README.md` if it exists or `touch b.txt`, then `git add new.txt`.
3. Run `git commit -qm test`.

Expected: step 1 shows `unpushed` after each repository: workspaces start new branches. After each command in step 2 the counts change right after the prompt comes back: `?1`, then more, then `+1` for the staged file. After step 3 the staged count is gone.

## F38-2 From an agent

1. In the Claude Code tab, ask it to create a file `hello.txt` in `admin-web`.

Expected: `admin-web` shows `?1` as soon as Claude Code has written the file, before it ends its turn.

## F38-3 No lock

`cargo test --workspace` checks that reading a real worktree takes no lock. To see it in the app:

1. In the terminal, run `for i in $(seq 1 2000); do git add -A && git reset -q; done`, and while it runs click another app and back a few times.

Expected: no "index.lock" error.
