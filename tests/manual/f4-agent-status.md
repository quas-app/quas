# Manual checks: F4 agent status

Steps to verify the acceptance criteria of [F4](../../docs/requirements.md#f4-agent-status) that need the app. F4-1 to F4-4 are covered by `tests/acceptance/hooks.sh`.

## Setup

Install the hooks into a throwaway settings file, so your own Claude Code settings stay as they are, and start the app:

```sh
cargo build -p quas-cli
export HOOKS=$(mktemp -d)
CLAUDE_CONFIG_DIR=$HOOKS target/debug/quas hook install
npm run tauri dev
```

Create a workspace from any repository to have a terminal (`⌘N`). In the steps below, `claude --settings $HOOKS/settings.json` stands for `claude` with these hooks. Use a directory Claude Code already trusts, or answer its trust question yourself.

## F4-5 Terminal environment and socket

1. In a workspace's terminal, run `env | grep QUAS_`.
2. Run `ls -l "$QUAS_HOOK_SOCKET"`.

Expected: `QUAS_HOOK_SOCKET` and `QUAS_TERMINAL_ID` are set, and the socket's mode is `srw-------`.

## F4-6 Status from simulated events

In a workspace's terminal, send each event by hand and look at the sidebar and the header after each:

```sh
echo '{"hook_event_name":"UserPromptSubmit"}' | /path/to/repo/target/debug/quas hook
echo '{"hook_event_name":"PermissionRequest"}' | /path/to/repo/target/debug/quas hook
echo '{"hook_event_name":"Stop"}' | /path/to/repo/target/debug/quas hook
echo '{"hook_event_name":"SessionEnd"}' | /path/to/repo/target/debug/quas hook
```

Expected, in order: blue dot and "Working", amber dot and "Needs input", hollow dot and "Done", then no dot and no label.

## F4-6 Status from Claude Code

1. In a workspace's terminal, run `claude --settings $HOOKS/settings.json -p 'Reply with exactly the word OK.'` and watch the header.
2. Run `claude --settings $HOOKS/settings.json` and ask it to run `ls` with the Bash tool. Answer the permission question, then end the session with `/exit`.
3. Start it again and run `exit` in the shell after `/exit`.

Expected:

- Step 1: "Done" when the session starts, "Working" while it answers, "Done" after `OK`, then nothing once it exits.
- Step 2: "Working" after the prompt, "Needs input" while the permission question shows, "Working" again after you answer, "Done" when it finishes, nothing after `/exit`.
- Step 3: nothing is shown after the shell exits.
- While one entry's agent works, switch to another entry: the first entry's dot keeps updating in the sidebar.

## F4-7 Hint

1. Run `target/debug/quas hook status` without `CLAUDE_CONFIG_DIR`. If it says installed, run `target/debug/quas hook uninstall` first and reinstall afterwards.
2. Make the app window active.

Expected: the bottom of the sidebar reads "Agent status is off. Run quas hook install to turn it on." After `target/debug/quas hook install` and making the window active again, the hint disappears.
