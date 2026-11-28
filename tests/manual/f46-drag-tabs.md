# Manual checks: F46 dragging tabs

Steps to verify the acceptance criteria of [F46](../../docs/requirements.md#f46-dragging-tabs).

## Setup

In a workspace with one group, open terminal tabs with `⌘T` until there are three, and rename them `A`, `B`, `C` with `⇧⌘R`, in that order. Run `echo b` in `B`, and switch `B` to the Korean input source.

## F46-1 Carrying and clicking

1. Click `A`, then double-click it and press Return without changing its name.
2. Press on `A` and move the pointer slowly over `B`, then over `C`, then over the terminals, without letting go.

Expected: step 1 selects `A` and renames nothing, and no tab moves. In step 2 `A` dims once the pointer moves, the pointer shows it is carrying, and a line shows where `A` would go: after `B`, then after `C`; over the terminals the half under the pointer brightens.

## F46-2 Placing in a tab bar

1. Carry `A` onto `C` and let go.
2. Carry `A` onto `C` again and let go.
3. Carry `C` onto the empty part of the bar, after the tabs, and let go.

Expected: after step 1 the tabs read `B C A`, after step 2 `B A C`, and after step 3 they stay `B A C`. Each time the tab let go of is active and shown.

## F46-3 Splitting and joining

1. Carry `B` over the right half of the terminals and let go.
2. Carry `B` onto `A` in the left tab bar and let go.
3. Carry `C` over the left half of the terminals and let go.
4. Carry `A` over the left group's terminals and let go; then carry it over its own group's terminals and let go.

Expected:

- After step 1 a right group holds `B`, still showing `b` and active with the Korean input source, the groups half and half, and the left group shows the tab used before.
- After step 2 the right group is gone and the tabs read `B A C`.
- After step 3 `C` is alone in the left group and `B A` are in the right group, showing the one used last.
- In step 4 `A` goes last in the left group, which reads `C A`, and the right group holds `B`; the second drop moves nothing.

## F46-4, F46-5 Keeping and cancelling

1. Carry `B` and let go over the sidebar; carry it again and switch to another app with `⌘Tab` before letting go.
2. Quit Quas with `⌘Q` and open it again.

Expected: in step 1 nothing moves either time. After step 2 the tabs come back in the groups and order they had.
