# Manual checks: F30 dropping files on a tab

Steps to verify the acceptance criteria of [F30](../../docs/requirements.md#f30-dropping-files-on-a-tab).

## Setup

Run the sandbox (`scripts/sandbox.sh`) and select `retry`. Open a terminal tab with `⌘T`, `1`, and move it to the right with `⇧⌘→`, so Claude Code is on the left and the terminal on the right. Take a screenshot with `⇧⌘4`, so it lands on the desktop with spaces in its name.

## F30-1, F30-2 A screenshot for Claude Code

1. Drag the screenshot from the desktop over the terminal on the right, then over Claude Code on the left, and drop it there.
2. Type `what is in this image?` after the path and press `↵`.

Expected: in step 1 the terminal under the pointer is outlined, the outline moving from right to left. On dropping, Claude Code's tab is active and its input holds the screenshot's path, spaces escaped, a space after it, not sent. In step 2 Claude Code attaches the image and describes it.

## F30-1, F30-3 Several files in a terminal

1. Select two files and a folder in Finder and drop them on the terminal tab, at its prompt.
2. Type `ls -ld ` before them with `⌃A`, and press `↵`.

Expected: all three paths are typed, separated by spaces; `ls` lists each of them, so the escaping held.

## F30-2 Elsewhere

1. Drag a file over the sidebar, then out of the window, and drop it on the desktop; drag another and drop it on the sidebar.

Expected: no terminal stays outlined, and nothing is typed anywhere.

## F30-4 A screenshot from its thumbnail

1. Take a screenshot with `⇧⌘4`, and while its thumbnail shows in the corner, drag the thumbnail onto Claude Code.
2. Type `what is in this image?` after the path and press `↵`.

Expected: the path typed is under `$TMPDIR/quas-drops/`, ending with the screenshot's name, not under `TemporaryItems`. Claude Code attaches the image and describes it.
