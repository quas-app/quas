# Manual checks: F40 opening context menus from the keyboard

Steps to verify the acceptance criteria of [F40](../../docs/requirements.md#f40-opening-context-menus-from-the-keyboard). On a Mac keyboard whose top row controls the system, press `fn` with `F10`.

## Setup

Run the sandbox (`scripts/sandbox.sh`). Have two workspaces, `retry` selected, with a terminal tab active.

## F40-1, F40-2 A terminal

1. Type `echo hi` without pressing `↵`, then press `⇧F10`.
2. Press `↓` until Bigger Text is highlighted, then `↵`.
3. Press `⇧F10`, then `⇧F10` again, and type a letter.

Expected: step 1 opens the terminal's menu at the cursor, after `hi`, with its first item highlighted, and types nothing. Step 2 makes the text bigger (`⌘0` sets it back). In step 3 the menu opens and closes, and the letter reaches the terminal.

## F40-1 The sidebar

1. Press `⇧⌘E`, then `↓` to highlight the second workspace, then `⇧F10`.
2. Press `esc`.
3. Press `⇧F10`, choose Copy Path with `↓` and `↵`, then press `esc` and paste with `⌘V`.

Expected: step 1 selects the second workspace and opens its menu below its entry. Step 2 closes the menu, the sidebar still focused with the second workspace highlighted. In step 3 the sidebar is focused again after Copy Path, and `esc` then `⌘V` pastes the path in the second workspace's terminal.

## F40-3 Nothing to open

1. Press `⌘T`, then `⇧F10`.
2. Close every tab of a workspace with `⌘W`, then press `⇧F10`.

Expected: nothing opens either time.

## F40-4 Hints

1. Look at the key bar with a tab open, then press `⇧⌘↵` to zoom and look again.
2. Press `⇧⌘E`.

Expected: the key bar lists `Menu ⇧F10` before `Font size ⌘= ⌘- ⌘0`, zoomed too. Step 2's hint reads `Move ↑↓ Open ↵ Menu ⇧F10 Back esc`.
