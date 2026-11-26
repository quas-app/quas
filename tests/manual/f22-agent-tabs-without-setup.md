# Manual checks: F22 agent tabs without setup

Steps to verify the acceptance criteria of [F22](../../docs/requirements.md#f22-agent-tabs-without-setup).

## Setup

Check that Quas's hooks are not installed: `target/debug/quas hook status` says "not installed". If they are, run `target/debug/quas hook uninstall` and install them again after these checks. Note the user's settings: `shasum "${CLAUDE_CONFIG_DIR:-$HOME/.claude}/settings.json"`. Run the sandbox (`scripts/sandbox.sh`) and select `retry`.

## F22-1, F22-6 Status without setup

1. Look at the sidebar.
2. In the Claude Code tab, send a prompt, such as `say hi`.
3. Run `pgrep -fl -- '--session-id|--resume'` and the `shasum` command from Setup again.

Expected: the sidebar has no hint to run `quas hook install`. The tab's `claude` has `--settings` with Quas's hooks, and step 3 prints the same sum: the user's settings were not changed.

## F22-2, F22-3 Resuming after a restart

1. In the Claude Code tab, send `remember the word: walrus`.
2. Open a second Claude Code tab with `⌘T` and send nothing in it.
3. Quit Quas with `⌘Q` and run the sandbox again.
4. In the first tab, send `what word did I ask you to remember?`.

Expected: both tabs come back. The first continues its conversation and answers "walrus". The second starts with an empty conversation instead of closing with "No conversation found".

## F22-4 After /clear

1. In the first tab, send `/clear`, then `remember the word: otter`.
2. Restart as above, and ask for the word again.

Expected: it answers "otter": the tab followed the session `/clear` started.

## F22-1 Installed hooks

1. Run `target/debug/quas hook install` and restart the sandbox.
2. Send a prompt in the Claude Code tab.

Expected: `pgrep -fl -- '--session-id|--resume'` lists the tab's `claude` without `--settings`. Run `target/debug/quas hook uninstall` afterwards.
