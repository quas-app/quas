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

Expected: the tab shown does not change while `⌃` is held. After a moment the list appears in the middle of the window: `Terminal 3`, `dev server` highlighted, then the others, most recently used first, with `Next ⌃Tab  Back ⌃⇧Tab` under them. Releasing `⌃` closes the list and shows `dev server`, now active.

## F21-1, F21-3 Two presses

1. Holding `⌃`, press Tab twice quickly.
2. Still holding `⌃`, press `⌃⇧Tab`, then Tab again.
3. Release `⌃`.

Expected: the list appears on the second press without waiting, highlighting the third tab in it, while the tab behind the list stays `Terminal 3`, where the walk started. In step 2 the highlight goes back one, then forward again, and the tab shown does not change. After step 3 the list is gone and the tab highlighted last is shown and active.

## F21-2 Status

Skip: agent status is not shown since [F25](../../docs/requirements.md#f25-no-agent-status-shown).

## F21-5 How the list looks

1. In `Claude Code`, send `Run sleep 5 with Bash, then say done`, and select `Terminal 3` at once.
2. Hold `⌃` and press Tab twice, and look at the list before releasing `⌃`.

Expected: the window behind is dimmed and the list's box stands out from it. The tabs are tiles side by side, most recently used first from the left: `Claude Code` with an orange `✱` and the others with `>_`, each name centred, and under it the working ring while `Claude Code` works, or its `●` or `✓` once it notifies. Each tile shows a small split window, the left half filled for tabs on the left and the right half for `dev server`. The tile reached has a blue edge and background. With `dev server` moved back to the left, so the window is not split, no tile shows the split window.

## F21-6 From the sidebar

1. Press `⇧⌘E`, so the sidebar has the focus, then press `⌃Tab` and release both keys.
2. Press `⇧⌘E` again, hold `⌃`, press Tab twice, and release `⌃`.

Expected: step 1 goes to the previous tab and its terminal has the focus. In step 2 the list opens and moves as from a terminal, and releasing `⌃` shows the tab highlighted, with the focus.

## F21-4 Leaving the window

1. Hold `⌃`, press Tab twice, and while the list is open, click another app with the mouse.
2. Come back to Quas.

Expected: the list closed when the window lost focus, and the tab highlighted in it is now shown and active.

3. In a terminal tab, run `sleep 3; exit`, then switch away from it, hold `⌃` and press Tab twice, keeping `⌃` held until that tab closes.

Expected: the list closes when the tab does, and the tab shown stays as it was.

## F21-1 Not with one tab

1. Close tabs with `⌘W` until one is left.
2. Hold `⌃` and press Tab twice.

Expected: nothing happens and no list appears.
