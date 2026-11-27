# Manual checks: F19 key bar

Steps to verify the acceptance criteria of [F19](../../docs/requirements.md#f19-key-bar).

## Setup

Run the sandbox (`scripts/sandbox.sh`) with a second workspace, `login`, created with `⌘N`. Select `retry`, which starts with a Claude Code tab.

## F19-1, F19-2 What the bar lists

1. Look at the bottom of the window.
2. Open a terminal tab with `⌘T` `↵`.
3. Press `⌘⇧→`.
4. Select `Claude Code` with `⇧⌘[`.
5. Hide the sidebar with `⌘B`, then show it again.
6. Close tabs with `⌘W` until none is left.
7. Make the window narrow.

Expected:

- In step 1 the bar runs along the bottom of the workspace, not under the sidebar, and reads `⌘T new tab  ⇧⌘R rename  ⌘W close  ⌘/ hide`, keys bright and words dim.
- After step 2 `⇧⌘[ ] tabs  ⌃Tab recent  ⇧⌘→ to right` appear after `⌘W close`.
- After step 3, with the right group focused, `⇧⌘← to left` replaces `⇧⌘→ to right`; after step 4 `⇧⌘→ to right` is back.
- In step 5 the bar takes the window's width while the sidebar is hidden.
- After step 6 only `⌘T new tab` is left of the tab entries.
- In step 7 the bar stays one line and the last entries are cut.

## F19-3 Hiding the bar

1. Run `tput lines` in a terminal tab, press `⌘/`, and run `tput lines` again.
2. Quit Quas and start it again.
3. Choose View > Toggle Key Bar.

Expected: step 1 hides the bar and the second number is larger. The bar stays hidden after step 2, and step 3 shows it again.

## F19-4 Each area keeps its keys

Expected: the tab bars end with their `+ ⌘T` button. The sidebar still shows `width ⌘[ ⌘] ⌘\` and `hide ⌘B` at its top and `move ⌘↑ ⌘↓` below the workspaces.
