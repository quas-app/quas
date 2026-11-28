# Manual checks: F29 context menus

Steps to verify the acceptance criteria of [F29](../../docs/requirements.md#f29-context-menus).

## Setup

Run the sandbox (`scripts/sandbox.sh`), create a second workspace `login` with `⌘N`, and select `retry`. Open a terminal tab with `⌘T`, `1`, so `retry` has `Claude Code` and `Terminal`, the latter active.

## F29-1 A tab

1. Right-click `Claude Code`, the inactive tab.
2. Choose Rename, type `agent`, press `↵`.
3. Right-click `agent` and choose Move to Right Group; then right-click it again.
4. Right-click `Terminal` and choose Zoom, then press `⇧⌘↵`.
5. Right-click `agent` and choose Close.

Expected: step 1 shows Rename `⇧⌘R`, Move to Right Group `⌥⌘→` (F29-9, F29-10), Zoom `⇧⌘↵` and Close `⌘W`, with no Reload or Inspect Element. Each item acts on the tab clicked: `Claude Code` is renamed, moves to the right group, where its menu offers Move to Left Group; `Terminal` fills the window; `agent` closes.

## F29-2 A workspace

1. Right-click `login` in the sidebar.
2. Choose Open in Finder.
3. Right-click `login` again, choose Copy Path, and paste in the terminal with `⌘V`.
4. Right-click `login` and choose Add Repositories…, then press `esc`.

Expected: step 1 selects `login` and shows the five items, with `⇧⌘A`, `⇧⌘⌫` and `⌘⌫` next to Add Repositories…, Remove Repositories… and Remove Workspace…. Step 2 opens its directory in Finder. Step 3 pastes its full path. Step 4 opens the dialog of `⇧⌘A` for `login`.

## F29-3 A terminal

1. In the terminal, run `echo hello`, select `hello` with the mouse, right-click it and choose Copy.
2. Right-click the terminal and choose Paste.
3. Right-click and choose Select All, then Copy from the menu again.

Expected: Copy shows only with a selection. Step 2 types `hello` at the prompt. Step 3 selects the whole terminal and copies it.

## F29-4 The tab bar

1. Right-click the empty part of the tab bar, right of the tabs.
2. Choose New Claude Code.

Expected: the menu lists New Terminal and New Claude Code; a Claude Code tab opens in that group.

## F29-5 Elsewhere

1. Right-click the header, the empty part of the sidebar and the key bar.
2. Press `⌘N` and right-click the name field.

Expected: step 1 opens no menu at all. Step 2 opens the text field's menu, with Cut, Copy and Paste.

## F29-5, F29-6 Drawing and keys

1. Right-click `Terminal`, the tab.
2. Point at Zoom, then move away from the menu.
3. Press `↓` until Close is highlighted, then `↑` once, then `↵`.

Expected: the menu has the look of the new tab menu, with `⇧⌘↵`, `⌘=`, `⌘-`, `⌘0` and `⌘W` at the right of their items, as bright as the keys of the key bar (F29-9). Step 2 highlights Zoom, and moving away clears the highlight. In step 3 the highlight skips the separator, and `↵` zooms `Terminal`; press `⇧⌘↵` to restore.

## F29-6 Near the edges

1. Make the window small, then right-click the terminal near its bottom right corner.

Expected: the whole menu shows inside the window, to the left of and above the pointer.

## F29-7 Closing

1. Right-click the terminal, then press `esc` and type a letter.
2. Right-click the terminal, then click the header.
3. Right-click the terminal, then switch to another app with `⌘Tab` and back.
4. Right-click the terminal, then right-click a tab.
5. Right-click the terminal, then press `⌘T`.

Expected: step 1 closes the menu, and the letter reaches the terminal. Steps 2 and 3 close it. Step 4 closes it and opens the tab's menu. Step 5 closes it and opens the new tab menu.
