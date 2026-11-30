# Manual checks: F52 Settings

Steps to verify the acceptance criteria of [F52](../../docs/requirements.md#f52-settings), in a development build (`npm run tauri dev`).

## F52-1, F52-3, F52-6 Opening and closing

1. Look at the Quas menu and at the bottom of the sidebar.
2. Press `⌘,`, then `⌘,` and `⌘W`, then `esc`.
3. Click the sidebar's `Settings ⌘,`, then `Close esc`.

Expected: the menu has `Settings…` with `⌘,` after About, and the sidebar shows `Settings ⌘,` above the usage rows. Settings covers the whole window, sidebar included. Its head looks like the workspace's header with the sidebar hidden: `Close esc` at the top left, then the title `Settings`. Under it, aligned with the title, the section `Aide` with its line about sources, a `Sources` label and `No sources to connect yet.` `⌘,` and `⌘W` do nothing while it is open, and close no tab; `esc` and the button close it.

## F52-1, F52-4 What stays under it

1. Open Aide (`⌘/`), highlight an item down the list and start a comment (`C`), then press `⌘,`.
2. With Settings open, press `⌘/`, `⌘T`, `⌘W`, `⌘1`, `⌘B` and `⌥⌘=`.
3. Close Settings.

Expected: in step 2 only `⌥⌘=` does anything, making the UI bigger, Settings included. After step 3 Aide shows as before, with the same highlight, scroll and comment.

1. Close Aide, send a prompt in a Claude Code tab, and press `⌘,` while it works.
2. Wait for it to finish, then close Settings.

Expected: its done notification stays unread while Settings is open and reads once Settings closes; the terminal has the keyboard again.

## Release build

1. Build with `npm run tauri build` and run it.

Expected: no `Settings…` in the menu, no `Settings` in the sidebar, and `⌘,` does nothing.
