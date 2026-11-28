# Manual checks: F47 agent notifications

Steps to verify the acceptance criteria of [F47](../../docs/requirements.md#f47-agent-notifications).

## Setup

Use two workspaces, `quas` and `login`, each with a Claude Code tab, and in `quas` a second agent tab, `Claude Code 2`, and a terminal tab. Ask in each prompt below for something short, so turns end quickly.

## F47-1, F47-2 What notifies

1. Restart Quas, so the agent tabs resume, and wait a few seconds.
2. In `quas`'s `Claude Code`, send `Say hi`, and watch the tab until it answers.
3. In `Claude Code`, send `Run sleep 5 with Bash, then say done`, and select `Claude Code 2` at once.
4. Allow the command in `Claude Code` when asked, then select `Claude Code 2` again and wait for the turn to end.

Expected:

- After step 1 the sidebar lists no notification: resuming notifies nothing.
- After step 2 `Claude Code` has a `Done` notification, already read and dim: the tab was being looked at.
- In step 3 `Claude Code` gets a needs-input notification when it asks for permission.
- After step 4 the same tab has two unread notifications, `Done` above the needs-input one: unread ones are all kept. Once the tab is selected both are read, and only `Done` is left.

## F47-3, F47-4 Showing and reading

1. With the notification of step 4 above unread, look at the sidebar and the tab bar.
2. Wait two minutes, then select `Claude Code`.
3. Select `Claude Code 2`.
4. Move `Claude Code` to the right group with `⌥⌘→`, select `Claude Code 2` in the left group, and make a notification in `Claude Code`.

Expected:

- In step 1 `quas` lists a card under its entry: tinted blue, with no bar at its left, `Claude Code` and `now` on the first line, and under it `✓` in blue before the answer's first line. The tab bar shows `✓` before `Claude Code`, and the entry `quas` shows no mark. A needs-input notification is tinted amber, with `●` in amber, instead. Two notifications are apart, with a gap between their cards.
- After step 2 the time read `2m` before the tab was selected; once selected, the card is dim, untinted, with a gray `✓`, and the tab bar shows no mark.
- In step 3 the read notification stays, dim.
- In step 4 the notification stays unread although `Claude Code` is shown in the right group: only the tab with the focus is looked at. Clicking in `Claude Code` reads it.

## F47-5 Going to a notification and removing it

1. In `login`'s `Claude Code`, send `Say hi`, then select `quas` before it answers.
2. Click the `login` notification in the sidebar.
3. Make another notification in `login`, select `quas`, press `⇧⌘E`, move to it with `↓`, and press `↵`.
4. With the sidebar focused, highlight a read notification and press `⌫`; right-click another and choose Remove Notification.
5. Right-click `quas` and choose Clear Notifications.

Expected: step 2 selects `login` and its `Claude Code` and makes the notification read, and so does step 3. In step 3 `↑` `↓` move through the workspaces and their notifications in the order shown, and the hint under the list adds `Remove ⌫` while a notification is highlighted. A highlighted or pointed card's text is bright, even a read one's. Step 4 removes both. After step 5 `quas` lists none, and its menu no longer offers Clear Notifications.

## F47-6 Closing, removing and restarting

1. Make notifications in `quas`'s two agent tabs, read one of them, and close `Claude Code 2`.
2. Quit Quas and open it again, then select `quas`.

Expected: closing `Claude Code 2` removes its notifications. After step 2 `Claude Code`'s notification is back as it was, read or unread.

## F47-7 Dock

1. Make unread notifications in two tabs, then read one.

Expected: the Dock icon shows `2`, then `1`, and nothing once both are read.

## F47-8 Notification Center

1. In `quas`'s `Claude Code`, send `Run sleep 5 with Bash, then say done`, and switch to another app with `⌘Tab` at once.
2. Click the notification that appears.
3. Repeat step 1 without leaving Quas, with another tab selected.

Expected: in step 1 macOS shows `quas · Claude Code` saying `Needs input`. Step 2 brings Quas to the front with `quas` and `Claude Code` selected, and the notification is read. Step 3 shows nothing in Notification Center: the notification is in the sidebar only.

## F47-9 What a notification is about

1. In `Claude Code`, send `Reply with two lines: First line, then Second line`, and select `Claude Code 2` at once.
2. In `Claude Code`, send `Run sleep 5 with Bash, then say done`, with Bash not yet allowed, and select `Claude Code 2` at once.
3. Repeat step 2 from another app.

Expected: after step 1 the notification reads `First line` under its row. In step 2 it reads `Bash: sleep 5`, or what Claude Code asks, and pointing at it opens its popup, with no tooltip. In step 3 Notification Center shows `quas · Claude Code`, `Needs input` and the same line.

## F47-12 A notification whole

1. Make a notification whose answer runs over several lines, and another with a short one in another workspace.
2. Press `⇧⌘E` and move with `↓` to the first notification, then to the second, then up to a workspace.
3. Move back to a notification and click in a terminal.

4. Point at a notification with the mouse, move onto its popup and scroll it, then move away from both.

Expected: in step 2 a popup beside the sidebar, level with the highlighted card, shows `<workspace> · <tab>`, `Done` and the time, and the whole answer rendered as Markdown, lists, code and emphasis drawn as such, scrolling if long; it follows the highlight to the second notification and closes on the workspace. In step 3 it closes with the sidebar's focus. In step 4 the popup opens with no tooltip, stays while the pointer is on it, scrolls, and closes once the pointer leaves both.
