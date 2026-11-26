# Manual checks: F31 a terminal's font size

Steps to verify the acceptance criteria of [F31](../../docs/requirements.md#f31-a-terminals-font-size).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`, so Claude Code is on the left and the terminal on the right, active.

## F31-1 Bigger, smaller, back

1. Look at the key bar, then press `⌘=` three times and run `tput cols`.
2. Press `⌘-` once, then `⌘0`, and run `tput cols` again.
3. Hold `⌘-` until the text stops shrinking.

Expected: the key bar lists `⌘= ⌘- ⌘0 font size`. Step 1 makes only the terminal's text larger, Claude Code's stays, and `tput cols` prints fewer columns than before. Step 2 makes it one step smaller, then as it was, with the first number of columns again. Step 3 stops at the smallest size, 8 points.

## F31-2 Kept across restarts

1. Press `⌘=` twice in the terminal, and `⌘-` once in Claude Code.
2. Quit Quas with `⌘Q` and run the sandbox again.

Expected: each tab comes back at its size: the terminal larger, Claude Code smaller.

## F31-3 Menus

1. Choose View > Bigger Text, then View > Actual Size.
2. Right-click Claude Code's terminal and choose Actual Size.
3. Press `⌘N` and, with the dialog open, press `⌘=`.

Expected: the View menu items act as their keys on the active tab. Step 2 sets Claude Code back to 13 points from its menu. In step 3 nothing changes size.
