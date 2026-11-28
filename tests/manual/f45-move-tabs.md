# Manual checks: F45 moving tabs with keys

Steps to verify the acceptance criteria of [F45](../../docs/requirements.md#f45-moving-tabs-with-keys).

## Setup

In a workspace with one group, open terminal tabs with `⌘T` until there are three, and rename them `A`, `B`, `C` with `⇧⌘R`, in that order. Run `echo a` in `A`, and type `한` in `B` with the Korean input source, without pressing Return.

## F45-1, F45-2, F45-3, F45-6 Moving one place at a time

1. Select `A` and press `⇧⌘→` four times, looking at the tab bars after each press.
2. Press `⇧⌘←` twice.
3. Press `⇧⌘←` twice more.
4. Press `⇧⌘→`.

Expected:

- In step 1 the left group reads `B A C`, then `B C A`; the third press makes a right group holding `A`, while the left group shows the tab used before; the fourth does nothing. `A` stays active and still shows `a`.
- In step 2 the first press puts `A` back into the left group as its last tab and the right group disappears; the second makes it `B A C`.
- In step 3 the first press makes it `A B C`. The second leaves `A` alone in the left group, active, and moves `B C` into a new right group showing the one used last, the groups half and half (F45-6).
- In step 4 they are back as one group, `A B C`, with `A` active.

## F45-4 Input sources and restarts

1. Select `B`, which switches to Korean, and press `⇧⌘→`.
2. Quit Quas with `⌘Q` and open it again.

Expected: in step 1 the order is `A C B`, nothing is typed and `B` still shows `한`. After step 2 the tabs come back as `A C B`.

## F45-5 Key bar and context menu

1. Look at the key bar, then move a tab to the right group and look again.
2. Right-click a tab of the left group.

Expected: in step 1 the bar lists `Move ⇧⌘← →` after `Recent ⌃Tab`, in either group, and no `To right` or `To left`. In step 2 the menu has `Move to Right Group` `⌥⌘→`, which moves the tab into the right group at once.

## F45-7 Straight to the other group

1. With the tabs `A C B` in one group, select `A` and press `⌥⌘→`.
2. Press `⌥⌘→` again, then `⌥⌘←`.

Expected: in step 1 `A` goes straight into a new right group, the left group reading `C B`. In step 2 the first press does nothing, and `⌥⌘←` puts `A` back as the last of the left group, `C B A`, the right group gone.

3. Select `B` and press `⌥⌘←`; then right-click `A` in the right group.
4. Press `⌥⌘→`, then right-click `C`.

Expected: in step 3 `B` stays alone in the left group and `C A` move into a new right group, whose `A` offers only Move to Left Group. After step 4 the tabs are one group again, `B C A`, and `C` offers both Move to Left Group `⌥⌘←` and Move to Right Group `⌥⌘→`.
