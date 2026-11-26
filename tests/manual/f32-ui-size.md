# Manual checks: F32 the UI's size

Steps to verify the acceptance criteria of [F32](../../docs/requirements.md#f32-the-uis-size).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`.

## F32-1, F32-4 Larger and smaller

1. Run `tput cols` in the terminal, then press `⌥⌘=` three times and run it again.
2. Press `⌥⌘-` five times and run `tput cols` again, then press `⌥⌘0`.
3. Choose View > Bigger UI, then View > Actual UI Size.
4. Press `⌘N`, then `⌥⌘=`, then `esc`.

Expected: step 1 makes the sidebar, header, tab bars and key bar larger together, with no beep and nothing typed into the terminal, while the terminal's text keeps its size and the terminal fits the room left: fewer columns than before. Step 2 makes them smaller, down to 80%, with more columns at the same text size, then as they were. Step 3 acts as the keys. In step 4 the size does not change.

## F32-2 At other sizes

1. Press `⌥⌘=` until it stops growing.
2. Drag the sidebar's edge, then press `⌘T`, then `esc`, then `⌘N` and `esc`, then hold `⌃` and press Tab twice.

Expected: the edge follows the pointer. The new tab menu opens right below its button, the dialog fits the window, and the recent tabs list is in the middle of the window, all at the larger size.

## F32-3 Remembered

1. Press `⌥⌘=` twice and restart the sandbox.

Expected: the UI comes back at that size.
