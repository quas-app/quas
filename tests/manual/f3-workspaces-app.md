# Manual checks: F3 workspaces in the app

Steps to verify the acceptance criteria of [F3](../../docs/requirements.md#f3-workspaces-in-the-app). Checks marked *regression* guard bugs that were found and fixed.

## Setup

Use throwaway repositories and a separate workspaces directory, so your own workspaces are untouched. Run everything in one shell, so the app sees `QUAS_WORKSPACES_DIR`:

```sh
export QUAS_WORKSPACES_DIR=$(mktemp -d)/workspaces
R=$(mktemp -d)
for r in api-server admin-web shared-schema; do
  git init -q -b main "$R/$r" && git -C "$R/$r" commit -q --allow-empty -m init
done
cargo build -p quas-cli
target/debug/quas new login --branch fix/login "$R/shared-schema"
target/debug/quas new webhook-retry "$R/api-server" "$R/admin-web"
npm run tauri dev
```

Keep a second shell with the same `QUAS_WORKSPACES_DIR` and `R` for F3-6.

## F3-1 Layout

Expected: the window matches the layout diagram in the requirements: a sidebar on the left, and the selected entry's header above its terminal on the right.

## F3-2 Sidebar

Expected: the sidebar lists `login ⌘1` and `webhook-retry ⌘2`, in the order they were created.

## F3-3 Terminal directory and header

1. Press `⌘2` and run `pwd`.
2. Press `⌘1` and run `pwd`.

Expected:

- In `webhook-retry`, `pwd` prints `$QUAS_WORKSPACES_DIR/webhook-retry`, and the header shows `admin-web (webhook-retry)` and `api-server (webhook-retry)`.
- In `login`, `pwd` prints `$QUAS_WORKSPACES_DIR/login`, and the header shows `shared-schema (fix/login)`.

## F3-4 Terminals keep running

1. In `login`, run `echo marker`.
2. Press `⌘2`, then `⌘1`.

Expected: `login` still shows `echo marker` and its output.

## F3-5 Shortcuts and focus

1. From `login`, press `⌘↓` and run `pwd`. Then press `⌘↑` and run `pwd`.
2. Switch to another app, then click Quas's title bar and type `echo back` without clicking the terminal.
3. Click an empty part of the sidebar, then type `echo still`.
4. Click the `webhook-retry` entry, then type `pwd`.

Expected:

- Below the list, the sidebar shows `move ⌘↑ ⌘↓` (F3-7); with a single workspace it shows nothing.
- `⌘↓` selects `webhook-retry` and `⌘↑` returns to `login`. Each `pwd` matches the selected entry.
- In steps 2 to 4 the typed text goes straight into the selected terminal.

*Regression:* clicking an empty part of the sidebar used to take focus from the terminal, so typing went nowhere. Before F1's fix, a terminal also stayed unfocused when the app started in the background.

## F3-6 Changes made with the CLI

1. Select `webhook-retry` and note the number of shells: `pgrep -P $(pgrep -f target/debug/quas-app) | wc -l`.
2. In the second shell, run `target/debug/quas rm webhook-retry` and `target/debug/quas new search-reindex "$R/api-server"`.
3. Click Quas's title bar to make the window active.
4. Count the shells again.

Expected: `webhook-retry` disappears, `search-reindex` appears at the bottom, the first workspace (`login`) is selected, and there is one shell fewer than in step 1.

5. Run `target/debug/quas rm search-reindex` and make the window active again.

Expected: with only `login` left, the `move ⌘↑ ⌘↓` hint is gone.
