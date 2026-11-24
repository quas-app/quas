# Manual checks: F8 agent tabs

Steps to verify the acceptance criteria of [F8](../../docs/requirements.md#f8-agent-tabs).

## Setup

```sh
scripts/sandbox.sh "$(mktemp -d)"
```

A fresh sandbox is needed: its workspace directory is new to Claude Code, so it asks whether to trust it. The steps use that question; answer it as you see fit. The default sandbox in `~/quas-sandbox` keeps the answer, so the question does not come back there.

## F8-2 First tab

1. Select `retry` (`⌘1`).
2. In another shell, run `ps -o command -p $(pgrep -P $(pgrep -f target/debug/quas-app))`.

Expected: the only tab is "Claude Code", showing Claude Code's trust question for the workspace directory. The process is `$SHELL -l -i -c claude; ...`.

## F8-5, F8-6 Failing and closing

1. Choose "No, exit" and press Enter.
2. Press Enter again.
3. Press `⌘T` then `2` to open a Claude Code tab ([F16](f16-new-tab-menu.md); `⌘⇧T` before it), then Enter twice without clicking.

Expected:

- After step 1 Claude Code says it did not start, and the tab shows "[Claude Code exited with code 1. Press Enter to close.]".
- Step 2 closes the tab and shows the "No tabs open" message, which mentions `⌘T`.
- In step 3 the new tab is titled "Claude Code" again, since no Claude Code tab is open, takes the Enters without a click and closes the same way.

## F8-5 Clean exit

In a directory Claude Code trusts, open a Claude Code tab and run `/exit`.

Expected: the tab closes at once.

## F8-3 Tab bar

Expected: the tab bar ends with the one new tab button, `+ ⌘T` (since F16; one button per agent before it).

1. With a "Claude Code" tab open, press `⌘T` then `2` twice. Close "Claude Code 2", then press `⌘T` then `2` again.

Expected: the first two open "Claude Code 2" and "Claude Code 3". After closing "Claude Code 2", the next one opens "Claude Code 2" again, the smallest free number.

## F8-4 Environment

Open a terminal tab (`⌘T`) and a Claude Code tab. In the terminal tab run `ps eww -o command -p $(pgrep -f 'zsh -l -i -c claude') | tr ' ' '\n' | grep QUAS_`.

Expected: `QUAS_HOOK_SOCKET` and `QUAS_TERMINAL_ID` are set for the agent's shell.
