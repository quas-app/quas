# Manual checks: F14 hiding and resizing the sidebar

Steps to verify the acceptance criteria of [F14](../../docs/requirements.md#f14-hiding-and-resizing-the-sidebar).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and create a second workspace, `login`, with `⌘N`. Install the agent status hooks if they are not (`quas hook install`), so a Claude Code tab can report that it needs input.

## F14-1 Hiding

1. In `retry`, open a terminal tab with `⌘T` and run `tput cols`.
2. Press `⌘B`, then run `tput cols` again.
3. Press `⌘B` to show the sidebar, then click the `⌘B` button at the top of the sidebar.

Expected: after step 2 the sidebar is gone, the header and tabs start at the window's left edge, the second number is larger, and the cursor stayed in the terminal. Step 3 hides the sidebar again with the mouse.

## F14-2 Showing again, with status

1. With the sidebar hidden, select `login` with `⌘2` and start Claude Code there with `⌘T` then `2`. Ask it something that needs a permission, such as running `ls`.
2. Switch to `retry` with `⌘1`.
3. Click the button at the start of the header.

Expected: in step 2, the header's button shows the needs-input color of `login` while it waits. Step 3 shows the sidebar, with `login` marked the same way.

## F14-3 Shortcuts

1. Hide the sidebar. Press `⌘2`, `⌘1`, `⌘↓`, `⌘↑`, then `⌘N` and `esc`.

Expected: the workspaces switch as with the sidebar shown, and the New workspace dialog opens and closes.

## F14-5 Resizing

1. In a terminal tab, run `tput cols`.
2. Drag the sidebar's right edge to the right as far as it goes, then run `tput cols` again.
3. Drag it to the left as far as it goes.
4. Double-click the edge.

Expected: the edge highlights under the pointer. In step 2 the sidebar stops growing at 480 pixels, the terminal reflows while dragging, the second number is smaller, and typing still goes to the terminal. In step 3 it stops at 160 pixels, and in step 4 it returns to the default 220 pixels.

Then from the keyboard, with the keys shown as "width `⌘[` `⌘]`" at the top of the sidebar, next to "hide `⌘B`":

5. Press `⌘]` three times, then `⌘[` once.
6. Press `⌘]` until it stops growing, then `⌘\`.
7. Hide the sidebar with `⌘B`, press `⌘]`, then show it with `⌘B`.

Expected: step 5 leaves the sidebar 40 pixels wider than the default, and typing still goes to the terminal. In step 6 it stops at 480 pixels and returns to the default. In step 7 the hidden sidebar does not change: it shows at the default width.

## F14-6 View menu

1. Open the View menu in the menu bar.
2. Press `⌘]` and `⌘[` with the cursor in a terminal.
3. Choose View > Wider Sidebar with the mouse, then View > Toggle Sidebar twice.
4. Press `⌘N`, then `⌘]` and `esc`.

Expected: the menu lists Toggle Sidebar `⌘B`, Narrower Sidebar `⌘[`, Wider Sidebar `⌘]` and Default Sidebar Width `⌘\`. Step 2 resizes the sidebar without a beep. Step 3 does what the keys do, and the cursor stays in the terminal. In step 4 the sidebar does not change while the dialog is open.

## F14-4 Remembered

1. Drag the sidebar to about 300 pixels, hide it, and quit Quas with `⌘Q`. Start it again.
2. Press `⌘B`.

Expected: the sidebar is still hidden after the restart, and shows at about 300 pixels in step 2. Double-click its edge before finishing, so the next run starts at the default width.
