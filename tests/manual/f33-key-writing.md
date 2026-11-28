# Manual checks: F33 one way of writing keys

Steps to verify the acceptance criteria of [F33](../../docs/requirements.md#f33-one-way-of-writing-keys).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`.

## F33-1 to F33-3 Everywhere a key shows

1. Read the sidebar, the header's buttons and the key bar.
2. Press `⌘T` and read the menu's last line; press `esc`.
3. Hold `⌃` and press Tab twice; read the list's last line.
4. Press `⌘N` and read the dialog's footer; press `esc`.
5. Hover a tab and read its tooltip.

Expected: each hint reads what it does, then its key, starting with a capital: `Width ⌘[ ⌘] ⌘\`, `Hide ⌘B`, `Move ⌘↑ ⌘↓`, `Add repositories ⇧⌘A`, `New tab ⌘T`, `Move ↑↓ Open ↵`, `Next ⌃Tab Back ⌃⇧Tab`, `Move ↑↓ Open → Choose ↵ Up ⌫`, `Double-click to rename (⇧⌘R)`. No modifier is written `⌘⇧`.

## F33-7 No `esc`

1. Press `⌘T` and read the menu's last line; press `esc`.
2. Press `⌘N` and read the dialog's buttons; hover its close button; press `esc`.
3. Press `⇧⌘E` and read the sidebar's hint; press `esc`.
4. Right-click a tab and read the menu; press `esc`.

Expected: no hint, button or tooltip shows `esc`: the Cancel button reads `Cancel`, the close button's tooltip `Close`. Each `esc` still closes what is open, or gives focus back to the terminal.
