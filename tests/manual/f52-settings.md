# Manual checks: F52 Settings

Steps to verify the acceptance criteria of [F52](../../docs/requirements.md#f52-settings), in a development build (`npm run tauri dev`).

## F52-1, F52-3, F52-6 Opening

1. Look at the Quas menu and at the bottom of the sidebar.
2. Press `⌘,`; click the main window, then press `⌘,` again.
3. Click the sidebar's `Settings ⌘,`.

Expected: the menu has `Settings…` with `⌘,` after About, and the sidebar shows `Settings ⌘,` above the usage rows. A window titled `Settings` opens showing `Settings › Aide` and `Sources will show here.`; pressing `⌘,` or the button again brings the same window to the front rather than opening another.

## F52-4 Closing

1. Open Aide (`⌘/`), then press `⌘,`.
2. In Settings, press `esc`; open it again and press `⌘W`; open it again and click its close button.
3. Close the main window.

Expected: Aide stays open behind Settings the whole time, and each way closes only Settings, leaving the main window as it was. Closing the main window asks to quit as Quit does.

## F52-3 Place

1. Move and resize Settings, close it, and open it again; restart Quas and open it again.

Expected: it opens where it was, as big as it was.

## F52-5 Size and menu keys

1. With Settings in front, press `⌥⌘=`, `⌥⌘-` and `⌥⌘0`.
2. With Settings in front, press `⌘B` and `⇧⌘↵`.

Expected: step 1 changes the UI's size in both windows. Step 2 changes nothing in the main window.

## Release build

1. Build with `npm run tauri build` and run it.

Expected: no `Settings…` in the menu, no `Settings` in the sidebar, and `⌘,` does nothing.
