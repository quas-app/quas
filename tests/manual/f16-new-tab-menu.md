# Manual checks: F16 choosing a new tab from a menu

Steps to verify the acceptance criteria of [F16](../../docs/requirements.md#f16-choosing-a-new-tab-from-a-menu).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. It starts with a Claude Code tab.

## F16-1, F16-2 Opening tabs

1. Press `⌘T`.
2. Press `↵`.
3. Press `⌘T`, `↓`, `↵`.
4. Press `⌘T`, then `1`.
5. Click the `+ ⌘T` button and click "Claude Code".

Expected:

- In step 1 a menu opens below the `+ ⌘T` button with `1 Terminal` highlighted and `2 Claude Code`.
- Step 2 opens a terminal tab with the cursor in it. Step 3 opens a Claude Code tab, step 4 a terminal, and step 5 another Claude Code tab, each becoming active.

## F16-3 Closing without a tab

1. Press `⌘T`, type `ls`, then press `esc`.
2. Press `⌘T` twice.
3. Press `⌘T` and click the terminal.

Expected: each time the menu closes without a new tab, and typing goes to the active tab again. The `ls` typed in step 1 did not reach the terminal.

## F16-4 No ⌘⇧T

1. Press `⌘⇧T`.
2. Close every tab with `⌘W`.

Expected: step 1 does nothing. The tab bar shows a single `+ ⌘T` button. After step 2 the workspace says to press `⌘T` to open a tab.
