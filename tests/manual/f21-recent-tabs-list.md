# Manual checks: F21 recent tabs list

Steps to verify the acceptance criteria of [F21](../../docs/requirements.md#f21-recent-tabs-list) that need the app. `src/lib/switcher.test.ts` covers when the list opens and what it highlights.

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab. Press `⌘T` and choose Terminal, three times, so there are `Claude Code`, `Terminal`, `Terminal 2` and `Terminal 3`, the last one active. Rename `Terminal 2` to `dev server` with `⌘⇧R`, then select it and move it to the right with `⌘⇧→`. Select `Terminal 3` again.

## F21-1 A quick ⌃Tab shows no list

1. Press `⌃Tab` and release both keys at once.
2. Press `⌃Tab` again the same way.

Expected: step 1 goes to `dev server`, step 2 back to `Terminal 3`, and no list appears either time.

## F21-1 Holding ⌃

1. Press `⌃Tab`, release Tab, and keep holding `⌃` for a second.
2. Release `⌃`.

Expected: `dev server` becomes active right away and, after a moment, the list appears in the middle of the window: `Terminal 3`, `dev server` highlighted and marked `right`, then the others, most recently used first, with `⌃Tab next  ⌃⇧Tab back` under them. Releasing `⌃` closes the list and leaves `dev server` active.

## F21-1, F21-3 Two presses

1. Holding `⌃`, press Tab twice quickly.
2. Still holding `⌃`, press `⌃⇧Tab`, then Tab again.
3. Release `⌃`.

Expected: the list appears on the second press without waiting, highlighting the third tab in it, which is also shown. In step 2 the highlight goes back one, then forward again, and each tab highlighted is the one shown. After step 3 the list is gone and the tab highlighted last is active.

## F21-2 Status

1. In `Claude Code`, send a prompt, and while it works hold `⌃` and press Tab.

Expected: the `Claude Code` row has the same status dot as its tab.

## F21-4 Leaving the window

1. Hold `⌃`, press Tab twice, and while the list is open, click another app with the mouse.
2. Come back to Quas.

Expected: the list closed when the window lost focus, and the tab reached stays active.

3. In a terminal tab, run `sleep 3; exit`, then switch away from it, hold `⌃` and press Tab twice, keeping `⌃` held until that tab closes.

Expected: the list closes when the tab does, and the tab reached stays active.

## F21-1 Not with one tab

1. Close tabs with `⌘W` until one is left.
2. Hold `⌃` and press Tab twice.

Expected: nothing happens and no list appears.
