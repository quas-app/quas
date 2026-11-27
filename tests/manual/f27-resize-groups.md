# Manual checks: F27 resizing the tab groups

Steps to verify the acceptance criteria of [F27](../../docs/requirements.md#f27-resizing-the-tab-groups).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`.

## F27-1 Dragging

1. Drag the line between the groups far to the left, then far to the right.
2. Double-click the line.

Expected: the line follows the pointer but stops with each group at a fifth of the width. The terminals reflow as the line moves, their columns changing with it, without flickering, a Claude Code tab included; run `tput cols` in the right one to check its width. Step 2 makes the groups equal.

## F27-2, F27-3 Keys and menu

1. Look at the key bar.
2. Press `⌥⌘[` three times, then `⌥⌘]` once, then `⌥⌘\`.
3. Choose View > Move Split Left.
4. Move the right tab back with `⇧⌘←` and press `⌥⌘[`.

Expected: the key bar lists `⌥⌘[ ⌥⌘] ⌥⌘\ split`. Step 2 moves the line left three steps, back one, then to the middle, with no beep and nothing typed into the terminal. Step 3 moves it as `⌥⌘[` does. In step 4, with one group, the key bar no longer lists split and the key does nothing.

## F27-4 Remembered

1. Select another workspace and move one of its tabs to the right with `⇧⌘→`, so it has two groups too, and come back.
2. Move the line left with `⌥⌘[`, select the other workspace again, then restart the sandbox.

Expected: the other workspace's line is at the same place, and after the restart it still is.

## F27-4 A new split starts half and half

1. With two groups, move the line to the left with `⌥⌘[` twice.
2. Move the right group's tabs back with `⇧⌘←` until it is gone, then move a tab right again with `⇧⌘→`.

Expected: the new right group starts at half the width.
