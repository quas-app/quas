# Manual checks: F39 moving between workspaces from the sidebar

Steps to verify the acceptance criteria of [F39](../../docs/requirements.md#f39-moving-between-workspaces-from-the-sidebar).

## Setup

Run the sandbox (`scripts/sandbox.sh`). Have three workspaces, and select the first one.

## F39-1, F39-5 Focusing the sidebar

1. Look below the sidebar's list.
2. Press `⇧⌘E`, then type a letter.

Expected: step 1 shows `Move ⌘↑ ⌘↓` and `Focus ⇧⌘E`. In step 2 the first workspace is highlighted, the hint reads `Move ↑↓ Open ↵ Back esc`, and the letter reaches no terminal.

## F39-2, F39-3 Moving and choosing

1. With the sidebar focused, press `↓` three times.
2. Press `↑` once, then `↵`.

Expected: step 1 moves the highlight to the second, then the third workspace, where it stays; the first workspace stays selected and shown. Step 2 selects the second workspace, with the cursor in its terminal.

## F39-3 Going back

1. Press `⇧⌘E`, `↓`, then `esc`.
2. Press `⇧⌘E`, `↓`, then `⇧⌘E`.
3. Press `⇧⌘E`, then click the terminal.

Expected: each time the selected workspace stays as it was, and typing reaches its terminal.

## F39-1 A hidden sidebar

1. Press `⌘B` to hide the sidebar, then `⇧⌘E`.

Expected: the sidebar shows, focused, with the selected workspace highlighted.

## F39-4 Other shortcuts

1. Press `⇧⌘E`, then `⌘T`.

Expected: the new tab menu opens, and the sidebar is no longer highlighted.

## F39-1 Zoomed, or with a dialog open

1. Zoom the tab with `⇧⌘↵`, then press `⇧⌘E`.
2. Press `esc`, then `⌘T`, and with the new tab menu open press `⇧⌘E`; press `esc`.
3. Press `⇧⌘E`, then `Tab`.

Expected: in step 1 zooming ends and the sidebar is focused. In step 2 nothing happens and the menu stays. In step 3 `Tab` does nothing and reaches no terminal.

## F39-5 One workspace

1. Remove workspaces until one is left, and look below the sidebar's list.

Expected: it shows `Focus ⇧⌘E` without `Move ⌘↑ ⌘↓`.
