# Manual checks: F18 renaming tabs

Steps to verify the acceptance criteria of [F18](../../docs/requirements.md#f18-renaming-tabs). `npm test` covers the naming rules.

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab. Open two terminal tabs with `⌘T` `↵` twice, so the tabs read `Claude Code`, `Terminal` and `Terminal 2`.

## F18-1, F18-2 Renaming

1. With `Terminal 2` active, press `⌘⇧R`, type `dev server`, press `↵`, then type `pwd` and `↵`.
2. Double-click `Terminal`, type `review`, press `esc`.
3. Double-click `Terminal` again, delete the text, press `↵`, then click in the terminal.
4. Select `dev server` (click it, or `⌘⌥→`), press `⌘⇧R`, type `  logs  `, and click in the terminal.

Expected:

- In step 1 an input replaces the title with `Terminal 2` selected; afterwards the tab reads `dev server`, and `pwd` runs in its terminal.
- In step 2 the tab becomes active, and `esc` leaves it named `Terminal`.
- In step 3 `↵` leaves the input open, and the click keeps `Terminal`.
- In step 4 the tab reads `logs`, without the spaces.

## F18-3 Keys go to the input

1. Press `⌘⇧R`, switch to Korean, type `한글`, press `⌘T`, then `↵`.

Expected: `한글` composes in the input, `⌘T` opens no menu, and `↵` names the tab `한글`.

## F18-4 Names stay

1. Move `logs` to the right group with `⌘⇧→` and back with `⌘⇧←`.
2. Open a terminal tab with `⌘T` `↵`.

Expected: the tab is still `logs`. The new tab is `Terminal 2`, since `logs` does not use a number.
