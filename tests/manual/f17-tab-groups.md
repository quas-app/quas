# Manual checks: F17 tab groups

Steps to verify the acceptance criteria of [F17](../../docs/requirements.md#f17-tab-groups).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab. Open two terminal tabs with `⌘T` `↵` twice and run `echo one` in `Terminal` and `echo two` in `Terminal 2`.

## F17-1, F17-2 Moving tabs between groups

1. With `Terminal 2` active, press `⌘⇧→`.
2. Press `⌘⇧←`.
3. Press `⌘⇧→` again, then press `⌘⌥←` twice to select `Claude Code` and press `⌘⇧→`.

Expected:

- After step 1 a right group appears with `Terminal 2`, still showing `two` and focused, its tab underlined brightly. The left group shows `Terminal`, the tab used before, with a dim underline. Each group has half the width, and both terminals fit it.
- After step 2 the right group is gone, and `Terminal 2` is back in the left group, active.
- After step 3 the right group holds `Terminal 2` and `Claude Code`, showing `Claude Code`, and the left group holds `Terminal`.

## F17-3 Opening and closing

1. With the right group focused, press `⌘T` `↵`.
2. Click the `+` of the left group and press `↵`.
3. Press `⌘W` until the left group is empty.

Expected: step 1 opens a terminal in the right group, step 2 in the left group. In step 3 each close activates a neighbor in the left group; when the last one closes, the right group's tabs take the whole width as a single group, its shown tab active.

## F17-4 Moving through tabs

1. Make two groups again, with two tabs each, and select the left group's first tab.
2. Press `⌘⌥→` four times.
3. Press `⌃Tab` once.
4. Click in the terminal of the unfocused group, and type `pwd`.

Expected: step 2 visits the left group's tabs, then the right group's, then wraps to the left group's first, each time focusing the tab's group. Step 3 returns to the tab used before, in whichever group. In step 4 the clicked group gets the focus and `pwd` runs there.

## F17-6 The keys on screen

1. With a single group of two or more tabs, look at the end of the tab bar.
2. Press `⌘⇧→`, then select a tab of the left group with `⌘⌥←`.
3. Close tabs until one is left.

Expected: step 1 shows `to right ⌘⇧→` before `tabs ⌘⌥← ⌘⌥→ ⌃Tab`. In step 2 the right group's bar shows `to left ⌘⇧←` while it is focused, and the left group's bar `to right ⌘⇧→` once it is; only the focused group shows one. With one tab left, neither shows.

## F17-5 Input sources and status

1. Switch to Korean in a tab of the left group and keep English in the right group's tab. Move between them with `⌘⌥←` `⌘⌥→`, typing a letter each time.
2. With the Korean input source, press `⌘⇧→` and `⌘⇧←`.
3. In a Claude Code tab in the right group, ask something that needs a permission, then focus the left group.

Expected: in step 1 each tab gets its own source back. In step 2 the keys act as with English and nothing is typed. In step 3 the Claude Code tab's dot and the workspace's dot show needs input.
