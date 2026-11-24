# Manual checks: F15 moving between tabs with arrows

Steps to verify the acceptance criteria of [F15](../../docs/requirements.md#f15-moving-between-tabs-with-arrows).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab. Press `⌘T` then `1` twice, so there are three tabs: `Claude Code`, `Terminal` and `Terminal 2`, the last one selected.

## F15-1 Next and previous

1. Press `⌘⌥→`.
2. Press `⌘⌥←` twice.
3. Press `⌃Tab` once.

Expected: the end of the tab bar shows `⌘⌥←` `⌘⌥→` `⌃Tab`; with a single tab it shows nothing. Step 1 wraps around to `Claude Code`. Step 2 goes to `Terminal 2`, then `Terminal`, with the cursor in it each time. Step 3 returns to `Terminal 2`, the tab used before.

## F15-1 Input sources follow

1. In `Terminal`, switch to Korean; in `Terminal 2`, switch to English.
2. Press `⌘⌥←` and `⌘⌥→`, typing a letter after each.

Expected: each tab gets its own input source back, as with `⌘⇧[` `⌘⇧]`.

## F15-2 Any input source, nothing typed

1. With Korean selected in a terminal, press `⌘⌥→` and `⌘⌥←`.

Expected: the tabs change as with English, and nothing is typed into any terminal.

## F15-4 Selected tab in view

1. Make the window narrow and open terminals with `⌘T` then `1` until the tab bar scrolls.
2. Press `⌘⌥→` until the selection wraps to the first tab, then `⌘⌥←` once.
3. Press `⌃Tab` once.
4. Click a tab that is fully in view next to the selected one.

Expected: each time, the selected tab is fully visible: each new tab in step 1, the first tab when it wraps, the last one on `⌘⌥←`, and back on `⌃Tab` (`⌘⇧[` `⌘⇧]` behave like `⌘⌥←` `⌘⌥→`). In step 4 the bar does not scroll.
