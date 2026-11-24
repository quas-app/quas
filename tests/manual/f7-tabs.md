# Manual checks: F7 tabs

Steps to verify the acceptance criteria of [F7](../../docs/requirements.md#f7-tabs).

## Setup

```sh
scripts/sandbox.sh
```

Select `retry` (`⌘1`).

## F7-1, F7-2 Opening and closing tabs

1. Expected right away: one tab, "Terminal", active.
2. Open two terminals with `⌘T` then `1` (`⌘T` alone before [F16](f16-new-tab-menu.md)). In each tab, run `echo $QUAS_TERMINAL_ID`.
3. Press `⌘W`.

Expected: after step 2 there are "Terminal", "Terminal 2" and "Terminal 3", the last one active and underlined, each printing a different id. After step 3 "Terminal 3" is gone, "Terminal 2" is active, and the window stays open.

## F7-3 Program exit and no tabs

1. In the active tab, run `exit`.
2. Close the remaining tab with its ×.
3. Press `⌘T` then `1`.

Expected: `exit` closes its tab. With no tabs, the workspace shows the "No tabs open" message. `⌘T` then `1` opens "Terminal": with no tab open under that title, it needs no number.

## F7-4 Moving through the bar

With three tabs open, press `⌘⇧[` and `⌘⇧]` a few times, and click a tab.

Expected: the active tab moves left and right through the bar, wrapping at both ends, and a click activates the clicked tab.

## F7-5 Recently used tabs

1. Open tabs until there are three, A, B and C from left to right, and activate them in the order A, B, C by clicking.
2. Press `⌃Tab` once and release `⌃`. Repeat twice, running `echo $QUAS_TERMINAL_ID` after each.
3. Hold `⌃` and press `Tab` twice, then release.
4. Press `⌃⇧Tab` once.

Expected:

- Step 2 goes to B, then C, then B: single presses alternate between the last two tabs.
- Step 3 goes two back, to A.
- Step 4 goes to the least recently used tab, C.
- No tab character or completion appears in any terminal.

## F7-6 Status per tab

With the hooks installed (see `tests/manual/f4-agent-status.md`), run an agent in one tab and leave another tab idle.

Expected: only the agent's tab shows a status dot, and the sidebar and header show the agent's status. When one tab needs input and another is working, the sidebar shows "Needs input".

## F7-7 Input sources

Switch to the Korean 2-Set input source and repeat `⌘T` then `1`, `⌘W`, `⌘1` and `⌘N`.

Expected: they all work as with an English input source.
