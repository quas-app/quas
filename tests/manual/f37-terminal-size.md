# Manual checks: F37 a terminal's size while it changes

Steps to verify the acceptance criteria of [F37](../../docs/requirements.md#f37-a-terminals-size-while-it-changes).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T` and move it to the right with `⇧⌘→`.

## F37-1, F37-2 Changing sizes

1. Open another terminal tab and watch it open.
2. Drag the line between the groups slowly, and stop.
3. Press `⌘=` in the right terminal, then `⇧⌘↵`, then `⇧⌘↵` again.
4. Run `tput cols; tput lines` once the size has faded.

Expected: step 1 shows no size. In step 2 both terminals show their columns and rows, changing with the line, and the sizes fade a moment after it stops. Step 3 shows the size at each change; on the `⌘=` press the left terminal, whose size does not change, shows none. Step 4 prints the numbers last shown.

## F37-3 Out of the way

1. While a size shows, click in the terminal and type.

Expected: the click and the letters reach the terminal.
