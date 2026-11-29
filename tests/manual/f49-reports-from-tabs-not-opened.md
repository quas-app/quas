# Manual checks: F49 reports from tabs not opened

Steps to verify the acceptance criteria of [F49](../../docs/requirements.md#f49-reports-from-tabs-not-opened).

## Setup

Use two workspaces, `quas` and `login`, each with a Claude Code tab.

## F49-1, F49-2

1. In `login`'s `Claude Code`, send `Run sleep 20 with Bash, then say done`.
2. At once, quit Quas, answer Quit when it asks (F26), and start it again: it opens `quas`, so `login` is not opened.
3. Watch the sidebar while the turn goes on and ends.
4. Click `login`'s notification.

Expected: in step 3 `login`'s entry shows the ring while its agent works, then lists a `Done` notification, and the Dock counts it; no terminal of `login` opens. Step 4 opens `login` with its tabs and selects `Claude Code`.

## F49-3

1. As in F49-1, start a long turn in `login`'s `Claude Code`, restart Quas into `quas`, and press `⌘Q` while the turn goes on.

Expected: Quas asks first, listing `login`'s `Claude Code` as working.
