# Manual checks: F44 scrolling from the keyboard

Steps to verify the acceptance criteria of [F44](../../docs/requirements.md#f44-scrolling-from-the-keyboard).

## F44-1, F44-2, F44-4 A terminal

1. In a terminal tab, run `seq 1 200`.
2. Press `⇧↑` three times, then `⇧↓` once, with the ABC input source, then again with the Korean one.
3. Type `ab`, press `fn↑`, then `fn↓`, then type `c`.
4. Press `fn⇧↑`, then `fn⇧↓`.
5. Type a letter.

Expected: step 2 shows the output two lines higher each time, and the shell gets no key, so no earlier command comes back at the prompt. Step 3 moves a page up and back, and the prompt reads `abc`. Step 4 does the same with `⇧`. Step 5 shows the bottom again with the letter at the prompt.

## F44-5 Holding the key

1. After `seq 1 2000`, hold `⇧↑` for about two seconds, let go, then press it once.

Expected: the output scrolls slowly at first, then faster, never jumping a page at a time; the single press after moves one line.

## F44-1 Claude Code

1. In a Claude Code tab with a conversation longer than the window, press `⇧↑` several times.

Expected: the earlier conversation scrolls into view, a line at a time.

## F44-3 A full-screen program

1. Run `less /etc/services` in a terminal tab and press `⇧↓`, then `fn↓`; quit with `q`.

Expected: `less` gets the keys as before, `fn↓` paging it; nothing else scrolls.

## F44-6 In the key bar

1. Look at the key bar with a tab open, then press `⇧⌘↵` to zoom and look again; press `⇧⌘↵` to restore.

Expected: it lists `Scroll ⇧↑↓` and `Page fn↑↓` before Zoom, and while zoomed before Font size.

