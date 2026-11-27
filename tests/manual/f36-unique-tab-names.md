# Manual checks: F36 unique tab names within a workspace

Steps to verify the acceptance criteria of [F36](../../docs/requirements.md#f36-unique-tab-names-within-a-workspace).

## Setup

Run the sandbox (`scripts/sandbox.sh`), create a second workspace `login` with `⌘N`, and select `retry`. Open two workspace terminals with `⌘T`, so `retry` has `Claude Code`, `Terminal` and `Terminal 2`.

## F36-1, F36-2 Renaming to a taken name

1. Rename `Terminal` to `server` with `⇧⌘R`.
2. Rename `Terminal 2` and type `server`, then press `↵`.
3. Press `esc`.
4. Rename `server` and press `↵` without changing it.
5. Rename `server`, delete the text and press `↵`, then `esc`.

Expected: in step 2 the input turns red with "Another tab is named server" under it, and `↵` leaves it open. Step 3 keeps `Terminal 2`. Step 4 keeps `server`. In step 5 `↵` leaves the input open without a message, and `esc` keeps `server`.

## F36-3 A new tab's title

1. Rename `server` to `api-server`, then open the terminal in `api-server` from `⌘T`.

Expected: the new tab is `api-server 2`.

## F36-1 Other workspaces

1. Select `login`, open a workspace terminal and rename it `server`.

Expected: it stays `server`, though `retry` has a `server` too.
