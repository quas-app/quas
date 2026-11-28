# Manual checks: F42 keeping the window's place

Steps to verify the acceptance criteria of [F42](../../docs/requirements.md#f42-keeping-the-windows-place).

## F42-1, F42-2 Position and size

1. Move the window to a corner and make it smaller.
2. Quit Quas with `⌘Q` and start it again.
3. Move it again, then make a change in `src-tauri` so `tauri dev` restarts Quas.

Expected: after step 2 and after step 3, the window opens where it was, at the size it had.

## F42-2 Maximized and full screen

1. Maximize the window with Window > Zoom, quit Quas and start it again.
2. Make the window full screen with `⌃⌘F`, quit Quas and start it again.

Expected: after step 1 Quas opens maximized, and after step 2 full screen.

## F42-4 No animation

1. Quit Quas with `⌘Q`, watching the window, and start it again.
2. Make a change in `src-tauri` so `tauri dev` restarts Quas.

3. Zoom the window with Window > Zoom, then make a change in `src-tauri` again.

Expected: each time the window goes at once and appears at once at its size, neither shrinking away nor growing into place; after step 3 it appears already zoomed.

## F42-3 A display gone

1. With a second display, move the window onto it, quit Quas, disconnect the display and start Quas.

Expected: the window opens on the remaining display.
