# Manual checks: F28 zooming a tab

Steps to verify the acceptance criteria of [F28](../../docs/requirements.md#f28-zooming-a-tab).

## Setup

Run the sandbox (`scripts/sandbox.sh`), create a second workspace `login` with `⌘N`, and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`.

## F28-1, F28-2 Zooming and back

1. Press `⇧⌘↵`.
2. Run `tput cols` and type a few letters.
3. Press `⇧⌘↵` again.

Expected: before step 1 the key bar lists `⇧⌘↵ zoom`. Step 1 leaves only the terminal, filling the window above the key bar, which starts with `retry › Terminal` and lists the keys that work zoomed, ending with `⇧⌘↵ restore`. Step 2 prints the window's width in columns and types where the cursor was. Step 3 brings back the sidebar, header, both groups and the key bar as they were.

## F28-3 Moving while zoomed

1. Press `⇧⌘↵`, then `⌃Tab`, then `⇧⌘[`.
2. Press `⌘2`, then `⌘1`.

Expected: each tab reached, in either group, fills the window. `⌘2` shows `login`'s tab zoomed, `⌘1` `retry`'s.

## F28-4 What ends zooming

1. Zoomed, press `⌘T`, then `esc`.
2. Zoom again and press `⌘N`, then `esc`.
3. Zoom again and close the tab with `⌘W`.
4. Choose View > Zoom Tab, then quit and restart the sandbox.

Expected: steps 1 to 3 each bring the layout back. After the restart the layout is normal.
